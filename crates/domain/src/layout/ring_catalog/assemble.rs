//! Assembly of the ring catalog: the producer of each component, the global order of the records,
//! the shared-bond systems, the large-ring refinement, the representations and the derived entries.
//!
//! The records of all components are sorted once, by atom count and then by the ascending member
//! comparison of bond identifiers. Within a component this is the REA order. REA states no order
//! across components, so this sort fixes one. Records with equal keys keep their production order.
//! A ring ID is a position in this order, so a tie between equal-length rings follows the
//! identifiers. This is the identifier-tie exception described in the `ring_catalog` module
//! documentation.
//!
//! Not built here: a consumer of the large-ring auxiliary relation, caching or incremental
//! extension of the derived entries, and drawing flags. The relations are recorded as data only.

use super::Derived;
use super::bits::IndexSet;
use super::classifier::ReducedBasis;
use super::derived::{DerivedInput, DerivedOutcome, derive};
use super::high_rank::high_rank;
use super::low_rank::low_rank;
use super::prepare::{Prepared, PreparedComponent, prepare};
use super::shared::{SharedBondGroups, group_shared_bonds};
use super::{
    CatalogError, CatalogOptions, Component, DERIVED_DEPTH, LARGE_RING_MIN_ATOMS,
    LARGE_RING_NEIGHBOURS, LOW_RANK_MAX_RANK, LargeRingRelation, Refinement, Ring, RingCatalog,
    RingId, RingKind, RingSystemId, Strategy,
};
use crate::document::BondId;
use crate::graph::MoleculeGraph;

/// A record before its ring ID is known.
struct Draft {
    /// The dense bond indices of the record.
    bonds: IndexSet,
    /// The dense atom indices that the bonds span.
    atoms: IndexSet,
    /// Whether the record is a retained alternative rather than a selected basis cycle.
    alternative: bool,
}

/// A large-ring relation before the removal renumbers the records.
struct PendingRelation {
    /// The eligible selected record, as a position in the sorted records.
    candidate: usize,
    /// The other selected records that share at least two bonds with the candidate, ascending.
    neighbours: Vec<usize>,
    /// The bonds of the candidate that no neighbour covers.
    remainder: IndexSet,
}

/// Builds the ring catalog of `graph` under `options`.
///
/// # Errors
///
/// Returns the refusal of [`prepare`] for a graph the catalog cannot read, and the refusal of the
/// high-rank producer for a component it cannot build.
pub(super) fn build(
    graph: &MoleculeGraph,
    options: &CatalogOptions,
) -> Result<RingCatalog, CatalogError> {
    let prepared = prepare(graph)?;
    let mut drafts: Vec<Draft> = Vec::new();
    let mut components: Vec<Component> = Vec::new();
    for component in &prepared.components {
        if component.rank == 0 {
            continue;
        }
        let (entry, records) = produce(&prepared, component, options)?;
        components.push(entry);
        drafts.extend(records);
    }
    drafts.sort_by(|first, second| {
        first
            .atoms
            .count()
            .cmp(&second.atoms.count())
            .then_with(|| first.bonds.member_cmp(&second.bonds))
    });

    let sorted_lists = bond_lists_of(&prepared, &drafts);
    let sorted_systems = group_shared_bonds(&as_slices(&sorted_lists)).systems;
    let (drafts, large_ring_relations) = large_ring_refinement(&prepared, drafts, &sorted_systems);

    let bond_lists = bond_lists_of(&prepared, &drafts);
    let slices = as_slices(&bond_lists);
    let SharedBondGroups {
        systems,
        multi_bond_overlap: overlap,
    } = group_shared_bonds(&slices);

    let basis_positions: Vec<usize> = drafts
        .iter()
        .enumerate()
        .filter(|(_, draft)| !draft.alternative)
        .map(|(position, _)| position)
        .collect();
    let basis_bonds: Vec<&IndexSet> = drafts
        .iter()
        .filter(|draft| !draft.alternative)
        .map(|draft| &draft.bonds)
        .collect();
    let reduced = ReducedBasis::new(&basis_bonds);
    let mut rings: Vec<Ring> = Vec::with_capacity(drafts.len());
    for (position, draft) in drafts.iter().enumerate() {
        let representation = if draft.alternative {
            representation_of(&basis_positions, &reduced, &draft.bonds)
        } else {
            vec![RingId::new(position)]
        };
        rings.push(Ring {
            atoms: prepared.atom_ids(&draft.atoms),
            bonds: prepared.bond_ids(&draft.bonds),
            kind: if draft.alternative {
                RingKind::Alternative
            } else {
                RingKind::Basis
            },
            representation,
            system: RingSystemId::new(systems[position]),
        });
    }
    let initial = rings.len();

    let bond_sets: Vec<IndexSet> = drafts.iter().map(|draft| draft.bonds.clone()).collect();
    let atom_sets: Vec<IndexSet> = drafts.iter().map(|draft| draft.atoms.clone()).collect();
    let alternatives: Vec<bool> = drafts.iter().map(|draft| draft.alternative).collect();
    let input = DerivedInput {
        prepared: &prepared,
        bonds: &bond_sets,
        atoms: &atom_sets,
        alternative: &alternatives,
        systems: &systems,
        multi_bond_overlap: &overlap,
    };
    let derived = match derive(&input, DERIVED_DEPTH, options.derived_candidates) {
        DerivedOutcome::Complete {
            entries,
            candidates,
        } => {
            for entry in entries {
                let mut representation = entry.representation;
                representation.sort_unstable();
                let system = derived_system(&systems, &representation);
                rings.push(Ring {
                    atoms: prepared.atom_ids(&prepared.atoms_of(&entry.bonds)),
                    bonds: prepared.bond_ids(&entry.bonds),
                    kind: RingKind::Derived,
                    representation: representation.into_iter().map(RingId::new).collect(),
                    system,
                });
            }
            Derived::Complete { candidates }
        }
        DerivedOutcome::WorkLimit => Derived::WorkLimit {
            limit: options.derived_candidates,
        },
    };

    Ok(RingCatalog::new(
        rings,
        initial,
        components,
        large_ring_relations,
        derived,
    ))
}

