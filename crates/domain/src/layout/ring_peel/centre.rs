//! Central-reduction candidates of a ring system.
//!
//! The REA center-reduction rule selects atoms whose reduction a later placement step may use.
//! This module only marks the candidates and reports the bonds and adjacency that placement
//! needs. It places nothing and changes no coordinates.

use std::collections::{BTreeMap, BTreeSet};

use crate::document::{AtomId, BondId};
use crate::layout::ring_catalog::{Ring, RingId};

use super::peel::GraphFacts;

/// The central-reduction candidates of one ring system.
///
/// `centres` is ascending. `bonds` is the ascending union of `E(v)` over the centres, where
/// `E(v)` is the set of system bonds incident to centre `v`. `centres_adjacent` is true when some
/// bond of the graph joins two centres. The later reconstruction then reports failure, because
/// the graph induced by the centre set must contain no bond.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CentralReduction {
    pub centres: Vec<AtomId>,
    pub bonds: Vec<BondId>,
    pub centres_adjacent: bool,
}

/// Marks the central-reduction candidates of one ring system without placing them.
///
/// The REA rule makes an atom `v` a candidate exactly when `v` lies in `S ∩ endpoints(Q)`, its
/// element number exceeds ten, and its incident system-bond set `E(v) = incident(v) ∩ B` has more
/// than one member and is a subset of `Q`. Chemifree policies for the terms:
///
/// - `rings` are the system's working rings, which are its basis rings. `S` is `system_atoms`, the
///   union of their atoms; P43 S3 narrows it to the layout set.
/// - `B` is the union of the bonds of `rings`. Chemifree takes it to equal the profile-four bond
///   union, because the alternative and derived bond sets of a system are taken to lie inside its
///   basis rings.
/// - `Q` is `singly_shared`, the singleton shared bonds of the basis pairs. `endpoints(Q)` are the
///   ends of those bonds that the graph holds.
/// - A query atom has no element number, so it is never a candidate.
/// - A bond that the graph does not hold is ignored.
///
/// `centres_adjacent` is evaluated over every bond of the graph, not only the system bonds.
#[must_use]
pub(super) fn central_reduction(
    facts: &GraphFacts,
    rings: &[(RingId, &Ring)],
    system_atoms: &BTreeSet<AtomId>,
    singly_shared: &BTreeSet<BondId>,
) -> CentralReduction {
    let system_bonds: BTreeSet<BondId> = rings
        .iter()
        .flat_map(|(_, ring)| ring.bonds.iter().copied())
        .collect();
    let endpoints: BTreeSet<AtomId> = singly_shared
        .iter()
        .filter_map(|bond_id| facts.endpoints.get(bond_id))
        .flat_map(|&(begin, end)| [begin, end])
        .collect();

    let mut incident_system_bonds: BTreeMap<AtomId, Vec<BondId>> = BTreeMap::new();
    for bond_id in &system_bonds {
        // A system bond that the graph does not hold is ignored.
        let Some(&(begin, end)) = facts.endpoints.get(bond_id) else {
            continue;
        };
        incident_system_bonds
            .entry(begin)
            .or_default()
            .push(*bond_id);
        if end != begin {
            incident_system_bonds.entry(end).or_default().push(*bond_id);
        }
    }

    let mut centres: Vec<AtomId> = Vec::new();
    let mut centre_bonds: BTreeSet<BondId> = BTreeSet::new();
    for atom_id in system_atoms {
        if !endpoints.contains(atom_id) || !facts.atoms_above_ten.contains(atom_id) {
            continue;
        }
        // An atom with no held system bond has an empty E(v), so it is never a candidate.
        let Some(incident) = incident_system_bonds.get(atom_id) else {
            continue;
        };
        let qualifies = incident.len() > 1
            && incident
                .iter()
                .all(|bond_id| singly_shared.contains(bond_id));
        if qualifies {
            centres.push(*atom_id);
            centre_bonds.extend(incident.iter().copied());
        }
    }

    let centre_set: BTreeSet<AtomId> = centres.iter().copied().collect();
    let centres_adjacent = centres.iter().any(|centre| {
        facts
            .neighbours
            .get(centre)
            .is_some_and(|next| next.iter().any(|atom| centre_set.contains(atom)))
    });
    let bonds: Vec<BondId> = centre_bonds.into_iter().collect();

    CentralReduction {
        centres,
        bonds,
        centres_adjacent,
    }
}
