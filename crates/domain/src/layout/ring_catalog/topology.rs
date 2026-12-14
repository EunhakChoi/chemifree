//! The high-rank prepared topology of one cyclic component: degree-two chains, reduced junction
//! neighbours, seed junctions, preaccepted one-end cycles, and the accepted-candidate feedback.
//!
//! [`start`] splits the eligible atoms into degree-two atoms `T` and junction atoms `J`, where a
//! junction is an atom whose degree within the working atoms `W` is not two. It records each chain
//! of `T` that joins two junctions. It accepts each region of `T` that touches one junction as a
//! cycle and removes that region from `W`. When a junction leaves `J`, the pass restarts on the
//! changed sets. Every restart removes a junction, so there are at most as many restarts as there
//! were junctions. Dense indices follow identifier order, so "increasing" means ascending
//! identifier order.
//!
//! [`Topology::feedback`] applies an accepted candidate to the chains and the junctions. Path
//! states belong to the producer, which must drop each path state that meets the atoms that
//! `feedback` returns.

use super::CatalogError;
use super::bits::IndexSet;
use super::prepare::{Prepared, PreparedComponent};

/// The working topology of one component. `w` holds the working atoms, `f` the working bonds and
/// `j` the junction atoms, and `j` is always a subset of `w`. A chain is stored once under its
/// chain index. Each atom lists the chain indices that end at it, in the order they were recorded.
pub(super) struct Topology {
    /// The working atoms, as dense atom indices.
    pub(super) w: IndexSet,
    /// The working bonds, as dense bond indices.
    pub(super) f: IndexSet,
    /// The junction atoms, as dense atom indices.
    pub(super) j: IndexSet,
    /// The chains by chain index. Feedback sets a removed chain to `None`, so the other indices
    /// do not move.
    chains: Vec<Option<Chain>>,
    /// Per dense atom index, the chain indices that end there, in encounter order.
    endpoint_chains: Vec<Vec<usize>>,
}

/// A region of degree-two atoms whose two ends are junctions.
struct Chain {
    /// The atoms of the region, as dense atom indices.
    atoms: IndexSet,
    /// The two junctions at the ends, the lower dense index first.
    ends: (usize, usize),
}

/// The state that [`start`] hands to the high-rank producer.
pub(super) struct Start {
    /// The topology after the preparation passes.
    pub(super) topology: Topology,
    /// The cycles accepted during preparation, as dense bond sets, in acceptance order.
    pub(super) preaccepted: Vec<IndexSet>,
    /// The seed junctions in ascending order. Empty when there is no frontier, or when the working
    /// atoms form a single cycle with no junction.
    pub(super) seeds: Vec<usize>,
    /// The working bonds, when the working atoms form one cycle with no junction. That cycle is
    /// left for the producer to append. `None` otherwise.
    pub(super) remainder: Option<IndexSet>,
}

/// The outcome of one preparation pass.
enum Pass {
    /// The pass finished. The sets hold, for each dense atom index, its reduced junction
    /// neighbours.
    Complete(Vec<IndexSet>),
    /// A junction left `J`, so the pass must run again on the changed sets.
    Restart,
}

/// Prepares the high-rank topology of `component`, one cyclic component of `prepared`.
///
/// # Errors
///
/// Returns [`CatalogError::Unsupported`] when a region of degree-two atoms touches a number of
/// junctions other than one or two.
pub(super) fn start(
    prepared: &Prepared,
    component: &PreparedComponent,
) -> Result<Start, CatalogError> {
    let w = IndexSet::from_indices(component.eligible_atoms.iter().copied());
    let f = IndexSet::from_indices(component.eligible_bonds.iter().copied());
    let j = IndexSet::from_indices(
        w.iter()
            .filter(|&atom| prepared.degree_within(atom, &w) != 2),
    );
    let mut topology = Topology {
        w,
        f,
        j,
        chains: Vec::new(),
        endpoint_chains: Vec::new(),
    };
    let mut preaccepted = Vec::new();
    let reduced = loop {
        if let Pass::Complete(reduced) = pass(prepared, &mut topology, &mut preaccepted)? {
            break reduced;
        }
    };
    let (seeds, remainder) = if topology.w.is_empty() {
        (Vec::new(), None)
    } else if topology.j.is_empty() {
        (Vec::new(), Some(topology.f.clone()))
    } else {
        (seed_junctions(&topology.j, &reduced), None)
    };
    Ok(Start {
        topology,
        preaccepted,
        seeds,
        remainder,
    })
}

