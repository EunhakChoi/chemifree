//! The ring analysis of a layout set (P43 S3): the S1 ring catalog and shared-bond systems of the
//! ring blocks that the layout set touches, and the facts that the ring checks of `prepare` read
//! from them. The catalog is built from the touched blocks only (their atoms and bonds), so its
//! size is bounded by the layout set.
//!
//! Chemifree policies: a ring-relative trans flag never fires here, because the block graph states
//! no stereo (stated stereo is refused later as `stereo_in_layout`). An atom of a multi-ring system
//! that ends a triple bond anywhere in the document makes the system not regular (REA: "no atom in
//! the triple-bond-endpoint set"). A catalog error, or a block that does not equal exactly one S1
//! system, is a failed analysis.

use std::collections::{BTreeMap, BTreeSet};

use crate::document::{Atom, AtomId, Bond, BondId, BondOrder};
use crate::graph::MoleculeGraph;
use crate::rings::RingSystem;

use super::ring_catalog::{RingCatalog, RingKind, ring_catalog};
use super::ring_peel::central_reductions;
use super::ring_system::{RingSystems, ring_systems};
use super::{LayoutError, MAX_RING_SIZE};

/// A layout ring system of more than one ring, laid out as one unit.
#[derive(Clone, Debug)]
pub(super) struct FusedSystem {
    /// The index of the system among the layout's ring systems, in planning order: its position in
    /// `RingAnalysis::systems.systems`. Ring rows report it as `system`.
    pub(super) index: usize,
    /// Its atoms, ascending.
    pub(super) atoms: Vec<AtomId>,
    /// The neighbours of every atom within the system, with the joining bond, ascending by
    /// neighbour and then by bond. Computed once, from the bonds of the whole component.
    pub(super) neighbours: BTreeMap<AtomId, Vec<(AtomId, BondId)>>,
}

impl FusedSystem {
    /// The system of `atoms` at `index`, with the adjacency among those atoms read from the bonds
    /// of `component`.
    pub(super) fn new(index: usize, atoms: Vec<AtomId>, component: &MoleculeGraph) -> Self {
        let members: BTreeSet<AtomId> = atoms.iter().copied().collect();
        let mut neighbours: BTreeMap<AtomId, Vec<(AtomId, BondId)>> =
            members.iter().map(|atom| (*atom, Vec::new())).collect();
        for (bond, data) in component.bonds() {
            if members.contains(&data.begin) && members.contains(&data.end) {
                neighbours
                    .entry(data.begin)
                    .or_default()
                    .push((data.end, bond));
                neighbours
                    .entry(data.end)
                    .or_default()
                    .push((data.begin, bond));
            }
        }
        for list in neighbours.values_mut() {
            list.sort_unstable();
        }
        Self {
            index,
            atoms,
            neighbours,
        }
    }
}

/// What the ring checks read about one touched block.
#[derive(Clone, Copy, Debug)]
pub(super) struct BlockFacts {
    /// The position of the block's S1 system in `RingAnalysis::systems.systems`.
    pub(super) system: usize,
    /// Whether the block has more than one ring (cycle rank 2 or more).
    pub(super) multi: bool,
    /// A multi-ring block whose system has a multi-bond overlap or a central-reduction candidate.
    pub(super) bridged: bool,
    /// A single ring of more than `MAX_RING_SIZE` atoms, or a multi-ring block with a basis ring
    /// of more than `MAX_RING_SIZE` atoms.
    pub(super) large: bool,
    /// A multi-ring block whose system has a triple-bond endpoint or a trans double bond, or one of
    /// whose atoms ends a triple bond of the document.
    pub(super) not_regular: bool,
}

