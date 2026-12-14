//! The prepared graph of the ring catalog: a validated, indexed copy of a [`MoleculeGraph`].
//!
//! [`prepare`] refuses a graph the catalog cannot read. It then numbers the atoms and bonds densely
//! in ascending identifier order, keeps each atom's incident entries in ascending bond index, finds
//! the connected components, and removes the dangling chains from each cyclic component. Only graph
//! state is read: bond orders, stereo and marks do not reach the catalog.
//!
//! Dense indices follow identifier order, so every rule that scans in increasing input ID scans in
//! increasing dense index. A ring id that depends on a tie therefore depends on the identifiers.

use std::collections::{BTreeMap, BTreeSet};

use super::CatalogError;
use super::bits::IndexSet;
use crate::document::{AtomId, BondId, MAX_BONDS};
use crate::graph::MoleculeGraph;
use crate::layout::MAX_LAYOUT_ATOMS;

/// A validated, indexed copy of the graph that every producer of the catalog reads.
pub(super) struct Prepared {
    /// The identifier of each dense atom index, ascending.
    pub(super) atoms: Vec<AtomId>,
    /// The identifier of each dense bond index, ascending.
    pub(super) bonds: Vec<BondId>,
    /// The two dense atom indices of each dense bond index, the lower one first.
    pub(super) ends: Vec<(usize, usize)>,
    /// Per dense atom index, its `(neighbour, bond)` entries in ascending bond index. Producers
    /// scan this stored order forwards.
    pub(super) incident: Vec<Vec<(usize, usize)>>,
    /// The connected components, in ascending order of their lowest atom index.
    pub(super) components: Vec<PreparedComponent>,
}

/// One connected component of a [`Prepared`] graph, in dense indices.
pub(super) struct PreparedComponent {
    /// The atoms of the component, ascending.
    pub(super) atoms: Vec<usize>,
    /// The bonds of the component, ascending.
    pub(super) bonds: Vec<usize>,
    /// The cycle rank `E - V + 1` of this component alone. Zero for a tree.
    pub(super) rank: usize,
    /// The atoms left after dangling-chain pruning, ascending. Empty when `rank` is zero.
    pub(super) eligible_atoms: Vec<usize>,
    /// The bonds left after dangling-chain pruning, ascending. Empty when `rank` is zero.
    pub(super) eligible_bonds: Vec<usize>,
}

impl Prepared {
    /// The atoms at the two ends of the given dense bonds. An index past the last bond is skipped.
    pub(super) fn atoms_of(&self, bonds: &IndexSet) -> IndexSet {
        let mut atoms = IndexSet::new();
        for bond in bonds.iter() {
            if let Some(&(lower, higher)) = self.ends.get(bond) {
                atoms.insert(lower);
                atoms.insert(higher);
            }
        }
        atoms
    }

    /// The identifiers of the given dense atoms, ascending. An index past the last atom is skipped.
    pub(super) fn atom_ids(&self, atoms: &IndexSet) -> Vec<AtomId> {
        atoms
            .iter()
            .filter_map(|atom| self.atoms.get(atom).copied())
            .collect()
    }

    /// The identifiers of the given dense bonds, ascending. An index past the last bond is skipped.
    pub(super) fn bond_ids(&self, bonds: &IndexSet) -> Vec<BondId> {
        bonds
            .iter()
            .filter_map(|bond| self.bonds.get(bond).copied())
            .collect()
    }

    /// The number of neighbours of `atom` that `within` contains, where `within` holds dense atom
    /// indices. Zero when `atom` is out of range.
    pub(super) fn degree_within(&self, atom: usize, within: &IndexSet) -> usize {
        self.incident.get(atom).map_or(0, |entries| {
            entries
                .iter()
                .filter(|&&(neighbour, _)| within.contains(neighbour))
                .count()
        })
    }
}