impl Topology {
    /// Applies the accepted-candidate feedback rule for a candidate whose atoms are
    /// `candidate_atoms` and whose bond count is `candidate_bonds`. Returns the atoms of the
    /// removed chain, or `None` when the topology does not change.
    ///
    /// The chosen chain is the largest chain whose atoms all lie in `candidate_atoms`, among the
    /// chains that end at a junction in `candidate_atoms`. The first chain of the largest size
    /// wins.
    /// A chain no larger than `floor(candidate_bonds / 2) - 1` changes nothing. The test is written
    /// as `size < candidate_bonds / 2`, which is the same condition without an underflow at zero or
    /// one bond.
    #[must_use]
    pub(super) fn feedback(
        &mut self,
        prepared: &Prepared,
        candidate_atoms: &IndexSet,
        candidate_bonds: usize,
    ) -> Option<IndexSet> {
        let mut best: Option<usize> = None;
        let mut best_size = 0;
        for junction in self.j.iter() {
            if !candidate_atoms.contains(junction) {
                continue;
            }
            let Some(entries) = self.endpoint_chains.get(junction) else {
                continue;
            };
            for &index in entries {
                let Some(chain) = self.chains.get(index).and_then(Option::as_ref) else {
                    continue;
                };
                let size = chain.atoms.count();
                if size > best_size && chain.atoms.is_subset(candidate_atoms) {
                    best = Some(index);
                    best_size = size;
                }
            }
        }
        let index = best?;
        if best_size < candidate_bonds / 2 {
            return None;
        }
        let chain = self.chains.get_mut(index).and_then(Option::take)?;
        let Chain { atoms, ends } = chain;
        let (first, second) = ends;
        self.w = self.w.difference(&atoms);
        self.j = self.j.difference(&atoms);
        drop_incident_bonds(prepared, &mut self.f, &atoms);
        // The rule does not peel further: a junction adjacent to the chain leaves J only when its
        // degree within the changed W is below three.
        for junction in adjacent_atoms(prepared, &atoms).iter() {
            if self.j.contains(junction) && prepared.degree_within(junction, &self.w) < 3 {
                self.j.remove(junction);
            }
        }
        detach_chain(&mut self.endpoint_chains, first, index);
        detach_chain(&mut self.endpoint_chains, second, index);
        Some(atoms)
    }
}

/// Runs one preparation pass over the current sets. The chain indexes and the reduced neighbours
/// start empty, as they do at the beginning and on every restart.
fn pass(
    prepared: &Prepared,
    topology: &mut Topology,
    preaccepted: &mut Vec<IndexSet>,
) -> Result<Pass, CatalogError> {
    let atom_count = prepared.atoms.len();
    topology.chains.clear();
    topology.endpoint_chains = vec![Vec::new(); atom_count];
    let mut reduced = vec![IndexSet::new(); atom_count];
    let mut degree_two = topology.w.difference(&topology.j);
    if degree_two.is_empty() {
        // Every working atom is a junction, so the reduced neighbours are the immediate ones.
        for junction in topology.j.iter() {
            let immediate = neighbours_within(prepared, junction, &topology.w);
            set_reduced(&mut reduced, junction, immediate);
        }
        return Ok(Pass::Complete(reduced));
    }
    let mut chain_atoms = IndexSet::new();
    let junctions: Vec<usize> = topology.j.iter().collect();
    for junction in junctions {
        if !topology.j.contains(junction) {
            continue;
        }
        // J lies inside W, so the junction neighbours within W are the neighbours within J. The
        // set is assigned at the visit, as the producer rule states. An entry that an earlier chain
        // added to this junction is replaced here, and the order is kept as specified.
        let junction_neighbours = neighbours_within(prepared, junction, &topology.j);
        set_reduced(&mut reduced, junction, junction_neighbours);
        let junction_snapshot = topology.j.clone();
        let candidates =
            IndexSet::from_indices(neighbours(prepared, junction).map(|(atom, _)| atom));
        for candidate in candidates.iter() {
            if is_blocked(&degree_two, &chain_atoms, candidate) || topology.j.contains(candidate) {
                continue;
            }
            let region = unblocked_region(prepared, candidate, &degree_two, &chain_atoms);
            let ends = junction_ends(prepared, &region, &junction_snapshot);
            match *ends.as_slice() {
                [first, second] => {
                    chain_atoms.union_with(&region);
                    record_chain(topology, &mut reduced, region, (first, second));
                }
                [end] => {
                    if remove_one_end_region(prepared, topology, preaccepted, region, end) {
                        return Ok(Pass::Restart);
                    }
                    degree_two = topology.w.difference(&topology.j);
                }
                _ => return Err(CatalogError::Unsupported),
            }
        }
    }
    Ok(Pass::Complete(reduced))
}

