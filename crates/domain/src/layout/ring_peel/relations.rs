//! Prepared relations of one shared-bond ring system, and the separator test of the peel planner.
//!
//! `SystemRelations` works on the basis rings of a system. It holds their bond-sharing adjacency
//! and the shared-bond flags Q, D and P of the REA cache-profile contract. `is_separator` is a pure
//! function over an adjacency list and a ring pool, so the peel loop can apply it directly.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::document::BondId;
use crate::layout::ring_catalog::{Ring, RingCatalog, RingId, RingKind};
use crate::layout::ring_system::SharedBondSystem;

/// Whether removing `candidate` from `pool` disconnects the rest of the pool.
///
/// The REA ring-strategy contract states the predicate as: "With fewer than three rings in the
/// original pool, the separation predicate is false. Otherwise grow a connected component in that
/// bond-sharing graph. The candidate is a separator when the reached count is smaller than the
/// original pool size minus one."
///
/// The Chemifree reading: the original pool is `pool` at the time of the test. `pool` holds ring
/// indices, and a duplicate counts once. `adjacency[i]` lists the indices of the rings that share
/// at least one bond with ring `i`; atom-only contact is not an edge. Adjacency entries outside
/// the pool or out of range are ignored, and a candidate that is not in the pool is not a
/// separator.
#[must_use]
pub(super) fn is_separator(adjacency: &[Vec<usize>], pool: &[usize], candidate: usize) -> bool {
    let members: BTreeSet<usize> = pool.iter().copied().collect();
    if members.len() < 3 || !members.contains(&candidate) {
        return false;
    }
    // Three or more members include a ring other than the candidate, so a seed exists.
    let Some(&seed) = members.iter().find(|&&ring| ring != candidate) else {
        return false;
    };
    let mut reached = BTreeSet::from([seed]);
    let mut queue = VecDeque::from([seed]);
    while let Some(ring) = queue.pop_front() {
        for &next in adjacency.get(ring).into_iter().flatten() {
            if next == candidate || !members.contains(&next) {
                continue;
            }
            if reached.insert(next) {
                queue.push_back(next);
            }
        }
    }
    // `members` has at least three entries, so the subtraction cannot underflow.
    reached.len() < members.len() - 1
}

/// The prepared relations of one shared-bond ring system.
///
/// The relations are prepared once per system and are not rebuilt after a peel; the peel loop
/// rebuilds only the shared rows that a peel changes. The working set is the system's basis rings.
/// This is a Chemifree policy: the REA profile-four selection and its extra-ring flags are not
/// modelled, so alternatives and derived entries are never peel candidates and carry no flags.
/// The pair overlaps come from [`SharedBondSystem::overlaps`], filtered to basis rings. Every index
/// below refers to the working set, not to the catalog.
pub(super) struct SystemRelations<'a> {
    /// The working set: the basis-kind members of the system with their IDs, in the order of
    /// `SharedBondSystem::rings`, which is ascending.
    pub(super) rings: Vec<(RingId, &'a Ring)>,
    /// For each working index, the ascending working indices of the rings that share at least one
    /// bond with it. Atom-only contact is not an edge.
    pub(super) adjacency: Vec<Vec<usize>>,
    /// Q: the bonds that are the single shared bond of some pair of working rings.
    pub(super) singly_shared: BTreeSet<BondId>,
    /// R: for each working index, whether the ring holds a bond which is the single shared bond of
    /// more than two pairs. A peeled system has no multi-bond overlap, so this equals `P\D`.
    pub(super) prepared: Vec<bool>,
}