/// Runs the producer of one component of cycle rank at least one. It returns the catalog entry of
/// the component and its records. The high-rank producer runs when the rank exceeds
/// [`LOW_RANK_MAX_RANK`] or when `options.force_high_rank` is set.
fn produce(
    prepared: &Prepared,
    component: &PreparedComponent,
    options: &CatalogOptions,
) -> Result<(Component, Vec<Draft>), CatalogError> {
    let strategy = if options.force_high_rank || component.rank > LOW_RANK_MAX_RANK {
        Strategy::HighRank
    } else {
        Strategy::LowRank
    };
    let (records, refinement, paths): (Vec<Draft>, Refinement, usize) = match strategy {
        Strategy::LowRank => {
            let found = low_rank(prepared, component, options.refinement_comparisons);
            let basis = found.basis.into_iter().map(|bonds| Draft {
                atoms: prepared.atoms_of(&bonds),
                bonds,
                alternative: false,
            });
            let alternatives = found.alternatives.into_iter().map(|bonds| Draft {
                atoms: prepared.atoms_of(&bonds),
                bonds,
                alternative: true,
            });
            let records: Vec<Draft> = basis.chain(alternatives).collect();
            (records, found.refinement, 0)
        }
        Strategy::HighRank => {
            let found = high_rank(prepared, component, options.high_rank_paths)?;
            let records: Vec<Draft> = found
                .records
                .into_iter()
                .map(|record| Draft {
                    atoms: prepared.atoms_of(&record.bonds),
                    bonds: record.bonds,
                    alternative: record.alternative,
                })
                .collect();
            (records, Refinement::NotRun, found.paths)
        }
    };
    let entry = Component {
        atoms: prepared.atom_ids(&IndexSet::from_indices(component.atoms.iter().copied())),
        rank: component.rank,
        strategy,
        refinement,
        paths,
    };
    Ok((entry, records))
}