/// Validates `graph` and returns its prepared form.
///
/// # Errors
///
/// Returns [`CatalogError::TooLarge`] when the graph holds more than [`MAX_LAYOUT_ATOMS`] atoms or
/// more than [`MAX_BONDS`] bonds. Returns [`CatalogError::InvalidGraph`] when two atoms or two bonds
/// share an identifier, a bond names an atom the graph does not hold, a bond joins an atom to
/// itself, or two bonds join the same pair of atoms.
pub(super) fn prepare(graph: &MoleculeGraph) -> Result<Prepared, CatalogError> {
    let atom_count = graph.atoms().len();
    let bond_count = graph.bonds().len();
    if atom_count > MAX_LAYOUT_ATOMS || bond_count > MAX_BONDS {
        return Err(CatalogError::TooLarge {
            atoms: atom_count,
            bonds: bond_count,
        });
    }

    let atom_set: BTreeSet<AtomId> = graph.atoms().map(|(id, _)| id).collect();
    if atom_set.len() != atom_count {
        return Err(CatalogError::InvalidGraph);
    }
    let atoms: Vec<AtomId> = atom_set.into_iter().collect();

    let mut bond_rows: BTreeMap<BondId, (AtomId, AtomId)> = BTreeMap::new();
    for (id, bond) in graph.bonds() {
        if bond_rows.insert(id, (bond.begin, bond.end)).is_some() {
            return Err(CatalogError::InvalidGraph);
        }
    }

    let mut bonds: Vec<BondId> = Vec::with_capacity(bond_count);
    let mut ends: Vec<(usize, usize)> = Vec::with_capacity(bond_count);
    let mut joined: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (id, (begin, end)) in bond_rows {
        let first = dense_index(&atoms, begin)?;
        let second = dense_index(&atoms, end)?;
        if first == second {
            return Err(CatalogError::InvalidGraph);
        }
        let pair = (first.min(second), first.max(second));
        if !joined.insert(pair) {
            return Err(CatalogError::InvalidGraph);
        }
        bonds.push(id);
        ends.push(pair);
    }

    let mut incident: Vec<Vec<(usize, usize)>> = vec![Vec::new(); atoms.len()];
    for (bond, &(lower, higher)) in ends.iter().enumerate() {
        incident[lower].push((higher, bond));
        incident[higher].push((lower, bond));
    }

    let mut components = connected_components(&incident);
    prune_dangling_chains(&mut components, &incident, ends.len());

    Ok(Prepared {
        atoms,
        bonds,
        ends,
        incident,
        components,
    })
}

/// The dense index of `id` in `atoms`, which is ascending. A bond that names an atom the graph
/// does not hold makes the graph invalid.
fn dense_index(atoms: &[AtomId], id: AtomId) -> Result<usize, CatalogError> {
    atoms
        .binary_search(&id)
        .map_err(|_| CatalogError::InvalidGraph)
}

/// The connected components of the graph described by `incident`, in ascending order of their
/// lowest atom index. Each component lists its atoms and bonds ascending. The eligible lists are
/// left empty for [`prune_dangling_chains`] to fill.
fn connected_components(incident: &[Vec<(usize, usize)>]) -> Vec<PreparedComponent> {
    let mut visited = vec![false; incident.len()];
    let mut stack = Vec::new();
    let mut components = Vec::new();
    for start in 0..incident.len() {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        stack.push(start);
        let mut atoms = Vec::new();
        let mut bonds = Vec::new();
        // An explicit stack keeps the search iterative, so its depth does not grow with the graph.
        while let Some(atom) = stack.pop() {
            atoms.push(atom);
            for &(neighbour, bond) in &incident[atom] {
                // A bond is recorded once, from its lower endpoint, which is popped exactly once.
                if atom < neighbour {
                    bonds.push(bond);
                }
                if !visited[neighbour] {
                    visited[neighbour] = true;
                    stack.push(neighbour);
                }
            }
        }
        atoms.sort_unstable();
        bonds.sort_unstable();
        let rank = (bonds.len() + 1).saturating_sub(atoms.len());
        components.push(PreparedComponent {
            atoms,
            bonds,
            rank,
            eligible_atoms: Vec::new(),
            eligible_bonds: Vec::new(),
        });
    }
    components
}

/// Removes the dangling chains from every component of rank at least one, then records what
/// remains in its eligible lists. Components of rank zero keep empty lists.
///
/// A chain starts at an atom of original degree one. It removes that atom and its only remaining
/// bond, follows the surviving neighbour, and repeats while the current atom has exactly one
/// remaining neighbour. It therefore stops at a branching atom or at a cyclic part, so a bridge
/// between two cyclic parts survives. Each removal takes one atom and one bond, so the rank of
/// every component is unchanged.
fn prune_dangling_chains(
    components: &mut [PreparedComponent],
    incident: &[Vec<(usize, usize)>],
    bond_count: usize,
) {
    let mut removed_atom = vec![false; incident.len()];
    let mut removed_bond = vec![false; bond_count];
    let mut remaining_degree: Vec<usize> = incident.iter().map(Vec::len).collect();
    for component in components
        .iter_mut()
        .filter(|component| component.rank >= 1)
    {
        for &start in &component.atoms {
            if incident[start].len() != 1 {
                continue;
            }
            let mut current = start;
            while !removed_atom[current] && remaining_degree[current] == 1 {
                let Some(&(next, bond)) = incident[current]
                    .iter()
                    .find(|&&(neighbour, edge)| !removed_bond[edge] && !removed_atom[neighbour])
                else {
                    break;
                };
                removed_atom[current] = true;
                removed_bond[bond] = true;
                remaining_degree[next] = remaining_degree[next].saturating_sub(1);
                current = next;
            }
        }
        component.eligible_atoms = component
            .atoms
            .iter()
            .copied()
            .filter(|&atom| !removed_atom[atom])
            .collect();
        component.eligible_bonds = component
            .bonds
            .iter()
            .copied()
            .filter(|&bond| !removed_bond[bond])
            .collect();
    }
}
