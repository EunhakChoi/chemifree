//! Peel planning of one ring system: the refusal checks and the peel loop of the P43 S2 planner.
//!
//! [`plan_system`] applies the refusals of a system in precedence order, then peels its working
//! rings one at a time. It returns the [`PeelOutcome`] of the system, or the stop of its
//! interrupt, and places nothing.

use std::collections::{BTreeMap, BTreeSet};

use crate::budget::{Interrupt, Interrupted};
use crate::document::{AtomId, BondId, BondOrder};
use crate::graph::MoleculeGraph;
use crate::layout::MAX_RING_SIZE;
use crate::layout::ring_system::SharedBondSystem;

use super::priority::{RegularInputs, RegularPriority, regular_priority};
use super::relations::{SystemRelations, is_separator};
use super::{PeelKind, PeelOutcome, PeelStep, RegularCore};

/// The graph facts that the planner reads: the neighbours of each atom, the order and the
/// endpoints of each bond, and the atoms with an element number above ten. [`GraphFacts::new`]
/// reads them once for a graph.
pub(super) struct GraphFacts {
    /// The distinct neighbours of each atom that holds a bond, over every bond of the graph.
    pub(super) neighbours: BTreeMap<AtomId, BTreeSet<AtomId>>,
    /// The order of each bond of the graph.
    orders: BTreeMap<BondId, BondOrder>,
    /// The two endpoints of each bond of the graph.
    pub(super) endpoints: BTreeMap<BondId, (AtomId, AtomId)>,
    /// The atoms whose element number exceeds ten. A query atom has no element number.
    pub(super) atoms_above_ten: BTreeSet<AtomId>,
}

impl GraphFacts {
    /// Reads the facts of `graph` in one pass over its bonds and one over its atoms.
    #[must_use]
    pub(super) fn new(graph: &MoleculeGraph) -> Self {
        let mut neighbours: BTreeMap<AtomId, BTreeSet<AtomId>> = BTreeMap::new();
        let mut orders: BTreeMap<BondId, BondOrder> = BTreeMap::new();
        let mut endpoints: BTreeMap<BondId, (AtomId, AtomId)> = BTreeMap::new();
        for (bond_id, bond) in graph.bonds() {
            neighbours.entry(bond.begin).or_default().insert(bond.end);
            neighbours.entry(bond.end).or_default().insert(bond.begin);
            orders.insert(bond_id, bond.order.clone());
            endpoints.insert(bond_id, (bond.begin, bond.end));
        }
        let atoms_above_ten = graph
            .atoms()
            .filter(|(_, atom)| {
                atom.kind
                    .element()
                    .is_some_and(|element| element.atomic_number() > 10)
            })
            .map(|(atom_id, _)| atom_id)
            .collect();
        Self {
            neighbours,
            orders,
            endpoints,
            atoms_above_ten,
        }
    }
}

