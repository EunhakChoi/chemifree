//! The low-rank producer of the ring catalog, for a component of cycle rank at most
//! `LOW_RANK_MAX_RANK`.
//!
//! A component whose eligible bonds and eligible atoms are equally many is one cycle, and that
//! cycle is its only basis member. Any other component gets a fundamental cycle basis by GF(2)
//! elimination over its eligible atom rows. The pivot bonds of that elimination form a spanning
//! tree, and each free bond closes one cycle with the tree. An ordered subset refinement then
//! replaces a basis member by a strictly shorter XOR of members, and it collects the equal-length
//! XORs as alternatives.
//!
//! The refinement runs under a comparison guard. Each examined subset is one comparison, and the
//! count carries across restarts. When the guard trips, the current basis is kept and no
//! alternatives are reported, because no traversal finished. This is Chemifree policy: REA states
//! no trip outcome.
//!
//! The indices are the dense indices of the prepared graph, which follow identifier order. Every
//! ascending scan in this module is therefore an ascending identifier scan.

use super::Refinement;
use super::bits::IndexSet;
use super::prepare::{Prepared, PreparedComponent};

/// The cycle basis of one low-rank component and the outcome of its refinement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct LowRank {
    /// The basis cycles as dense bond index sets, in their final order.
    pub(super) basis: Vec<IndexSet>,
    /// The equal-length alternatives of the last completed traversal, as dense bond index sets in
    /// first-encounter order. Empty when no traversal completed.
    pub(super) alternatives: Vec<IndexSet>,
    /// What the refinement did for this component.
    pub(super) refinement: Refinement,
}

/// Builds and refines the cycle basis of `component`, examining at most `comparison_limit`
/// subsets.
///
/// The caller guarantees that the cycle rank of `component` is at most `LOW_RANK_MAX_RANK`, so
/// that every subset mask fits a `u32`. A tree has no eligible cycle, so it yields an empty basis
/// and no refinement.
#[must_use]
pub(super) fn low_rank(
    prepared: &Prepared,
    component: &PreparedComponent,
    comparison_limit: usize,
) -> LowRank {
    let bonds = component.eligible_bonds.len();
    if bonds == 0 {
        // The empty eligible lists of a tree would also pass the fast-path test below, which
        // would then report an empty cycle.
        return LowRank {
            basis: Vec::new(),
            alternatives: Vec::new(),
            refinement: Refinement::NotRun,
        };
    }
    if bonds == component.eligible_atoms.len() {
        // A single cycle: its complete eligible bond set is the only basis member.
        return LowRank {
            basis: vec![IndexSet::from_indices(
                component.eligible_bonds.iter().copied(),
            )],
            alternatives: Vec::new(),
            refinement: Refinement::NotRun,
        };
    }
    let mut basis = fundamental_basis(prepared, component);
    let (alternatives, refinement) = refine(prepared, &mut basis, comparison_limit);
    LowRank {
        basis,
        alternatives,
        refinement,
    }
}

/// The fundamental cycle basis of `component`, by GF(2) elimination over its eligible atom rows.
///
/// Row `k` holds the eligible bonds at the `k`-th eligible atom. Bonds are visited in ascending
/// order. A bond takes the first unused row that holds it as its pivot row, and that row is XORed
/// into every other row that holds the bond, so the bond stays only in its pivot row. The pivot
/// bonds form a spanning tree of the eligible part. A free bond, which no unused row can pivot,
/// closes one cycle with the pivot bonds of the pivot rows that still hold it. Cycles appear in
/// ascending order of their free bond.
#[must_use]
fn fundamental_basis(prepared: &Prepared, component: &PreparedComponent) -> Vec<IndexSet> {
    let eligible = IndexSet::from_indices(component.eligible_bonds.iter().copied());
    let mut rows: Vec<IndexSet> = component
        .eligible_atoms
        .iter()
        .map(|&atom| {
            let incident = prepared.incident.get(atom).into_iter().flatten();
            IndexSet::from_indices(
                incident
                    .map(|&(_, bond)| bond)
                    .filter(|&bond| eligible.contains(bond)),
            )
        })
        .collect();
    // The pivot bond of each row that has one.
    let mut pivot_of: Vec<Option<usize>> = vec![None; rows.len()];
    let mut pivot_bonds = IndexSet::new();
    for &bond in &component.eligible_bonds {
        let unused_holder = rows
            .iter()
            .zip(&pivot_of)
            .position(|(row, pivot)| pivot.is_none() && row.contains(bond));
        let Some(holder) = unused_holder else {
            continue;
        };
        pivot_of[holder] = Some(bond);
        pivot_bonds.insert(bond);
        let pivot_row = rows[holder].clone();
        for (index, row) in rows.iter_mut().enumerate() {
            if index != holder && row.contains(bond) {
                row.xor_with(&pivot_row);
            }
        }
    }
    component
        .eligible_bonds
        .iter()
        .copied()
        .filter(|&bond| !pivot_bonds.contains(bond))
        .map(|bond| {
            let pivots = rows
                .iter()
                .zip(&pivot_of)
                .filter(|(row, _)| row.contains(bond))
                .filter_map(|(_, pivot)| *pivot);
            IndexSet::from_indices(std::iter::once(bond).chain(pivots))
        })
        .collect()
}

/// Refines `basis` in place and returns the alternatives of the last completed traversal, with
/// the outcome of the refinement.
///
/// The nonempty subsets of the `r` members are examined in binary increasing order, with the first
/// member as the most significant bit. For three members that order is {2}, {1}, {1, 2}, {0},
/// {0, 2}, {0, 1} and {0, 1, 2}, where each number is a member position. When the XOR of a subset
/// has fewer bonds than a member has atoms, that XOR replaces the first such member in member
/// order, and the search restarts from the first subset. A traversal that finishes without any
/// replacement reports the XORs of its subsets with more than one member whose bond count equals
/// the atom count of one of those members, in first-encounter order and without duplicates.
#[must_use]
fn refine(
    prepared: &Prepared,
    basis: &mut [IndexSet],
    comparison_limit: usize,
) -> (Vec<IndexSet>, Refinement) {
    let rank = basis.len();
    if rank == 0 {
        return (Vec::new(), Refinement::NotRun);
    }
    debug_assert!(
        rank <= super::LOW_RANK_MAX_RANK,
        "a low-rank component holds at most {} cycles, found {rank}",
        super::LOW_RANK_MAX_RANK,
    );
    let mut comparisons = 0_usize;
    'restart: loop {
        let mut alternatives: Vec<IndexSet> = Vec::new();
        for mask in 1_u32..(1_u32 << rank) {
            if comparisons == comparison_limit {
                // The traversal did not finish, so it reports no alternative.
                return (Vec::new(), Refinement::Tripped { comparisons });
            }
            comparisons += 1;
            let members: Vec<usize> = (0..rank)
                .filter(|&member| (mask & (1_u32 << (rank - 1 - member))) != 0)
                .collect();
            let mut combined = IndexSet::new();
            for &member in &members {
                combined.xor_with(&basis[member]);
            }
            let count = combined.count();
            for &member in &members {
                let atoms = prepared.atoms_of(&basis[member]).count();
                if count < atoms {
                    basis[member] = combined;
                    continue 'restart;
                }
                if count == atoms && members.len() > 1 && !alternatives.contains(&combined) {
                    alternatives.push(combined.clone());
                }
            }
        }
        break 'restart (alternatives, Refinement::Complete { comparisons });
    }
}
