//! The ring-system peel planner of P43 S2. It reads the S1 ring catalog and its shared-bond
//! systems and plans each system as one unit: it finds a regular core and the order in which the
//! other rings are peeled, or the refusal that stops the system. It places nothing and produces no
//! coordinates. The result is a [`RingPeelPlan`] with one [`SystemPlan`] per system, in planning
//! order. A stop of the interrupt that [`plan_ring_systems_with`] takes is its error.
//!
//! The planner is pure: its result depends only on its inputs, and it has no side effects.
//!
//! # Chemifree policies
//!
//! Where a REA behaviour contract defines more than S2 models, or leaves a point open, the planner
//! follows these Chemifree policies:
//!
//! 1. The working set of a system is its basis rings. Alternatives and derived entries are never
//!    candidates. Q, D and P come from working-set pairs. REA's profile-four and extra-ring flags
//!    are not modelled.
//! 2. The pool is the set of rings not yet peeled. S2 has no retained or context rings and no
//!    frozen-atom expansion.
//! 3. The separator's original pool is the pool at the time of the test.
//! 4. O counts the distinct atoms that are adjacent to a ring atom and lie outside the ring.
//! 5. U counts a bond held by exactly one pool ring whose order is not `Single`, `Aromatic` or
//!    `Dative` (REA's type six). `Double`, `Triple`, `Query` and `Unknown` bonds count. A bond that
//!    the graph does not hold is not counted.
//! 6. Every S2 step has kind [`PeelKind::Regular`]. The bridge-feature bond relation is undefined,
//!    and a system with a multi-bond overlap is refused before peeling.
//! 7. Refusal precedence per system is Bridged, then LargeRing (a basis ring above
//!    [`crate::layout::MAX_RING_SIZE`] atoms), then NotRegular (the `triple_bond_endpoint` or
//!    `trans_double_bond` flag of S1), then peeling. AnalysisFailed (an empty working set, an empty
//!    shared row while more than one ring remains, or no candidate) cannot follow from these gates,
//!    so it is kept as a defensive outcome.
//! 8. S2 fixes these options: the ordinary size policy, regular peeling on, bridge peeling unused,
//!    trans relaxation off, an empty `GraphicalStereoThreeOrFourAtoms` set (stated stereo on a ring
//!    member is refused as `stereo_in_layout` before layout), a small singleton-overlap
//!    eligibility predicate that gates nothing, and no large-ring restriction.
//! 9. Each step plans the lowest-ID unplanned system that holds an atom of an already planned
//!    system. When there is none, it plans the lowest-ID unplanned system. S1 numbers systems in
//!    ascending order of their lowest ring ID, so system ID order is also ascending lowest ring ID.
//! 10. An exact priority tie keeps the earlier [`RingId`], which is catalog order. This is an
//!     identifier-tie exception to renumbering invariance.
//! 11. The bridge scalar and the size rule are pure functions with no S2 caller. P44 adds one.
//! 12. The planner asks its interrupt once before each system and once before each peel step
//!     ([`plan_ring_systems_with`], P43 S3); [`plan_ring_systems`] passes `NEVER`.

#[cfg(test)]
mod test_support {
    use std::fmt::Debug;

    /// Returns one line for each row whose result differs from its expected value. `evaluate` runs on
    /// the input of each row, and each line names the row so that a failure says which case broke.
    pub(super) fn mismatch_lines<I, T: Debug + PartialEq>(
        rows: impl IntoIterator<Item = (&'static str, I, T)>,
        evaluate: impl Fn(&I) -> T,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        for (name, input, expected) in rows {
            let got = evaluate(&input);
            if got != expected {
                lines.push(format!("{name}: expected {expected:?}, got {got:?}"));
            }
        }
        lines
    }
}

mod centre;
mod peel;
mod priority;
mod relations;

pub use centre::CentralReduction;

use std::collections::BTreeSet;

use crate::budget::{Interrupt, Interrupted, NEVER};
use crate::document::AtomId;
use crate::graph::MoleculeGraph;
use crate::layout::ring_catalog::{RingCatalog, RingId, RingSystemId};
use crate::layout::ring_system::{RingSystems, SharedBondSystem};

use peel::GraphFacts;
use relations::SystemRelations;

/// How a peel step constructs its ring.
///
/// S2 produces only `Regular`. `Bridge` is the bridge construction that P44 adds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum PeelKind {
    /// Regular peeling: the ring is attached to the part built before it.
    Regular,
    /// Bridge construction, produced from P44 on.
    Bridge,
}