/// Records the chain `atoms` between the junctions `ends`, the lower one first. The chain is
/// indexed under both ends, and each end becomes a reduced neighbour of the other.
fn record_chain(
    topology: &mut Topology,
    reduced: &mut [IndexSet],
    atoms: IndexSet,
    (first, second): (usize, usize),
) {
    let index = topology.chains.len();
    if let Some(list) = topology.endpoint_chains.get_mut(first) {
        list.push(index);
    }
    if let Some(list) = topology.endpoint_chains.get_mut(second) {
        list.push(index);
    }
    if let Some(set) = reduced.get_mut(first) {
        set.insert(second);
    }
    if let Some(set) = reduced.get_mut(second) {
        set.insert(first);
    }
    topology.chains.push(Some(Chain {
        atoms,
        ends: (first, second),
    }));
}

/// Accepts the one-end region `region`, with its junction `end`, as a preaccepted cycle. It then
/// removes the region from the working sets and settles the junctions that it touched. Returns
/// `true` when a junction left `J`, so the pass must restart.
fn remove_one_end_region(
    prepared: &Prepared,
    topology: &mut Topology,
    preaccepted: &mut Vec<IndexSet>,
    region: IndexSet,
    end: usize,
) -> bool {
    let mut closed = region.clone();
    closed.insert(end);
    preaccepted.push(induced_bonds(prepared, &topology.f, &closed));
    let old_j = topology.j.clone();
    topology.w = topology.w.difference(&region);
    // The region holds only degree-two atoms, so this removes no junction.
    topology.j = topology.j.difference(&region);
    drop_incident_bonds(prepared, &mut topology.f, &region);
    let mut removed = region;
    peel_low_degree(prepared, &mut topology.w, &mut removed);
    let stale = IndexSet::from_indices(
        topology
            .j
            .iter()
            .filter(|&junction| !topology.w.contains(junction)),
    );
    topology.j = topology.j.difference(&stale);
    for junction in adjacent_atoms(prepared, &removed).iter() {
        if topology.j.contains(junction) && prepared.degree_within(junction, &topology.w) < 3 {
            topology.j.remove(junction);
        }
    }
    drop_incident_bonds(prepared, &mut topology.f, &removed);
    old_j.iter().any(|junction| !topology.j.contains(junction))
}

/// Removes from `within` each atom next to `removed` whose degree within `within` is below two,
/// and adds it to `removed`. It repeats until a scan removes nothing, because each removal can
/// lower the degree of a neighbour that the earlier scan did not reach.
fn peel_low_degree(prepared: &Prepared, within: &mut IndexSet, removed: &mut IndexSet) {
    loop {
        let mut changed = false;
        for atom in adjacent_atoms(prepared, removed).iter() {
            if within.contains(atom) && prepared.degree_within(atom, within) < 2 {
                within.remove(atom);
                removed.insert(atom);
                changed = true;
            }
        }
        if !changed {
            return;
        }
    }
}

/// The atoms reached from `start` through unblocked atoms, `start` included. An atom is blocked
/// when it lies outside `degree_two` or in a chain recorded in this pass.
#[must_use]
fn unblocked_region(
    prepared: &Prepared,
    start: usize,
    degree_two: &IndexSet,
    chain_atoms: &IndexSet,
) -> IndexSet {
    let mut region = IndexSet::new();
    region.insert(start);
    let mut stack = vec![start];
    while let Some(atom) = stack.pop() {
        for (neighbour, _) in neighbours(prepared, atom) {
            if !is_blocked(degree_two, chain_atoms, neighbour) && !region.contains(neighbour) {
                region.insert(neighbour);
                stack.push(neighbour);
            }
        }
    }
    region
}

