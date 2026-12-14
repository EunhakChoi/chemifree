//! Shared-bond ring systems of a ring catalog, and the spiro junctions between them.
//!
//! A shared-bond system groups the rings of the initial catalog that are connected by nonempty
//! bond-set intersections, transitively. A pair of rings that shares only atoms never joins a
//! system. A pair of basis rings in different systems that shares an atom is recorded as a
//! [`SpiroJunction`] instead. Pairs inside one system are not recorded as junctions.
//!
//! The systems use the system that the catalog assigned to each ring, so they follow the selected
//! catalog. They are separate from `crate::rings::RingSystem`, the biconnected-block view, which
//! this module neither reuses nor changes. Ring atoms and ring bonds are stored in strictly
//! ascending identifier order, and the helpers here rely on that order.

use std::collections::{BTreeMap, BTreeSet};

use crate::document::{AtomId, Bond, BondId, BondOrder};
use crate::graph::MoleculeGraph;
use crate::stereo::{DoubleBondState, Relation, Slot, StereoKey, StereoState};

use super::ring_catalog::shared::merge_intersection;
use super::ring_catalog::{Profile, Ring, RingCatalog, RingId, RingSystemId};

/// Two rings of one system that share at least one bond.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RingPairOverlap {
    /// The two rings, the lower catalog ID first.
    pub rings: (RingId, RingId),
    /// The shared bonds, in ascending order.
    pub bonds: Vec<BondId>,
}

/// A shared-bond ring system of the initial catalog.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharedBondSystem {
    /// The system identifier, which each of its rings carries as `system`.
    pub id: RingSystemId,
    /// The rings of the system in ascending catalog order.
    pub rings: Vec<RingId>,
    /// Every ring pair of the system with a nonempty bond intersection, in catalog order.
    pub overlaps: Vec<RingPairOverlap>,
    /// Whether some overlap shares more than one bond.
    pub multi_bond_overlap: bool,
    /// Whether an atom of a ring in the system ends a triple bond. A query bond does not count.
    pub triple_bond_endpoint: bool,
    /// Whether a ring in the system holds a double bond with a ring-relative trans configuration.
    pub trans_double_bond: bool,
}

impl SharedBondSystem {
    /// Whether the system meets the per-system conditions for a regular core.
    ///
    /// No ring pair may share more than one bond, no ring atom may end a triple bond, and no ring
    /// may hold a ring-relative trans double bond.
    #[must_use]
    pub const fn is_regular_compatible(&self) -> bool {
        !self.multi_bond_overlap && !self.triple_bond_endpoint && !self.trans_double_bond
    }
}

/// The atoms that two basis rings of different systems share.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpiroJunction {
    /// The two basis rings, the lower catalog ID first.
    pub rings: (RingId, RingId),
    /// The systems of the two rings, in the same order.
    pub systems: (RingSystemId, RingSystemId),
    /// Every atom that the two rings share, in ascending order.
    pub atoms: Vec<AtomId>,
}

/// The shared-bond systems of a catalog and the spiro junctions between them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RingSystems {
    /// The systems in ascending identifier order.
    pub systems: Vec<SharedBondSystem>,
    /// The junctions in ascending order of their basis-ring pair.
    pub junctions: Vec<SpiroJunction>,
}

/// The shared-bond systems of the initial catalog and the spiro junctions of its basis rings.
///
/// Each ring keeps the system that the catalog assigned to it. Systems are ordered by identifier
/// and junctions by basis-ring pair, so the same catalog always gives the same result. A catalog
/// that disagrees with the graph does not panic: a bond that the graph does not hold is ignored.
#[must_use]
pub fn ring_systems(graph: &MoleculeGraph, catalog: &RingCatalog) -> RingSystems {
    let mut by_system: BTreeMap<usize, Vec<(RingId, &Ring)>> = BTreeMap::new();
    for (id, ring) in selected_rings(catalog, Profile::Initial) {
        by_system
            .entry(ring.system.index())
            .or_default()
            .push((id, ring));
    }
    let triple_endpoints = triple_bond_endpoints(graph);
    let trans_bonds = ring_relative_trans_bonds(graph, catalog);
    let systems: Vec<SharedBondSystem> = by_system
        .into_iter()
        .map(|(index, members)| {
            shared_bond_system(
                RingSystemId::new(index),
                &members,
                &triple_endpoints,
                &trans_bonds,
            )
        })
        .collect();
    RingSystems {
        systems,
        junctions: spiro_junctions(catalog),
    }
}

/// The selected rings with their IDs, in ascending ID order.
fn selected_rings(catalog: &RingCatalog, profile: Profile) -> Vec<(RingId, &Ring)> {
    catalog
        .profile(profile)
        .into_iter()
        .filter_map(|id| catalog.ring(id).map(|ring| (id, ring)))
        .collect()
}