impl<'a> SystemRelations<'a> {
    /// Prepares the relations of `system`, reading its rings from `catalog`.
    ///
    /// A ring of the system that the catalog does not hold, or that is not a basis ring, is left
    /// out of the working set, and so is every overlap that names such a ring.
    #[must_use]
    pub(super) fn new(catalog: &'a RingCatalog, system: &SharedBondSystem) -> Self {
        let rings: Vec<(RingId, &'a Ring)> = system
            .rings
            .iter()
            .filter_map(|&id| {
                catalog
                    .ring(id)
                    .filter(|ring| ring.kind == RingKind::Basis)
                    .map(|ring| (id, ring))
            })
            .collect();
        let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); rings.len()];
        let mut singly_shared: BTreeSet<BondId> = BTreeSet::new();
        // The number of working pairs whose single shared bond is each bond.
        let mut multiplicity: BTreeMap<BondId, usize> = BTreeMap::new();
        let position = |id: RingId| {
            rings
                .binary_search_by_key(&id, |&(ring_id, _)| ring_id)
                .ok()
        };
        for overlap in &system.overlaps {
            let (Some(first), Some(second)) =
                (position(overlap.rings.0), position(overlap.rings.1))
            else {
                continue;
            };
            if let Some(row) = adjacency.get_mut(first) {
                row.push(second);
            }
            if let Some(row) = adjacency.get_mut(second) {
                row.push(first);
            }
            if let [bond] = overlap.bonds.as_slice() {
                singly_shared.insert(*bond);
                let count = multiplicity.entry(*bond).or_insert(0);
                // One increment per working pair. A cycle basis has at most as many rings as the
                // graph has bonds, so the count stays far below `usize::MAX`; the saturating add
                // is only a guard.
                *count = count.saturating_add(1);
            }
        }
        let prepared: Vec<bool> = rings
            .iter()
            .map(|(_, ring)| {
                // A bond counted by more than two singleton pairs flags every ring that holds it.
                ring.bonds
                    .iter()
                    .any(|bond| multiplicity.get(bond).is_some_and(|&pairs| pairs > 2))
            })
            .collect();
        Self {
            rings,
            adjacency,
            singly_shared,
            prepared,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::mismatch_lines;
    use super::*;

    /// The adjacency of two rings that share one bond.
    fn two_rings() -> Vec<Vec<usize>> {
        vec![vec![1], vec![0]]
    }

    /// The adjacency of a chain of three rings, 0 - 1 - 2.
    fn chain_of_three() -> Vec<Vec<usize>> {
        vec![vec![1], vec![0, 2], vec![1]]
    }

    /// The adjacency of a chain of four rings, 0 - 1 - 2 - 3.
    fn chain_of_four() -> Vec<Vec<usize>> {
        vec![vec![1], vec![0, 2], vec![1, 3], vec![2]]
    }

    /// The chain of four with extra entries for ring 99, which the four-ring graph does not contain.
    fn chain_of_four_with_outside_entries() -> Vec<Vec<usize>> {
        vec![vec![1, 99], vec![0, 2, 99], vec![1, 3], vec![2, 99]]
    }

    /// The adjacency of three rings that each share a bond with the other two.
    fn triangle() -> Vec<Vec<usize>> {
        vec![vec![1, 2], vec![0, 2], vec![0, 1]]
    }
    #[test]
    fn separator_needs_three_distinct_rings_in_the_pool() {
        // A pool of fewer than three distinct rings is never separated. A repeated ring counts once.
        let cases = [
            (
                "two rings, candidate 0",
                (two_rings(), vec![0, 1], 0),
                false,
            ),
            (
                "two rings, candidate 1",
                (two_rings(), vec![0, 1], 1),
                false,
            ),
            (
                "ring 1 repeated, candidate 0",
                (two_rings(), vec![0, 1, 1], 0),
                false,
            ),
            (
                "ring 1 repeated, candidate 1",
                (two_rings(), vec![0, 1, 1], 1),
                false,
            ),
        ];
        let mismatches = mismatch_lines(cases, |(adjacency, pool, candidate)| {
            is_separator(adjacency, pool, *candidate)
        });
        assert!(
            mismatches.is_empty(),
            "separator pool-size mismatches:\n{}",
            mismatches.join("\n")
        );
    }

    #[test]
    fn separator_is_true_only_for_a_ring_whose_removal_splits_the_pool() {
        // The candidate separates when the ring count reached from one other member is smaller than
        // the pool size minus one. A chain end leaves the rest connected, and a triangle never splits.
        let cases = [
            (
                "chain of three, middle ring 1",
                (chain_of_three(), vec![0, 1, 2], 1),
                true,
            ),
            (
                "chain of three, end ring 0",
                (chain_of_three(), vec![0, 1, 2], 0),
                false,
            ),
            (
                "chain of three, end ring 2",
                (chain_of_three(), vec![0, 1, 2], 2),
                false,
            ),
            (
                "chain of four, inner ring 1",
                (chain_of_four(), vec![0, 1, 2, 3], 1),
                true,
            ),
            (
                "chain of four, inner ring 2",
                (chain_of_four(), vec![0, 1, 2, 3], 2),
                true,
            ),
            (
                "chain of four, end ring 0",
                (chain_of_four(), vec![0, 1, 2, 3], 0),
                false,
            ),
            (
                "chain of four, end ring 3",
                (chain_of_four(), vec![0, 1, 2, 3], 3),
                false,
            ),
            ("triangle, ring 0", (triangle(), vec![0, 1, 2], 0), false),
            ("triangle, ring 1", (triangle(), vec![0, 1, 2], 1), false),
            ("triangle, ring 2", (triangle(), vec![0, 1, 2], 2), false),
        ];
        let mismatches = mismatch_lines(cases, |(adjacency, pool, candidate)| {
            is_separator(adjacency, pool, *candidate)
        });
        assert!(
            mismatches.is_empty(),
            "separator reached-count mismatches:\n{}",
            mismatches.join("\n")
        );
    }

    #[test]
    fn separator_judges_only_the_pool_it_is_given() {
        // Rings outside the pool do not join the walk, so the answer depends only on the pool. A
        // candidate outside the pool is never a separator.
        let cases = [
            (
                "pool 1,2,3 of a chain of four, candidate 2",
                (chain_of_four(), vec![1, 2, 3], 2),
                true,
            ),
            (
                "pool 0,1,2 of a chain of four, candidate 0",
                (chain_of_four(), vec![0, 1, 2], 0),
                false,
            ),
            (
                "pool 0,1,2 of a chain of four, candidate 1",
                (chain_of_four(), vec![0, 1, 2], 1),
                true,
            ),
            (
                "candidate 5 is outside the pool 0..=3",
                (chain_of_four(), vec![0, 1, 2, 3], 5),
                false,
            ),
        ];
        let mismatches = mismatch_lines(cases, |(adjacency, pool, candidate)| {
            is_separator(adjacency, pool, *candidate)
        });
        assert!(
            mismatches.is_empty(),
            "separator pool-subset mismatches:\n{}",
            mismatches.join("\n")
        );
    }

    #[test]
    fn separator_ignores_adjacency_entries_outside_the_pool() {
        // Entries for ring 99 name no ring of the graph. They must neither panic nor join the walk,
        // so the answers match the plain chain of four.
        let cases = [
            (
                "outside entries, candidate 0",
                (chain_of_four_with_outside_entries(), vec![0, 1, 2, 3], 0),
                false,
            ),
            (
                "outside entries, candidate 1",
                (chain_of_four_with_outside_entries(), vec![0, 1, 2, 3], 1),
                true,
            ),
            (
                "outside entries, candidate 2",
                (chain_of_four_with_outside_entries(), vec![0, 1, 2, 3], 2),
                true,
            ),
            (
                "outside entries, candidate 3",
                (chain_of_four_with_outside_entries(), vec![0, 1, 2, 3], 3),
                false,
            ),
        ];
        let mismatches = mismatch_lines(cases, |(adjacency, pool, candidate)| {
            is_separator(adjacency, pool, *candidate)
        });
        assert!(
            mismatches.is_empty(),
            "separator outside-entry mismatches:\n{}",
            mismatches.join("\n")
        );
    }
}