/// Whether `atom` is blocked for the region search: it lies outside the degree-two atoms, or it
/// lies in a chain that was already recorded in this pass.
#[must_use]
fn is_blocked(degree_two: &IndexSet, chain_atoms: &IndexSet, atom: usize) -> bool {
    !degree_two.contains(atom) || chain_atoms.contains(atom)
}

/// The junctions of `junctions` that share a bond with an atom of `region`, in ascending order.
#[must_use]
fn junction_ends(prepared: &Prepared, region: &IndexSet, junctions: &IndexSet) -> Vec<usize> {
    adjacent_atoms(prepared, region)
        .iter()
        .filter(|&atom| junctions.contains(atom))
        .collect()
}

/// The seed junctions. Each junction is visited in ascending order and leaves the active set when
/// its reduced neighbours are a non-empty subset of the active set at that moment. The containment
/// is tested against the current active set, not against the original junctions.
#[must_use]
fn seed_junctions(junctions: &IndexSet, reduced: &[IndexSet]) -> Vec<usize> {
    let mut active = junctions.clone();
    for junction in junctions.iter() {
        let Some(reduced_set) = reduced.get(junction) else {
            continue;
        };
        if !reduced_set.is_empty() && reduced_set.is_subset(&active) {
            active.remove(junction);
        }
    }
    active.iter().collect()
}

/// Replaces the reduced neighbours of `atom`. An atom without a slot is left unchanged.
fn set_reduced(reduced: &mut [IndexSet], atom: usize, set: IndexSet) {
    if let Some(slot) = reduced.get_mut(atom) {
        *slot = set;
    }
}

/// Removes the first entry equal to `index` from the chain list of `endpoint`. The later entries
/// keep their order.
fn detach_chain(endpoint_chains: &mut [Vec<usize>], endpoint: usize, index: usize) {
    let Some(list) = endpoint_chains.get_mut(endpoint) else {
        return;
    };
    if let Some(position) = list.iter().position(|&entry| entry == index) {
        list.remove(position);
    }
}

/// The bonds of `bonds` whose two ends both lie in `atoms`. Each such bond touches `atoms`, so only
/// the incident entries of `atoms` are read.
#[must_use]
fn induced_bonds(prepared: &Prepared, bonds: &IndexSet, atoms: &IndexSet) -> IndexSet {
    let mut induced = IndexSet::new();
    for atom in atoms.iter() {
        for (neighbour, bond) in neighbours(prepared, atom) {
            if atoms.contains(neighbour) && bonds.contains(bond) {
                induced.insert(bond);
            }
        }
    }
    induced
}

/// Removes from `bonds` every bond that touches an atom of `atoms`.
fn drop_incident_bonds(prepared: &Prepared, bonds: &mut IndexSet, atoms: &IndexSet) {
    for atom in atoms.iter() {
        for (_, bond) in neighbours(prepared, atom) {
            bonds.remove(bond);
        }
    }
}

/// The atoms that share a bond with an atom of `atoms`. The result may contain atoms of `atoms`.
#[must_use]
fn adjacent_atoms(prepared: &Prepared, atoms: &IndexSet) -> IndexSet {
    let mut adjacent = IndexSet::new();
    for atom in atoms.iter() {
        for (neighbour, _) in neighbours(prepared, atom) {
            adjacent.insert(neighbour);
        }
    }
    adjacent
}

/// The neighbours of `atom` that lie in `within`, in ascending order without repeats.
#[must_use]
fn neighbours_within(prepared: &Prepared, atom: usize, within: &IndexSet) -> IndexSet {
    IndexSet::from_indices(
        neighbours(prepared, atom)
            .map(|(neighbour, _)| neighbour)
            .filter(|&neighbour| within.contains(neighbour)),
    )
}

/// The `(neighbour, bond)` entries of `atom` in ascending bond index. An atom outside the prepared
/// graph has none.
fn neighbours(prepared: &Prepared, atom: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
    prepared.incident.get(atom).into_iter().flatten().copied()
}