/// Spiro junctions: each pair of basis rings in different systems that shares an atom.
///
/// The junction lists every atom the pair shares.
fn spiro_junctions(catalog: &RingCatalog) -> Vec<SpiroJunction> {
    let basis = selected_rings(catalog, Profile::Basis);
    let mut junctions = Vec::new();
    for (position, &(first_id, first)) in basis.iter().enumerate() {
        for &(second_id, second) in basis.iter().skip(position + 1) {
            if first.system.index() == second.system.index() {
                continue;
            }
            let atoms = merge_intersection(&first.atoms, &second.atoms);
            if !atoms.is_empty() {
                junctions.push(SpiroJunction {
                    rings: (first_id, second_id),
                    systems: (first.system, second.system),
                    atoms,
                });
            }
        }
    }
    junctions
}

/// Builds one system from its members, which are in ascending catalog order.
fn shared_bond_system(
    id: RingSystemId,
    members: &[(RingId, &Ring)],
    triple_endpoints: &BTreeSet<AtomId>,
    trans_bonds: &BTreeSet<BondId>,
) -> SharedBondSystem {
    let mut overlaps = Vec::new();
    for (position, &(first_id, first)) in members.iter().enumerate() {
        for &(second_id, second) in members.iter().skip(position + 1) {
            let bonds = merge_intersection(&first.bonds, &second.bonds);
            if !bonds.is_empty() {
                overlaps.push(RingPairOverlap {
                    rings: (first_id, second_id),
                    bonds,
                });
            }
        }
    }
    let multi_bond_overlap = overlaps.iter().any(|overlap| overlap.bonds.len() > 1);
    let triple_bond_endpoint = members.iter().any(|(_, ring)| {
        ring.atoms
            .iter()
            .any(|atom| triple_endpoints.contains(atom))
    });
    let trans_double_bond = members
        .iter()
        .any(|(_, ring)| ring.bonds.iter().any(|bond| trans_bonds.contains(bond)));
    SharedBondSystem {
        id,
        rings: members.iter().map(|&(ring_id, _)| ring_id).collect(),
        overlaps,
        multi_bond_overlap,
        triple_bond_endpoint,
        trans_double_bond,
    }
}

/// The atoms that end a triple bond. A query bond does not count as a triple bond.
fn triple_bond_endpoints(graph: &MoleculeGraph) -> BTreeSet<AtomId> {
    graph
        .bonds()
        .filter(|(_, bond)| bond.order == BondOrder::Triple)
        .flat_map(|(_, bond)| [bond.begin, bond.end])
        .collect()
}

/// The double bonds whose stored relative configuration is trans within a ring.
///
/// Only a `Double` bond with a stated relative configuration can qualify. The configuration is
/// read in the first basis ring that holds the bond, which must have more than three atoms. The
/// reference positions are the in-ring neighbours of the two ends. A stored reference that names
/// the other position of its end flips the relation.
fn ring_relative_trans_bonds(graph: &MoleculeGraph, catalog: &RingCatalog) -> BTreeSet<BondId> {
    let bonds: BTreeMap<BondId, &Bond> = graph.bonds().collect();
    let mut trans = BTreeSet::new();
    for (key, state) in graph.stereo().iter() {
        let StereoKey::DoubleBond(bond_id) = key else {
            continue;
        };
        let StereoState::DoubleBond(DoubleBondState::Relative {
            begin_ref,
            end_ref,
            mut relation,
        }) = *state
        else {
            continue;
        };
        let Some(double) = bonds.get(&bond_id) else {
            continue;
        };
        if double.order != BondOrder::Double {
            continue;
        }
        let first_ring = catalog
            .rings_with_bond(Profile::Basis, bond_id)
            .first()
            .copied()
            .and_then(|id| catalog.ring(id));
        let Some(ring) = first_ring.filter(|ring| ring.atoms.len() > 3) else {
            continue;
        };
        let (Some(begin_neighbour), Some(end_neighbour)) = (
            ring_neighbour(&bonds, ring, double.begin, bond_id, double.end),
            ring_neighbour(&bonds, ring, double.end, bond_id, double.begin),
        ) else {
            continue;
        };
        if begin_ref != Slot::Atom(begin_neighbour) {
            relation = relation.flipped();
        }
        if end_ref != Slot::Atom(end_neighbour) {
            relation = relation.flipped();
        }
        if relation == Relation::OppositeSides {
            trans.insert(bond_id);
        }
    }
    trans
}

/// The in-ring neighbour of `atom` across a ring bond other than `bond`.
///
/// The neighbour must not be `other_end`, the far end of `bond`. Returns `None` when the ring has
/// no such bond, which happens when the catalog and the graph disagree.
fn ring_neighbour(
    bonds: &BTreeMap<BondId, &Bond>,
    ring: &Ring,
    atom: AtomId,
    bond: BondId,
    other_end: AtomId,
) -> Option<AtomId> {
    ring.bonds
        .iter()
        .filter(|&&ring_bond| ring_bond != bond)
        .filter_map(|ring_bond| bonds.get(ring_bond))
        .find_map(|candidate| {
            let neighbour = if candidate.begin == atom {
                candidate.end
            } else if candidate.end == atom {
                candidate.begin
            } else {
                return None;
            };
            (neighbour != other_end).then_some(neighbour)
        })
}
