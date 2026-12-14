//! The local geometry of one fused ring system (P43 S3). The core ring is a regular polygon, and
//! each peeled ring is a regular polygon of its size built on a bond that an earlier ring holds, in
//! the reverse of the peel order. The result is one frame per system, in local coordinates, with
//! the exterior sector of every system atom for the chains that attach to it. A later step places
//! the frames; nothing here changes the document or the layout.
//!
//! # REA behaviour
//!
//! The polygon is the REA regular-polygon construction in mode 2. For N >= 3 vertices, a first
//! vertex P and a reference Q, let L = |Q - P|, t = 2*pi/N, b = (pi - t)/2, r = L/(2 sin(t/2)) and
//! f = atan2(Q.y - P.y, Q.x - P.x). The start direction is a = f + b + pi, the step is +t, the
//! first edge is P-Q, the centre is C = P - r (cos a, sin a), and vertex k is
//! C + r (cos(a + k t), sin(a + k t)). With P = (0, 0) and Q = (1, 0) a six-membered ring begins
//! (0, 0), (1, 0), (1.5, sqrt(3)/2).
//!
//! The REA strategy contract says that construction "consumes each unit's entries in reverse order
//! so the final core is available before peeled rings are reattached". The REA geometry contract
//! says that "a pinned atom must retain its supplied coordinate" and that "a polygon or successful
//! arc alone does not authorize moving such an atom".
//!
//! # Chemifree policies
//!
//! Where REA is silent, or leaves an exact choice open, these rules apply.
//!
//! 1. A ring's cycle order starts at its smallest atom and runs towards the smaller of that atom's
//!    two ring neighbours.
//! 2. The core starts at the origin, with its second atom at (length, 0), and is drawn from them by
//!    the mode-2 polygon. Its orientation is only this local choice; the placement that follows
//!    turns and mirrors the frame.
//! 3. A peeled ring is anchored at the first bond of its cycle order that an already built ring
//!    holds. The built ring is the first one in construction order that holds the bond. The REA
//!    geometry contract has no peeled-ring attachment rule, so the side is a Chemifree policy: the
//!    peeled ring's centre lies on the side of the anchor bond away from the centre of the built
//!    ring that holds the anchor bond. An atom
//!    that is already placed keeps its place, and rule 4 refuses a ring that does not close. A ring
//!    with no bond held by a built ring is ring_analysis_failed.
//! 4. A frame closes when every bond inside the system has the layout bond length within
//!    RING_BOND_TOLERANCE_PT, and no two atoms of the system lie within COINCIDENT_PT. A frame
//!    that does not close is ring_core_not_regular, as for cubane, whose faces cannot close in the
//!    plane.
//! 5. The exterior sector of a system atom is the widest gap between its system neighbours that is
//!    not an interior angle of a ring of the system. A gap is interior when its two neighbours are
//!    adjacent in some ring of the system. For an atom of one ring this gap is 180 + 360/N
//!    degrees, the P42 wedge; at a fusion atom of two rings it is 360/N1 + 360/N2 degrees. An atom
//!    with no exterior gap takes its widest gap.
//! 6. Two gap widths within 1e-9 degrees tie, and the earlier gap in ascending direction order
//!    wins.
//! 8. A system with more rings than its cycle basis is not a planar ortho-fused polygon system.
//!    When the plan names a proper subset of the system's member rings (the S1 system also holds
//!    a face the basis lacks, as cubane's sixth face), the system is ring_core_not_regular.
//! 7. The construction order must name every ring of the system exactly once. Otherwise the
//!    analysis is ring_analysis_failed.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

use crate::budget::Interrupt;
use crate::document::{AtomId, BondId};

use super::chain::{Coord, bearing, normalized};
use super::fused::{FusedSystem, RingAnalysis};
use super::ring_catalog::{Ring, RingCatalog, RingId};
use super::ring_peel::{PeelOutcome, RegularCore, plan_ring_systems_with};
use super::ring_system::{RingSystems, SharedBondSystem};
use super::{COINCIDENT_PT, Halt, LayoutError, MAX_RING_SIZE};