/// Plans one ring system: the refusal checks, then the peel loop.
///
/// The refusals apply in this order, and the first that holds decides the outcome:
///
/// 1. [`PeelOutcome::Bridged`] when the system has a multi-bond overlap.
/// 2. [`PeelOutcome::LargeRing`] when a working ring has more than [`MAX_RING_SIZE`] atoms. This
///    order keeps the P42 rule that a fused system is refused before a large ring.
/// 3. [`PeelOutcome::NotRegular`] when the system has a triple-bond endpoint or a ring with a trans
///    double bond.
/// 4. [`PeelOutcome::AnalysisFailed`] when the working set is empty.
///
/// The regular-core condition of the lead decision D3 reads: "a core is regular-compatible when
/// every ring pair shares at most one bond, no atom is a triple-bond endpoint and no ring has a
/// TRANS double bond (S1 flags)." The first condition is `multi_bond_overlap`, and the other two
/// are the S1 flags.
///
/// The peel loop follows the REA contract: "Peel until the remaining-plus-retained count becomes
/// one, no enabled eligible candidate remains, or an error/cancellation condition is reached." S2
/// has no retained rings and no cancellation, so the count is the pool size. Each step peels the
/// non-separator of the pool with the largest regular priority. The pool holds working indices in
/// ascending ring-ID order, so a strictly larger priority replaces the best. A tie retains the
/// earlier ascending ring identity, which keeps the plan deterministic.
///
/// The recorded steps are in peel order. The core is the ring that remains in the pool, and
/// [`RegularCore::construction_order`] consumes the steps in reverse.
///
/// [`PeelOutcome::AnalysisFailed`] is defensive. The working set is connected: an alternative is a
/// simple cycle whose basis representation lies inside one component of the basis rings, so
/// alternatives never join two components. A connected pool has a non-separator candidate, and the
/// pool stays connected after each peel. Every candidate then shares at least one bond with a
/// remaining ring, so the empty-row and no-candidate outcomes cannot occur for a catalog-built
/// system.
///
/// Cost: a peel runs one separator search per pool ring. Each search is `O(k log k + E)` for `k`
/// pool rings and `E` adjacency entries, and the U and T scans cost `O(k)` per candidate bond. A
/// system therefore costs `O(k^2 (k log k + E))`, which is `O(k^3 log k)` when `E` is `O(k)`. The
/// catalog limits bound `k` and `E`. It reads no clock. It asks `interrupt` once at the start of
/// each peel step, before the candidates are scored (P43 S3).
///
/// # Errors
///
/// The stop of `interrupt`.
pub(super) fn plan_system(
    facts: &GraphFacts,
    relations: &SystemRelations<'_>,
    system: &SharedBondSystem,
    interrupt: &dyn Interrupt,
) -> Result<PeelOutcome, Interrupted> {
    if system.multi_bond_overlap {
        return Ok(PeelOutcome::Bridged);
    }
    if relations
        .rings
        .iter()
        .any(|(_, ring)| ring.atoms.len() > MAX_RING_SIZE)
    {
        return Ok(PeelOutcome::LargeRing);
    }
    if system.triple_bond_endpoint || system.trans_double_bond {
        return Ok(PeelOutcome::NotRegular);
    }
    if relations.rings.is_empty() {
        return Ok(PeelOutcome::AnalysisFailed);
    }

    let mut pool: Vec<usize> = (0..relations.rings.len()).collect();
    let mut steps: Vec<PeelStep> = Vec::new();
    while pool.len() > 1 {
        interrupt.check()?;
        let mut best: Option<(usize, RegularPriority)> = None;
        for &index in &pool {
            if is_separator(&relations.adjacency, &pool, index) {
                continue;
            }
            let Some(inputs) = regular_inputs(facts, relations, system, &pool, index) else {
                return Ok(PeelOutcome::AnalysisFailed);
            };
            let priority = regular_priority(&inputs);
            if best.is_none_or(|(_, current)| priority > current) {
                best = Some((index, priority));
            }
        }
        let Some((chosen, _)) = best else {
            return Ok(PeelOutcome::AnalysisFailed);
        };
        pool.retain(|&index| index != chosen);
        let Some(step) = peel_step(relations, &pool, chosen) else {
            return Ok(PeelOutcome::AnalysisFailed);
        };
        steps.push(step);
    }
    let Some(&last) = pool.first() else {
        return Ok(PeelOutcome::AnalysisFailed);
    };
    let Some(&(core, _)) = relations.rings.get(last) else {
        return Ok(PeelOutcome::AnalysisFailed);
    };
    Ok(PeelOutcome::RegularCore(RegularCore { core, steps }))
}

/// The peel step of the working ring `chosen`, which the caller has already removed from `pool`.
///
/// The shared atoms are the atoms of `chosen` that a ring still in `pool` also holds, in ascending
/// order. They are the part built before this ring. Returns `None` when `chosen` is not a working
/// index.
#[must_use]
fn peel_step(relations: &SystemRelations<'_>, pool: &[usize], chosen: usize) -> Option<PeelStep> {
    let (ring_id, ring) = relations.rings.get(chosen)?;
    let shared_atoms: Vec<AtomId> = ring
        .atoms
        .iter()
        .copied()
        .filter(|atom| {
            pool.iter().any(|&other| {
                relations
                    .rings
                    .get(other)
                    .is_some_and(|(_, other_ring)| other_ring.atoms.binary_search(atom).is_ok())
            })
        })
        .collect();
    Some(PeelStep {
        ring: *ring_id,
        kind: PeelKind::Regular,
        shared_atoms,
    })
}