/// The S1 analysis of the touched ring blocks.
#[derive(Clone, Debug)]
pub(super) struct RingAnalysis {
    /// The whole molecule graph of every layout component, substituents included. The ring peel
    /// planner reads it for the outside-neighbour count of S2.
    pub(super) component: MoleculeGraph,
    /// The S1 ring catalog of the atoms and bonds of the touched blocks.
    pub(super) catalog: RingCatalog,
    /// The S1 shared-bond systems, ascending by identifier, which is planning order (S2 policy 9).
    pub(super) systems: RingSystems,
    /// One entry per touched block, in the order of the `touched` slice given to [`analyse`].
    pub(super) blocks: Vec<BlockFacts>,
}

/// Analyses the touched ring blocks: builds the S1 catalog of their atoms and bonds, matches each
/// block to its shared-bond system, and reads the facts of [`BlockFacts`]. `component` is the full
/// graph of the layout components, kept for the planner.
///
/// # Errors
///
/// [`LayoutError::RingAnalysisFailed`] over every atom of the touched blocks, when the catalog
/// refuses their graph or a block does not equal exactly one system.
pub(super) fn analyse(
    atoms: &BTreeMap<AtomId, &Atom>,
    bonds: &BTreeMap<BondId, &Bond>,
    touched: &[&RingSystem],
    component: MoleculeGraph,
) -> Result<RingAnalysis, LayoutError> {
    let block_atoms: BTreeSet<AtomId> = touched
        .iter()
        .flat_map(|block| block.atoms.iter().copied())
        .collect();
    let block_bonds: BTreeSet<BondId> = touched
        .iter()
        .flat_map(|block| block.bonds.iter().copied())
        .collect();
    let failed = || LayoutError::RingAnalysisFailed {
        atoms: block_atoms.iter().copied().collect(),
    };
    // Every block atom and bond is in the document, because the blocks were read from it.
    let graph = MoleculeGraph::from_parts(
        block_atoms
            .iter()
            .map(|atom| (*atom, atoms[atom].clone()))
            .collect(),
        block_bonds
            .iter()
            .map(|bond| (*bond, bonds[bond].clone()))
            .collect(),
    );
    let catalog = ring_catalog(&graph).map_err(|_| failed())?;
    let systems = ring_systems(&graph, &catalog);
    let central = central_reductions(&graph, &catalog, &systems);
    let triple_ends: BTreeSet<AtomId> = bonds
        .values()
        .filter(|bond| bond.order == BondOrder::Triple)
        .flat_map(|bond| [bond.begin, bond.end])
        .collect();
    // The atoms of each shared-bond system, in the order of `systems.systems`.
    let system_atoms: Vec<BTreeSet<AtomId>> = systems
        .systems
        .iter()
        .map(|system| {
            system
                .rings
                .iter()
                .filter_map(|id| catalog.ring(*id))
                .flat_map(|ring| ring.atoms.iter().copied())
                .collect()
        })
        .collect();
    let mut used = vec![false; systems.systems.len()];
    let mut blocks = Vec::with_capacity(touched.len());
    for block in touched {
        let members: BTreeSet<AtomId> = block.atoms.iter().copied().collect();
        let system = system_atoms
            .iter()
            .position(|set| *set == members)
            .ok_or_else(failed)?;
        if used[system] {
            return Err(failed());
        }
        used[system] = true;
        let multi = block.cycle_rank >= 2;
        let shared = &systems.systems[system];
        let bridged = multi && (shared.multi_bond_overlap || !central[system].centres.is_empty());
        let large = if multi {
            shared
                .rings
                .iter()
                .filter_map(|id| catalog.ring(*id))
                .any(|ring| ring.kind == RingKind::Basis && ring.atoms.len() > MAX_RING_SIZE)
        } else {
            block.atoms.len() > MAX_RING_SIZE
        };
        let not_regular = multi
            && (shared.triple_bond_endpoint
                || shared.trans_double_bond
                || block.atoms.iter().any(|atom| triple_ends.contains(atom)));
        blocks.push(BlockFacts {
            system,
            multi,
            bridged,
            large,
            not_regular,
        });
    }
    if used.contains(&false) {
        return Err(failed());
    }
    Ok(RingAnalysis {
        component,
        catalog,
        systems,
        blocks,
    })
}