/// Runs the large-ring refinement over the sorted records and removes the alternatives that it
/// retires. It returns the surviving records in their order and the relations in the order they
/// were recorded.
///
/// A candidate is a selected record of at least `LARGE_RING_MIN_ATOMS` atoms. Candidates are
/// scanned from the highest position down. Its neighbours are the other selected records that share
/// at least two bonds with it. The candidate is recorded only when one neighbour has at most half
/// the candidate's bond count in atoms. When it has at least `LARGE_RING_NEIGHBOURS` neighbours,
/// the same-size alternatives of its system that intersect it are removed. `systems` gives the
/// system of each record before this removal.
///
/// Only alternatives are removed, so every relation names surviving records, and the survivors
/// keep their order.
#[must_use]
fn large_ring_refinement(
    prepared: &Prepared,
    drafts: Vec<Draft>,
    systems: &[usize],
) -> (Vec<Draft>, Vec<LargeRingRelation>) {
    let mut removed = vec![false; drafts.len()];
    let mut pending: Vec<PendingRelation> = Vec::new();
    for candidate in (0..drafts.len()).rev() {
        let draft = &drafts[candidate];
        if draft.alternative || draft.atoms.count() < LARGE_RING_MIN_ATOMS {
            continue;
        }
        let neighbours: Vec<usize> = drafts
            .iter()
            .enumerate()
            .filter(|(other, other_draft)| {
                *other != candidate
                    && !other_draft.alternative
                    && other_draft.bonds.intersection_count(&draft.bonds) >= 2
            })
            .map(|(other, _)| other)
            .collect();
        let admits = neighbours
            .iter()
            .any(|&other| 2 * drafts[other].atoms.count() <= draft.bonds.count());
        if !admits {
            continue;
        }
        let mut covered = IndexSet::new();
        for &other in &neighbours {
            covered.union_with(&drafts[other].bonds);
        }
        let remainder = draft.bonds.difference(&covered);
        if neighbours.len() >= LARGE_RING_NEIGHBOURS {
            for (position, other) in drafts.iter().enumerate() {
                if other.alternative
                    && systems[position] == systems[candidate]
                    && other.bonds.count() == draft.bonds.count()
                    && other.bonds.intersects(&draft.bonds)
                {
                    removed[position] = true;
                }
            }
        }
        pending.push(PendingRelation {
            candidate,
            neighbours,
            remainder,
        });
    }

    // A survivor's new position is the number of survivors before it. Relations name only
    // survivors, so the positions read below are always survivors' own.
    let mut survivors_before = Vec::with_capacity(removed.len());
    let mut survivors = 0_usize;
    for &gone in &removed {
        survivors_before.push(survivors);
        if !gone {
            survivors += 1;
        }
    }
    let relations: Vec<LargeRingRelation> = pending
        .into_iter()
        .map(|relation| LargeRingRelation {
            ring: RingId::new(survivors_before[relation.candidate]),
            neighbours: relation
                .neighbours
                .iter()
                .map(|&other| RingId::new(survivors_before[other]))
                .collect(),
            remainder: prepared.bond_ids(&relation.remainder),
        })
        .collect();
    let kept: Vec<Draft> = drafts
        .into_iter()
        .zip(removed)
        .filter_map(|(draft, gone)| (!gone).then_some(draft))
        .collect();
    (kept, relations)
}

/// The ascending bond identifiers of each record.
#[must_use]
fn bond_lists_of(prepared: &Prepared, drafts: &[Draft]) -> Vec<Vec<BondId>> {
    drafts
        .iter()
        .map(|draft| prepared.bond_ids(&draft.bonds))
        .collect()
}

/// The bond lists as the slices that the shared-bond functions read.
#[must_use]
fn as_slices(bond_lists: &[Vec<BondId>]) -> Vec<&[BondId]> {
    bond_lists.iter().map(Vec::as_slice).collect()
}

/// The ascending ring IDs of the basis records whose bond sets XOR to `bonds`. It is empty when
/// `bonds` lies outside the span of the basis. Vector `k` of `reduced` is the basis record at ring
/// ID `basis_positions[k]`.
#[must_use]
fn representation_of(
    basis_positions: &[usize],
    reduced: &ReducedBasis,
    bonds: &IndexSet,
) -> Vec<RingId> {
    match reduced.represent(bonds) {
        Some(indices) => indices
            .into_iter()
            .filter_map(|index| basis_positions.get(index).copied().map(RingId::new))
            .collect(),
        None => Vec::new(),
    }
}

/// The system of a derived entry, which is the system of its lowest representing ring.
///
/// # Panics
///
/// Panics when `representation` is empty or names a ring that `systems` does not number. The
/// derived generation forms every entry from at least two representing rings of the systems it
/// was given, so neither case arises.
#[must_use]
fn derived_system(systems: &[usize], representation: &[usize]) -> RingSystemId {
    let lowest = representation
        .first()
        .copied()
        .expect("a derived entry has at least two representing rings");
    let system = systems
        .get(lowest)
        .copied()
        .expect("a representing ring of a derived entry has a system");
    RingSystemId::new(system)
}