/// One peeled ring of a regular core.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeelStep {
    /// The ring that this step removes from the pool.
    pub ring: RingId,
    /// How the ring is constructed.
    pub kind: PeelKind,
    /// The atoms of this ring that the rings remaining after its removal also hold. These are
    /// the part built before it, in ascending order.
    pub shared_atoms: Vec<AtomId>,
}

/// A regular core: the ring that is built first, and the peel steps of the other rings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegularCore {
    /// The ring that remains when every step has been peeled.
    pub core: RingId,
    /// The peel steps in forward (peel) order.
    pub steps: Vec<PeelStep>,
}

impl RegularCore {
    /// The rings in construction order: the core first, then the steps in reverse.
    ///
    /// Peeling order is recorded in forward order, but coordinate construction consumes each
    /// unit's entries in **reverse** order so the final core is available before peeled rings are
    /// reattached.
    #[must_use]
    pub fn construction_order(&self) -> Vec<RingId> {
        std::iter::once(self.core)
            .chain(self.steps.iter().rev().map(|step| step.ring))
            .collect()
    }
}

/// The outcome of planning one ring system.
///
/// S3 maps the refusals to layout errors: NotRegular to `ring_core_not_regular`, Bridged to
/// `fused_ring_in_layout_set` until P44, LargeRing to `large_ring_in_layout_set`, and
/// AnalysisFailed to `ring_analysis_failed`.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum PeelOutcome {
    /// The system has a regular core and the peel order of its other rings.
    RegularCore(RegularCore),
    /// The system is not regular-compatible: an atom of a ring ends a triple bond, or a ring holds
    /// a trans double bond.
    NotRegular,
    /// Two rings of the system share more than one bond.
    Bridged,
    /// A ring of the system has more than [`crate::layout::MAX_RING_SIZE`] atoms.
    LargeRing,
    /// Peeling cannot finish. The gates make this unreachable; it is a defensive outcome.
    AnalysisFailed,
}

/// The plan of one ring system.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SystemPlan {
    /// The system that this plan is for.
    pub system: RingSystemId,
    /// The regular core, or the refusal that stops the system.
    pub outcome: PeelOutcome,
    /// The central-reduction marking of the system. The planner marks candidates and places
    /// nothing; S4 places them.
    pub central_reduction: CentralReduction,
}

/// The plans of all ring systems of a catalog, in planning order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RingPeelPlan {
    /// One plan per shared-bond system, in the order in which the planner visited them.
    pub systems: Vec<SystemPlan>,
}

/// Plans every shared-bond system of `systems` as one unit and returns the plans in planning
/// order. Each system has exactly one plan, whether it is refused or not.
///
/// The REA strategy contract states the order: "Plan shared-bond systems as units. A
/// not-yet-planned ring touching the atom union of already processed units is preferred to one
/// that does not; within either encounter class use ascending supplied ring identity."
/// Chemifree applies the rule to whole systems:
///
/// - A system touches the processed atoms when it holds an atom that a planned system also holds.
///   The processed atoms are the union of the working-ring atoms of each planned system. The
///   touch class of every unplanned system is recomputed before each choice.
/// - Within each class the lowest system ID comes first. S1 numbers systems in ascending order of
///   their lowest ring ID, so system order is also ascending ring identity (policy 9).
/// - Each system is planned by `peel::plan_system`. Its central-reduction marks come from
///   `centre::central_reduction`, which is evaluated for every system, refused or not.
///
/// The same inputs always give the same plan, because the planner reads only ordered containers
/// and keeps no state between calls. A catalog that disagrees with the graph does not panic: an
/// atom or bond that the graph does not hold is ignored. It asks no interrupt;
/// [`plan_ring_systems_with`] does.
#[must_use]
pub fn plan_ring_systems(
    graph: &MoleculeGraph,
    catalog: &RingCatalog,
    systems: &RingSystems,
) -> RingPeelPlan {
    plan_ring_systems_with(graph, catalog, systems, &NEVER)
        .expect("the never-interrupt cannot interrupt")
}