/// The regular priority inputs of the working ring at `index` in `pool`. Returns `None` when the
/// index is not a working index or when the candidate's shared row is empty.
///
/// The shared row is rebuilt from the current pool on every call. The REA contract states:
/// "rebuild shared-bond rows from their prepared ring-neighbor relation after excluding the
/// processed retained entries, and then intersect the union of neighboring ring bonds with the
/// candidate's own bond set. Rebuild these rows after every peel." An empty shared row while
/// several rings remain is a failure, and the REA contract says: "An empty shared row while
/// multiple rings still remain is a ring-perception failure; silently assigning zero as a benign
/// priority would change planning behavior."
///
/// The U count follows the REA definition: "number of candidate bonds that belong to exactly one
/// nonretained active ring, are outside the prepared union of explicit single and style-five
/// aromatic bonds, and have native bond type other than six." Chemifree reads the nonretained
/// active rings as the current pool. It excludes the orders `Single` and `Aromatic` (the explicit
/// single and style-five aromatic bonds) and `Dative` (type six), and counts every other order,
/// including `Query` and `Unknown`. A bond that the graph does not hold does not count.
///
/// The T and F inputs are the flags before their size gates, which [`regular_priority`] applies.
#[must_use]
fn regular_inputs(
    facts: &GraphFacts,
    relations: &SystemRelations<'_>,
    system: &SharedBondSystem,
    pool: &[usize],
    index: usize,
) -> Option<RegularInputs> {
    let ring = relations.rings.get(index)?.1;

    // S: the candidate's bonds that a neighbouring ring of the current pool also holds.
    let mut neighbour_bonds: BTreeSet<BondId> = BTreeSet::new();
    for &neighbour in relations.adjacency.get(index)? {
        if pool.contains(&neighbour) {
            neighbour_bonds.extend(relations.rings.get(neighbour)?.1.bonds.iter().copied());
        }
    }
    let shared_bonds = ring
        .bonds
        .iter()
        .filter(|&bond| neighbour_bonds.contains(bond))
        .count();
    if shared_bonds == 0 {
        return None;
    }

    // R: membership in P minus D. A peeled system has no multi-bond overlap, so D is empty.
    let prepared_without_multi_overlap = relations.prepared.get(index).copied().unwrap_or(false);

    // O: the distinct atoms that are adjacent to a ring atom and lie outside the ring.
    let mut outside: BTreeSet<AtomId> = BTreeSet::new();
    for atom in &ring.atoms {
        for neighbour in facts.neighbours.get(atom).into_iter().flatten() {
            if ring.atoms.binary_search(neighbour).is_err() {
                outside.insert(*neighbour);
            }
        }
    }

    // J: the ring atoms whose graph degree is greater than two.
    let branched_atoms = ring
        .atoms
        .iter()
        .filter(|&atom| {
            facts
                .neighbours
                .get(atom)
                .is_some_and(|next| next.len() > 2)
        })
        .count();

    // U: the exclusive unsaturated bonds of the ring, as defined above.
    let exclusive_unsaturated_bonds = ring
        .bonds
        .iter()
        .filter(|&&bond| {
            let holders = pool
                .iter()
                .filter(|&&other| {
                    relations.rings.get(other).is_some_and(|(_, other_ring)| {
                        other_ring.bonds.binary_search(&bond).is_ok()
                    })
                })
                .count();
            holders == 1
                && facts.orders.get(&bond).is_some_and(|order| {
                    !matches!(
                        order,
                        BondOrder::Single | BondOrder::Aromatic | BondOrder::Dative
                    )
                })
        })
        .count();

    // T before its size gate: a three-membered ring shares a singleton bond with another
    // three-membered working ring. The other ring is any working ring, not only a pool ring.
    let shares_singleton_bond_with_three_ring = ring.atoms.len() == 3
        && ring.bonds.iter().any(|bond| {
            relations.singly_shared.contains(bond)
                && relations
                    .rings
                    .iter()
                    .enumerate()
                    .any(|(other_index, (_, other))| {
                        other_index != index
                            && other.atoms.len() == 3
                            && other.bonds.binary_search(bond).is_ok()
                    })
        });

    // F before its size gate: every bond of the ring is singly shared.
    let all_bonds_singly_shared = ring
        .bonds
        .iter()
        .all(|bond| relations.singly_shared.contains(bond));

    Some(RegularInputs {
        atoms: to_count(ring.atoms.len()),
        shared_bonds: to_count(shared_bonds),
        prepared_without_multi_overlap,
        outside_neighbours: to_count(outside.len()),
        // J: a peeled system has no multi-bond overlap, so this is false.
        pool_meets_multi_overlap: system.multi_bond_overlap,
        branched_atoms: to_count(branched_atoms),
        exclusive_unsaturated_bonds: to_count(exclusive_unsaturated_bonds),
        shares_singleton_bond_with_three_ring,
        all_bonds_singly_shared,
    })
}

/// Converts one input count to the `u16` of [`RegularInputs`].
///
/// Every count is an atom or bond count of one ring, or a count of atoms of the graph. The catalog
/// refuses graphs with more than `MAX_LAYOUT_ATOMS` atoms or `MAX_BONDS` bonds, so a catalog-built
/// count stays far below `u16::MAX` and the saturating fallback is only a guard.
#[must_use]
fn to_count(count: usize) -> u16 {
    u16::try_from(count).unwrap_or(u16::MAX)
}