/// The tolerance, in pt, of a ring bond of a placed fused system against the bond length.
pub(super) const RING_BOND_TOLERANCE_PT: f64 = 1e-9;
/// Two gap widths within this many degrees are a tie (policy 6).
const SECTOR_TIE_DEGREES: f64 = 1e-9;

/// The exterior sector of a system atom in the local frame: its bisector in degrees and its width.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sector {
    /// The direction of the middle of the sector, in degrees. It is not reduced to `[0, 360)`.
    pub(super) bisector: f64,
    /// The angular width of the sector, in degrees.
    pub(super) width: f64,
}

/// The local geometry of one fused system.
pub(super) struct SystemFrame {
    /// The local position of every atom of the system.
    pub(super) local: BTreeMap<AtomId, Coord>,
    /// The rings in construction order (position = peel_index), each in cycle order from its
    /// smallest atom towards the smaller of that atom's two ring neighbours.
    pub(super) rings: Vec<Vec<AtomId>>,
    /// The exterior sector of every atom of the system.
    pub(super) sectors: BTreeMap<AtomId, Sector>,
}

/// A ring that the construction has placed: its cycle and the centre of its polygon.
struct BuiltRing {
    cycle: Vec<AtomId>,
    centre: Coord,
}

/// The frames of `fused`, in the same order, each built from its regular core.
///
/// `length` is the layout bond length in pt. The planner asks `interrupt` before each system and
/// before each peel step, and the construction asks it before each ring.
///
/// # Errors
///
/// `Halt::Interrupted` when `interrupt` stops the planning or a construction step. `Halt::Refused`
/// names the system's atoms: `RingCoreNotRegular` when the planner or the closure check refuses
/// the system, `FusedRingInLayoutSet` or `LargeRingInLayoutSet` when the planner refuses it, and
/// `RingAnalysisFailed` when the analysis cannot place it.
pub(super) fn frames(
    analysis: &RingAnalysis,
    fused: &[FusedSystem],
    length: f64,
    interrupt: &dyn Interrupt,
) -> Result<Vec<SystemFrame>, Halt> {
    let systems = fused
        .iter()
        .map(|system| {
            analysis
                .systems
                .systems
                .get(system.index)
                .cloned()
                .ok_or_else(|| analysis_failed(system))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let subset = RingSystems {
        systems,
        junctions: Vec::new(),
    };
    let plan = plan_ring_systems_with(&analysis.component, &analysis.catalog, &subset, interrupt)?;
    let endpoints: BTreeMap<BondId, (AtomId, AtomId)> = analysis
        .component
        .bonds()
        .map(|(bond, data)| (bond, (data.begin, data.end)))
        .collect();
    fused
        .iter()
        .zip(&subset.systems)
        .map(|(system, shared)| {
            let entry = plan
                .systems
                .iter()
                .find(|candidate| candidate.system == shared.id)
                .ok_or_else(|| analysis_failed(system))?;
            match &entry.outcome {
                PeelOutcome::RegularCore(core) => build(
                    &analysis.catalog,
                    system,
                    shared,
                    core,
                    &endpoints,
                    length,
                    interrupt,
                ),
                PeelOutcome::NotRegular => Err(Halt::from(LayoutError::RingCoreNotRegular {
                    atoms: system.atoms.clone(),
                })),
                PeelOutcome::Bridged => Err(Halt::from(LayoutError::FusedRingInLayoutSet {
                    atoms: system.atoms.clone(),
                })),
                PeelOutcome::LargeRing => Err(Halt::from(LayoutError::LargeRingInLayoutSet {
                    atoms: system.atoms.clone(),
                    limit: MAX_RING_SIZE,
                })),
                PeelOutcome::AnalysisFailed => Err(analysis_failed(system)),
            }
        })
        .collect()
}

/// Builds the frame of one system from its regular core: each ring in construction order, then the
/// closure check and the exterior sectors.
fn build(
    catalog: &RingCatalog,
    system: &FusedSystem,
    shared: &SharedBondSystem,
    core: &RegularCore,
    endpoints: &BTreeMap<BondId, (AtomId, AtomId)>,
    length: f64,
    interrupt: &dyn Interrupt,
) -> Result<SystemFrame, Halt> {
    let failed = || analysis_failed(system);
    let order = core.construction_order();
    let members: BTreeSet<RingId> = shared.rings.iter().copied().collect();
    let named: BTreeSet<RingId> = order.iter().copied().collect();
    if named.len() != order.len() || !named.is_subset(&members) {
        return Err(failed());
    }
    if named != members {
        return Err(Halt::from(LayoutError::RingCoreNotRegular {
            atoms: system.atoms.clone(),
        }));
    }
    let mut local: BTreeMap<AtomId, Coord> = BTreeMap::new();
    let mut built: Vec<BuiltRing> = Vec::with_capacity(order.len());
    for ring_id in order {
        interrupt.check()?;
        let ring = catalog.ring(ring_id).ok_or_else(failed)?;
        let cycle = cycle_order(ring, endpoints).ok_or_else(failed)?;
        let walk = if built.is_empty() {
            let [first, second, ..] = cycle.as_slice() else {
                return Err(failed());
            };
            local.insert(*first, Coord::ORIGIN);
            local.insert(*second, Coord { x: length, y: 0.0 });
            ring_walk(&cycle, 0, false)
        } else {
            let (index, centre) = anchor(&cycle, &built).ok_or_else(failed)?;
            let count = cycle.len();
            let next = (index + 1) % count;
            let x = local.get(&cycle[index]).copied().ok_or_else(failed)?;
            let y = local.get(&cycle[next]).copied().ok_or_else(failed)?;
            let cross = (y.x - x.x) * (centre.y - x.y) - (y.y - x.y) * (centre.x - x.x);
            if cross > 0.0 {
                ring_walk(&cycle, next, true)
            } else {
                ring_walk(&cycle, index, false)
            }
        };
        let [first, second, ..] = walk.as_slice() else {
            return Err(failed());
        };
        let p = local.get(first).copied().ok_or_else(failed)?;
        let q = local.get(second).copied().ok_or_else(failed)?;
        let (centre, vertices) = polygon(p, q, walk.len());
        for (atom, vertex) in walk.iter().zip(vertices) {
            local.entry(*atom).or_insert(vertex);
        }
        built.push(BuiltRing { cycle, centre });
    }
    if system.atoms.iter().any(|atom| !local.contains_key(atom)) {
        return Err(failed());
    }
    check_closes(&local, system, length)?;
    let sectors = exterior_sectors(&local, &system.neighbours, &built).ok_or_else(failed)?;
    Ok(SystemFrame {
        local,
        rings: built.into_iter().map(|ring| ring.cycle).collect(),
        sectors,
    })
}

/// The REA mode-2 regular polygon of `size` vertices from `p` along the edge to `q`: its centre,
/// and its vertices in order, the first at `p` and the second at `q`.
#[must_use]
fn polygon(p: Coord, q: Coord, size: usize) -> (Coord, Vec<Coord>) {
    let turn = TAU / size as f64;
    let base = (PI - turn) / 2.0;
    let radius = p.distance(q) / (2.0 * (turn / 2.0).sin());
    let edge_angle = (q.y - p.y).atan2(q.x - p.x);
    let start = edge_angle + base + PI;
    let centre = Coord {
        x: p.x - radius * start.cos(),
        y: p.y - radius * start.sin(),
    };
    let vertices: Vec<Coord> = (0..size)
        .map(|vertex| {
            let angle = start + vertex as f64 * turn;
            Coord {
                x: centre.x + radius * angle.cos(),
                y: centre.y + radius * angle.sin(),
            }
        })
        .collect();
    (centre, vertices)
}

/// The atoms of `ring` in cycle order, from its smallest atom towards the smaller of that atom's
/// two ring neighbours. `None` unless the ring bonds form one simple cycle over exactly its atoms.
#[must_use]
fn cycle_order(ring: &Ring, endpoints: &BTreeMap<BondId, (AtomId, AtomId)>) -> Option<Vec<AtomId>> {
    if ring.atoms.len() < 3 {
        return None;
    }
    let mut adjacent: BTreeMap<AtomId, Vec<AtomId>> = BTreeMap::new();
    for bond in &ring.bonds {
        let (begin, end) = *endpoints.get(bond)?;
        adjacent.entry(begin).or_default().push(end);
        adjacent.entry(end).or_default().push(begin);
    }
    let two_bonds_each = adjacent.len() == ring.atoms.len()
        && ring
            .atoms
            .iter()
            .all(|atom| adjacent.get(atom).is_some_and(|next| next.len() == 2));
    if !two_bonds_each {
        return None;
    }
    let start = *ring.atoms.iter().min()?;
    let mut current = *adjacent.get(&start)?.iter().min()?;
    let mut previous = start;
    let mut cycle = vec![start];
    while current != start {
        if cycle.len() == ring.atoms.len() {
            return None;
        }
        cycle.push(current);
        let following = adjacent
            .get(&current)?
            .iter()
            .copied()
            .find(|atom| *atom != previous)?;
        previous = current;
        current = following;
    }
    (cycle.len() == ring.atoms.len()).then_some(cycle)
}

/// The atoms of `cycle` from index `start`, moving forward or backward around it, each once.
/// `start` must index `cycle`.
#[must_use]
fn ring_walk(cycle: &[AtomId], start: usize, backward: bool) -> Vec<AtomId> {
    let count = cycle.len();
    (0..count)
        .map(|step| {
            let index = if backward {
                (start + count - step) % count
            } else {
                (start + step) % count
            };
            cycle[index]
        })
        .collect()
}

/// The anchor of a peeled ring: the index in `cycle` of the first atom of its first bond, in cycle
/// order, that a built ring holds, with the centre of the first built ring that holds it.
#[must_use]
fn anchor(cycle: &[AtomId], built: &[BuiltRing]) -> Option<(usize, Coord)> {
    (0..cycle.len()).find_map(|index| {
        let first = cycle[index];
        let second = cycle[(index + 1) % cycle.len()];
        built
            .iter()
            .find(|ring| holds_bond(&ring.cycle, first, second))
            .map(|ring| (index, ring.centre))
    })
}

/// Whether `first` and `second` are neighbours in `cycle`, which closes from its last atom to its
/// first.
#[must_use]
fn holds_bond(cycle: &[AtomId], first: AtomId, second: AtomId) -> bool {
    cycle
        .iter()
        .zip(cycle.iter().cycle().skip(1))
        .any(|(&from, &to)| (from == first && to == second) || (from == second && to == first))
}

/// Refuses a frame that does not close: a bond inside the system that is not the layout bond
/// length within [`RING_BOND_TOLERANCE_PT`], or two atoms of the system within [`COINCIDENT_PT`].
fn check_closes(
    local: &BTreeMap<AtomId, Coord>,
    system: &FusedSystem,
    length: f64,
) -> Result<(), Halt> {
    let not_regular = || {
        Halt::from(LayoutError::RingCoreNotRegular {
            atoms: system.atoms.clone(),
        })
    };
    for (begin, list) in &system.neighbours {
        for (end, _) in list.iter().filter(|(end, _)| begin < end) {
            let (Some(first), Some(second)) = (local.get(begin), local.get(end)) else {
                return Err(not_regular());
            };
            if (first.distance(*second) - length).abs() > RING_BOND_TOLERANCE_PT {
                return Err(not_regular());
            }
        }
    }
    let points: Vec<Coord> = local.values().copied().collect();
    for (index, first) in points.iter().enumerate() {
        if points[index + 1..]
            .iter()
            .any(|second| first.distance(*second) <= COINCIDENT_PT)
        {
            return Err(not_regular());
        }
    }
    Ok(())
}

/// The exterior sector of every atom of a system, from the local positions of its neighbours.
/// `None` when an atom has fewer than two neighbours or a neighbour has no local position.
#[must_use]
fn exterior_sectors(
    local: &BTreeMap<AtomId, Coord>,
    neighbours: &BTreeMap<AtomId, Vec<(AtomId, BondId)>>,
    built: &[BuiltRing],
) -> Option<BTreeMap<AtomId, Sector>> {
    let corners = ring_corners(built);
    neighbours
        .iter()
        .map(|(atom, list)| {
            let here = *local.get(atom)?;
            let mut directions: Vec<(f64, AtomId)> = Vec::with_capacity(list.len());
            for (next, _) in list {
                let there = *local.get(next)?;
                directions.push((normalized(bearing(here, there)), *next));
            }
            directions.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            Some((*atom, exterior_sector(*atom, &directions, &corners)?))
        })
        .collect()
}

/// The exterior sector of `centre` from the directions of its neighbours, sorted ascending: the
/// widest gap that is not an interior angle of a ring, or the widest gap when none is exterior.
/// `None` for fewer than two neighbours.
#[must_use]
fn exterior_sector(
    centre: AtomId,
    directions: &[(f64, AtomId)],
    corners: &BTreeSet<(AtomId, AtomId, AtomId)>,
) -> Option<Sector> {
    let count = directions.len();
    if count < 2 {
        return None;
    }
    let mut exterior: Vec<Sector> = Vec::new();
    let mut every: Vec<Sector> = Vec::with_capacity(count);
    for (index, (&(start, from), &(next, to))) in directions
        .iter()
        .zip(directions.iter().cycle().skip(1))
        .enumerate()
    {
        // The last gap closes the circle, so its end is the first direction plus a full turn.
        let end = if index + 1 == count {
            next + 360.0
        } else {
            next
        };
        let width = end - start;
        let sector = Sector {
            bisector: start + width / 2.0,
            width,
        };
        every.push(sector);
        if !corners.contains(&(centre, from.min(to), from.max(to))) {
            exterior.push(sector);
        }
    }
    widest(&exterior).or_else(|| widest(&every))
}

/// The corners of the rings: for every ring atom, the pair of its two cycle neighbours, stored as
/// `(atom, lower neighbour, higher neighbour)`.
#[must_use]
fn ring_corners(built: &[BuiltRing]) -> BTreeSet<(AtomId, AtomId, AtomId)> {
    let mut corners = BTreeSet::new();
    for ring in built {
        let cycle = &ring.cycle;
        let count = cycle.len();
        for (index, &atom) in cycle.iter().enumerate() {
            let before = cycle[(index + count - 1) % count];
            let after = cycle[(index + 1) % count];
            corners.insert((atom, before.min(after), before.max(after)));
        }
    }
    corners
}

/// The widest of `sectors`. A sector replaces the widest so far only when it is wider by more than
/// [`SECTOR_TIE_DEGREES`], so a tie keeps the earlier sector.
#[must_use]
fn widest(sectors: &[Sector]) -> Option<Sector> {
    let mut best: Option<Sector> = None;
    for &sector in sectors {
        if best.is_none_or(|current| sector.width > current.width + SECTOR_TIE_DEGREES) {
            best = Some(sector);
        }
    }
    best
}

/// The refusal that the analysis cannot place `system`, naming its atoms.
fn analysis_failed(system: &FusedSystem) -> Halt {
    Halt::from(LayoutError::RingAnalysisFailed {
        atoms: system.atoms.clone(),
    })
}