/// Plans every shared-bond system of `systems` as [`plan_ring_systems`] does, asking `interrupt`
/// once before each system is planned and once before each peel step.
///
/// # Errors
///
/// The stop of `interrupt`. A stop is never a plan.
pub(crate) fn plan_ring_systems_with(
    graph: &MoleculeGraph,
    catalog: &RingCatalog,
    systems: &RingSystems,
    interrupt: &dyn Interrupt,
) -> Result<RingPeelPlan, Interrupted> {
    let facts = GraphFacts::new(graph);
    let prepared: Vec<PreparedSystem<'_>> = systems
        .systems
        .iter()
        .map(|system| {
            let relations = SystemRelations::new(catalog, system);
            let atoms: BTreeSet<AtomId> = relations
                .rings
                .iter()
                .flat_map(|&(_, ring)| ring.atoms.iter().copied())
                .collect();
            PreparedSystem {
                system,
                relations,
                atoms,
            }
        })
        .collect();
    let mut remaining: Vec<usize> = (0..prepared.len()).collect();
    let mut processed: BTreeSet<AtomId> = BTreeSet::new();
    let mut plans: Vec<SystemPlan> = Vec::with_capacity(prepared.len());
    while let Some(entry) =
        take_next(&mut remaining, &prepared, &processed).and_then(|index| prepared.get(index))
    {
        interrupt.check()?;
        let outcome = peel::plan_system(&facts, &entry.relations, entry.system, interrupt)?;
        let central_reduction = centre::central_reduction(
            &facts,
            &entry.relations.rings,
            &entry.atoms,
            &entry.relations.singly_shared,
        );
        plans.push(SystemPlan {
            system: entry.system.id,
            outcome,
            central_reduction,
        });
        processed.extend(entry.atoms.iter().copied());
    }
    Ok(RingPeelPlan { systems: plans })
}

/// The central-reduction marks of every system of `systems`, in the order of `systems.systems`:
/// the same marks that [`plan_ring_systems`] reports as [`SystemPlan::central_reduction`], found
/// without peeling. It reads no interrupt; its cost is that of the system relations.
#[must_use]
pub(crate) fn central_reductions(
    graph: &MoleculeGraph,
    catalog: &RingCatalog,
    systems: &RingSystems,
) -> Vec<CentralReduction> {
    let facts = GraphFacts::new(graph);
    systems
        .systems
        .iter()
        .map(|system| {
            let relations = SystemRelations::new(catalog, system);
            let atoms: BTreeSet<AtomId> = relations
                .rings
                .iter()
                .flat_map(|&(_, ring)| ring.atoms.iter().copied())
                .collect();
            centre::central_reduction(&facts, &relations.rings, &atoms, &relations.singly_shared)
        })
        .collect()
}

/// One system with the relations and the atom set that planning reads.
struct PreparedSystem<'a> {
    system: &'a SharedBondSystem,
    relations: SystemRelations<'a>,
    /// The union of the atoms of the working rings.
    atoms: BTreeSet<AtomId>,
}

/// Removes and returns the next system to plan from `remaining`, an ascending list of indices into
/// `prepared`: the first that touches the processed atoms, or else the first. Returns `None` when
/// `remaining` is empty or names an entry that `prepared` does not hold.
fn take_next(
    remaining: &mut Vec<usize>,
    prepared: &[PreparedSystem<'_>],
    processed: &BTreeSet<AtomId>,
) -> Option<usize> {
    let touching = remaining.iter().position(|&index| {
        prepared
            .get(index)
            .is_some_and(|entry| !entry.atoms.is_disjoint(processed))
    });
    let position = touching.unwrap_or(0);
    (position < remaining.len()).then(|| remaining.remove(position))
}
