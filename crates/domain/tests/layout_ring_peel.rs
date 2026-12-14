//! Behavioural tests of the P43 S2 ring-system peel planner through its public API,
//! `plan_ring_systems`, run over a catalog built by `ring_catalog` and `ring_systems`.
//!
//! Each fixture is a public chemical structure written as 0-based atom index pairs. Bond `k` of a
//! fixture has serial `k + 1` in list order, and that order is the bond numbering that the catalog
//! ID order follows. The expected steps, kinds, shared atoms, cores, refusals and central-reduction
//! marks are hand-derived from the REA priority formulas (quoted in the comments with their values)
//! and from the documented planner rules. Ring IDs are looked up by atom set in the basis, never
//! read from planner output, so an exact tie is decided by the lower ring ID, as the contract
//! states.
//!
//! Not covered here, by design: `AnalysisFailed` (the gates make it unreachable from a catalog),
//! the `J` input (a pool that meets the multi-overlap set is refused as bridged first), and the `T`
//! input (bicyclo[1.1.0]butane is symmetric, so the wiring cannot change a choice). The pure
//! priority rows of the g1 group cover those formulas.

use std::collections::BTreeSet;
use std::error::Error;

use chemifree_domain::document::{
    Atom, AtomId, AtomRef, Bond, BondId, BondOrder, BondRef, Command, Document, DocumentId,
    NewAtomPositions, Point,
};
use chemifree_domain::element::Element;
use chemifree_domain::graph::MoleculeGraph;
use chemifree_domain::layout::ring_catalog::{
    Profile, RingCatalog, RingId, RingSystemId, ring_catalog,
};
use chemifree_domain::layout::ring_peel::{
    CentralReduction, PeelKind, PeelOutcome, PeelStep, RegularCore, RingPeelPlan, SystemPlan,
    plan_ring_systems,
};
use chemifree_domain::layout::ring_system::{RingSystems, ring_systems};
use chemifree_domain::stereo::{BondConfiguration, Relation, SlotRef};

/// The result of one test step. A `?` error names the step that failed.
type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The 0-based fixture atom `index`, whose serial is `index + 1`.
fn atom_id(index: usize) -> TestResult<AtomId> {
    let serial = u32::try_from(index + 1)?;
    let id = AtomId::from_serial(serial).ok_or("atom serials start at 1")?;
    Ok(id)
}

/// The atoms with these 0-based indices, in the order given.
fn atom_ids(indices: &[usize]) -> TestResult<Vec<AtomId>> {
    indices.iter().map(|&index| atom_id(index)).collect()
}

/// The bond with 0-based fixture index `index`, whose serial is `index + 1`.
fn bond_id(index: usize) -> TestResult<BondId> {
    let serial = u32::try_from(index + 1)?;
    let id = BondId::from_serial(serial).ok_or("bond serials start at 1")?;
    Ok(id)
}

/// A graph whose atoms carry the element symbols `symbols`, joined by `bonds`, each given by its
/// 0-based ends and its order. Bond `k` has serial `k + 1`.
fn molecule_of(symbols: &[&str], bonds: &[(usize, usize, BondOrder)]) -> TestResult<MoleculeGraph> {
    let mut atoms = Vec::with_capacity(symbols.len());
    for (index, symbol) in symbols.iter().enumerate() {
        let element =
            Element::from_symbol(symbol).ok_or_else(|| format!("unknown element {symbol}"))?;
        atoms.push((atom_id(index)?, Atom::from(element)));
    }
    let mut records = Vec::with_capacity(bonds.len());
    for (index, (begin, end, order)) in bonds.iter().enumerate() {
        let bond = Bond::new(atom_id(*begin)?, atom_id(*end)?, order.clone());
        records.push((bond_id(index)?, bond));
    }
    Ok(MoleculeGraph::from_parts(atoms, records))
}

/// A graph of `atom_count` carbons joined by `bonds`.
fn molecule(atom_count: usize, bonds: &[(usize, usize, BondOrder)]) -> TestResult<MoleculeGraph> {
    let symbols = vec!["C"; atom_count];
    molecule_of(&symbols, bonds)
}

/// `count` element symbols, `symbol` at the atoms of `special` and carbon everywhere else.
fn symbols_with(count: usize, special: &[usize], symbol: &'static str) -> Vec<&'static str> {
    (0..count)
        .map(|index| {
            if special.contains(&index) {
                symbol
            } else {
                "C"
            }
        })
        .collect()
}

/// Single bonds between the given 0-based pairs, in order.
fn singles(pairs: &[(usize, usize)]) -> Vec<(usize, usize, BondOrder)> {
    pairs
        .iter()
        .map(|&(begin, end)| (begin, end, BondOrder::Single))
        .collect()
}

/// The bonds of a simple ring of `size` atoms: bond `k` joins atom `k` to atom `k + 1`, wrapping.
/// Bond 0 has order `first` and the others are single.
fn ring_bonds(size: usize, first: BondOrder) -> Vec<(usize, usize, BondOrder)> {
    (0..size)
        .map(|index| {
            let order = if index == 0 {
                first.clone()
            } else {
                BondOrder::Single
            };
            (index, (index + 1) % size, order)
        })
        .collect()
}

/// The distinct edges of `rings`, each as an ascending pair of 0-based atom indices. A bond that
/// two rings share is listed once.
fn cycle_edges(rings: &[&[usize]]) -> Vec<(usize, usize)> {
    let mut edges: BTreeSet<(usize, usize)> = BTreeSet::new();
    for ring in rings {
        for (&first, &second) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            edges.insert((first.min(second), first.max(second)));
        }
    }
    edges.into_iter().collect()
}

/// A graph of carbons whose single bonds are the edges of `rings`. Bonds are numbered in
/// ascending order of their atom pairs.
fn cycles(rings: &[&[usize]]) -> TestResult<MoleculeGraph> {
    let atom_count = rings
        .iter()
        .flat_map(|ring| ring.iter())
        .max()
        .map_or(0, |&max| max + 1);
    molecule(atom_count, &singles(&cycle_edges(rings)))
}

/// The bond that joins the 0-based atoms `first` and `second`.
fn bond_between(graph: &MoleculeGraph, first: usize, second: usize) -> TestResult<BondId> {
    let (a, b) = (atom_id(first)?, atom_id(second)?);
    let found = graph
        .bonds()
        .find(|(_, bond)| (bond.begin, bond.end) == (a, b) || (bond.begin, bond.end) == (b, a));
    let (id, _) = found.ok_or_else(|| format!("no bond joins atoms {first} and {second}"))?;
    Ok(id)
}

/// The catalog of `graph`, its shared-bond systems and the peel plan of those systems.
fn plan_of(graph: &MoleculeGraph) -> TestResult<(RingCatalog, RingSystems, RingPeelPlan)> {
    let catalog = ring_catalog(graph)?;
    let systems = ring_systems(graph, &catalog);
    let plan = plan_ring_systems(graph, &catalog, &systems);
    Ok((catalog, systems, plan))
}

/// The basis ring whose atoms are exactly `indices`. The lookup is by atom set, so the ring ID is
/// the catalog's own, not the planner's.
fn basis_ring(catalog: &RingCatalog, indices: &[usize]) -> TestResult<RingId> {
    let mut wanted = atom_ids(indices)?;
    wanted.sort();
    let found: Vec<RingId> = catalog
        .profile(Profile::Basis)
        .into_iter()
        .filter(|&id| catalog.ring(id).is_some_and(|ring| ring.atoms == wanted))
        .collect();
    match found.as_slice() {
        [id] => Ok(*id),
        others => Err(format!(
            "expected one basis ring on {indices:?}, found {}",
            others.len()
        )
        .into()),
    }
}

/// The ring system that holds `ring`.
fn system_of(systems: &RingSystems, ring: RingId) -> TestResult<RingSystemId> {
    let found: Vec<RingSystemId> = systems
        .systems
        .iter()
        .filter(|system| system.rings.contains(&ring))
        .map(|system| system.id)
        .collect();
    match found.as_slice() {
        [id] => Ok(*id),
        others => Err(format!("ring {ring:?} is in {} systems", others.len()).into()),
    }
}

/// The plan of the only ring system of `plan`.
fn sole_system(plan: &RingPeelPlan) -> TestResult<&SystemPlan> {
    match plan.systems.as_slice() {
        [only] => Ok(only),
        others => Err(format!("expected one ring system, found {}", others.len()).into()),
    }
}

/// The plan of the ring system `system`.
fn plan_for(plan: &RingPeelPlan, system: RingSystemId) -> TestResult<&SystemPlan> {
    plan.systems
        .iter()
        .find(|planned| planned.system == system)
        .ok_or_else(|| format!("no plan for system {}", system.index()).into())
}

/// The regular core of `outcome`, or an error that names the outcome that was found.
fn regular_core(outcome: &PeelOutcome) -> TestResult<&RegularCore> {
    match outcome {
        PeelOutcome::RegularCore(core) => Ok(core),
        other => Err(format!("expected a regular core, found {other:?}").into()),
    }
}

/// A regular peel step that removes `ring`, sharing the 0-based atoms `shared` with the part built
/// before it.
fn peel(ring: RingId, shared: &[usize]) -> TestResult<PeelStep> {
    Ok(PeelStep {
        ring,
        kind: PeelKind::Regular,
        shared_atoms: atom_ids(shared)?,
    })
}

/// The order of naphthalene's bonds for Kekulé: double bonds at bond indices 1, 3, 5, 7 and 9.
const KEKULE_DOUBLE_INDICES: [usize; 5] = [1, 3, 5, 7, 9];

/// The Kekulé order of naphthalene's bonds.
fn kekule_order(index: usize) -> BondOrder {
    if KEKULE_DOUBLE_INDICES.contains(&index) {
        BondOrder::Double
    } else {
        BondOrder::Single
    }
}

/// The edges of naphthalene with ring A (atoms 0 to 5) numbered first. Serials 1 to 6 close ring A,
/// serials 7 to 11 close ring B (atoms 4, 5, 6, 7, 8, 9), and serial 5, the pair 4-5, is the fusion
/// bond.
const NAPHTHALENE_EDGES: [(usize, usize); 11] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (4, 5),
    (5, 0),
    (4, 6),
    (6, 7),
    (7, 8),
    (8, 9),
    (9, 5),
];

/// The bonds of naphthalene. Bond `k` (0-based) has the order `order_of(k)`.
fn naphthalene_bonds(order_of: impl Fn(usize) -> BondOrder) -> Vec<(usize, usize, BondOrder)> {
    NAPHTHALENE_EDGES
        .iter()
        .enumerate()
        .map(|(index, &(begin, end))| (begin, end, order_of(index)))
        .collect()
}

/// Naphthalene of carbons with the bond orders of `order_of`.
fn naphthalene_with(order_of: impl Fn(usize) -> BondOrder) -> TestResult<MoleculeGraph> {
    molecule(10, &naphthalene_bonds(order_of))
}

/// Anthracene with the middle ring (atoms 0 to 5) numbered first, so that it has the lowest ring
/// ID. Ring E1 (atoms 0, 1, 6 to 9) shares bond 0-1 with the middle ring, and ring E2 (atoms 3, 4,
/// 10 to 13) shares the opposite bond 3-4.
fn anthracene_middle_first() -> TestResult<MoleculeGraph> {
    molecule(
        14,
        &singles(&[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (4, 5),
            (5, 0),
            (1, 6),
            (6, 7),
            (7, 8),
            (8, 9),
            (9, 0),
            (4, 10),
            (10, 11),
            (11, 12),
            (12, 13),
            (13, 3),
        ]),
    )
}

/// Phenanthrene with the middle ring (atoms 0 to 5) numbered first. Its fusion bonds are 1-2,
/// shared with ring E1 (atoms 1, 2, 6 to 9), and 5-0, shared with ring E2 (atoms 0, 5, 10 to 13).
/// Bond 0-1
/// separates them on one side, so the fusion is angular.
fn phenanthrene_middle_first() -> TestResult<MoleculeGraph> {
    molecule(
        14,
        &singles(&[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (4, 5),
            (5, 0),
            (2, 6),
            (6, 7),
            (7, 8),
            (8, 9),
            (9, 1),
            (0, 10),
            (10, 11),
            (11, 12),
            (12, 13),
            (13, 5),
        ]),
    )
}

/// The four six-membered rings of pyrene, on 16 atoms. Atoms 14 and 15 are the two interior atoms.
fn pyrene_rings() -> [&'static [usize]; 4] {
    [
        &[0, 1, 2, 14, 12, 13],
        &[2, 3, 4, 5, 15, 14],
        &[5, 6, 7, 8, 9, 15],
        &[9, 10, 11, 12, 14, 15],
    ]
}

/// Pyrene with the atoms of `special` carrying `symbol` and the others carbon.
fn pyrene_with(special: &[usize], symbol: &'static str) -> TestResult<MoleculeGraph> {
    let symbols = symbols_with(16, special, symbol);
    molecule_of(&symbols, &singles(&cycle_edges(&pyrene_rings())))
}

/// Fluorene (13 atoms). The five-membered ring is atoms 0 to 4, ring A is atoms 1, 2, 5 to 8 and
/// ring B is atoms 3, 4, 9 to 12. The bonds are listed so that ring A's bonds have the lower
/// serials.
fn fluorene() -> TestResult<MoleculeGraph> {
    molecule(
        13,
        &singles(&[
            (1, 2),
            (2, 8),
            (8, 7),
            (7, 6),
            (6, 5),
            (5, 1),
            (0, 1),
            (0, 4),
            (2, 3),
            (3, 4),
            (3, 9),
            (9, 10),
            (10, 11),
            (11, 12),
            (12, 4),
        ]),
    )
}

/// Gonane, the steroid nucleus: six-membered rings A (atoms 0 to 5), B (4 to 9) and C (6, 7, 10 to
/// 13) in a path, and five-membered ring D (10, 11, 14 to 16) fused to C.
fn gonane() -> TestResult<MoleculeGraph> {
    cycles(&[
        &[0, 1, 2, 3, 4, 5],
        &[4, 5, 6, 7, 8, 9],
        &[6, 7, 10, 11, 12, 13],
        &[10, 11, 14, 15, 16],
    ])
}

/// Indane: a benzene ring (atoms 0 to 5) fused to a cyclopentane (atoms 0, 1, 6 to 8).
fn indane() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3, 4, 5], &[0, 1, 6, 7, 8]])
}

/// Azulene: a seven-membered ring (atoms 0 to 6) fused to a five-membered ring (atoms 0, 1, 7 to
/// 9).
fn azulene() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3, 4, 5, 6], &[0, 1, 7, 8, 9]])
}

/// Coronene (24 atoms): a central six-membered ring (atoms 0 to 5) and six outer rings. Outer ring
/// k is atoms k, k+1, 6+(k+1), 12+k, 18+k and 6+k. It shares bond k to k+1 with the centre and one
/// bond with each neighbouring outer ring. The centre's bonds come first, so it has the lowest ring
/// ID.
fn coronene() -> TestResult<MoleculeGraph> {
    let mut edges: Vec<(usize, usize)> = (0..6).map(|k| (k, (k + 1) % 6)).collect();
    edges.extend((0..6).map(|k| (k, 6 + k)));
    for k in 0..6 {
        let next = (k + 1) % 6;
        edges.push((6 + next, 12 + k));
        edges.push((12 + k, 18 + k));
        edges.push((18 + k, 6 + k));
    }
    molecule(24, &singles(&edges))
}

/// Propellane [2.2.3]: bridgeheads 0 and 1 with bridges 2-3, 4-5 and 6-7-8. All three rings share
/// the central bond 0-1, so each ring is prepared and R holds for all of them.
fn propellane() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 2, 3, 1], &[0, 4, 5, 1], &[0, 6, 7, 8, 1]])
}

/// Spiro[4.5]decane: a five-membered and a six-membered ring that share atom 0 only.
fn spiro_4_5() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3, 4], &[0, 5, 6, 7, 8, 9]])
}

/// Three rings: cyclopropane (0 to 2), cyclobutane (3 to 6, separate) and a cyclopentane (0, 7 to
/// 10) that shares atom 0 with the cyclopropane.
fn system_order() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2], &[3, 4, 5, 6], &[0, 7, 8, 9, 10]])
}

/// Norbornane: two five-membered rings that share two bonds at the one-atom bridge 6.
fn norbornane() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3, 6], &[0, 5, 4, 3, 6]])
}

/// Adamantane: four bridgehead atoms (0 to 3) and six CH2 atoms, each between two bridgeheads.
fn adamantane() -> TestResult<MoleculeGraph> {
    cycles(&[
        &[0, 4, 1, 7, 2, 5],
        &[0, 4, 1, 8, 3, 6],
        &[0, 5, 2, 9, 3, 6],
        &[1, 7, 2, 9, 3, 8],
    ])
}

/// Cyclooctyne: an eight-membered ring with one triple bond inside the ring.
fn cyclooctyne() -> TestResult<MoleculeGraph> {
    molecule(8, &ring_bonds(8, BondOrder::Triple))
}

/// An alkyne inside a fourteen-membered ring.
fn cyclotetradecyne() -> TestResult<MoleculeGraph> {
    molecule(14, &ring_bonds(14, BondOrder::Triple))
}

/// A simple ring of `size` carbons with single bonds.
fn cyclo(size: usize) -> TestResult<MoleculeGraph> {
    let ring: Vec<usize> = (0..size).collect();
    cycles(&[ring.as_slice()])
}

/// Bicyclo[2.2.1]hept-2-yne: norbornane with a triple bond inside one five-membered ring, so ring
/// atoms 2 and 3 end a triple bond.
fn norbornyne() -> TestResult<MoleculeGraph> {
    let bonds = vec![
        (0, 1, BondOrder::Single),
        (1, 2, BondOrder::Single),
        (2, 3, BondOrder::Triple),
        (3, 6, BondOrder::Single),
        (6, 0, BondOrder::Single),
        (0, 5, BondOrder::Single),
        (5, 4, BondOrder::Single),
        (4, 3, BondOrder::Single),
    ];
    molecule(7, &bonds)
}

/// Norbornane with an ethynyl group on ring atom 1. The triple bond joins the exocyclic atoms 7
/// and 8, so no ring atom ends it.
fn ethynylnorbornane() -> TestResult<MoleculeGraph> {
    let mut bonds = singles(&[
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 6),
        (6, 0),
        (0, 5),
        (5, 4),
        (4, 3),
        (1, 7),
    ]);
    bonds.push((7, 8, BondOrder::Triple));
    molecule(9, &bonds)
}

/// Bicyclo[11.1.1]pentadecane: bridgeheads 0 and 1, one-atom bridges 2 and 3, and an eleven-atom
/// bridge (4 to 14). The four-membered ring and the two fourteen-membered rings share two bonds.
fn bicyclo_11_1_1_pentadecane() -> TestResult<MoleculeGraph> {
    molecule(
        15,
        &singles(&[
            (0, 2),
            (2, 1),
            (0, 3),
            (3, 1),
            (0, 4),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 8),
            (8, 9),
            (9, 10),
            (10, 11),
            (11, 12),
            (12, 13),
            (13, 14),
            (14, 1),
        ]),
    )
}

/// Phenalene (13 atoms). The centre, atom 0, is bonded to atoms 1, 2 and 3, and the three
/// six-membered rings share the spokes 0-1, 0-2 and 0-3. `symbol` is the element of atom 0, and the
/// other atoms are carbon.
fn phenalene_with(symbol: &'static str) -> TestResult<MoleculeGraph> {
    let edges = [
        (0, 1),
        (0, 2),
        (0, 3),
        (1, 4),
        (4, 5),
        (5, 6),
        (6, 2),
        (2, 7),
        (7, 8),
        (8, 9),
        (9, 3),
        (3, 10),
        (10, 11),
        (11, 12),
        (12, 1),
    ];
    molecule_of(&symbols_with(13, &[0], symbol), &singles(&edges))
}

/// Naphthalene with the atom `special` carrying silicon and the others carbon.
fn naphthalene_with_silicon(special: &[usize]) -> TestResult<MoleculeGraph> {
    let symbols = symbols_with(10, special, "Si");
    molecule_of(&symbols, &naphthalene_bonds(|_| BondOrder::Single))
}

/// Spiro[4.5]decane with the spiro atom carrying silicon.
fn silaspiro_4_5() -> TestResult<MoleculeGraph> {
    let symbols = symbols_with(10, &[0], "Si");
    molecule_of(
        &symbols,
        &singles(&cycle_edges(&[&[0, 1, 2, 3, 4], &[0, 5, 6, 7, 8, 9]])),
    )
}

/// Trans-cyclooctene (or cis) as a document. Bond 0 is the double bond a1=a2, and the stored
/// relation names the ring neighbours a8 (index 7) and a3 (index 2).
fn trans_cyclooctene(relation: Relation) -> TestResult<MoleculeGraph> {
    let mut document = build_document(8, &ring_bonds(8, BondOrder::Double))?;
    set_relative(&mut document, 0, 7, 2, relation)?;
    Ok(MoleculeGraph::from_document(&document))
}

/// A document of `atom_count` carbons joined by `bonds`, with no stereo stated.
fn build_document(atom_count: usize, bonds: &[(usize, usize, BondOrder)]) -> TestResult<Document> {
    let id = DocumentId::parse("ring-peel").ok_or("the fixture id is canonical")?;
    let mut document = Document::new(id, "Ring peel")?;
    let mut commands = Vec::with_capacity(atom_count + bonds.len());
    for index in 0..atom_count {
        commands.push(Command::AddAtom {
            atom: Atom::from(Element::CARBON),
            positions: NewAtomPositions::Single(Point::new(f64::from(u32::try_from(index)?), 0.0)?),
            bond_to: None,
        });
    }
    for (begin, end, order) in bonds {
        commands.push(Command::AddBond {
            begin: AtomRef::Created(*begin),
            end: AtomRef::Created(*end),
            order: order.clone(),
        });
    }
    document.apply(&commands)?;
    Ok(document)
}

/// States the relative configuration of the double bond with 0-based index `bond`, naming the
/// 0-based neighbours `begin` and `end` of its begin and end atoms.
fn set_relative(
    document: &mut Document,
    bond: usize,
    begin: usize,
    end: usize,
    relation: Relation,
) -> TestResult {
    let configuration = BondConfiguration::Relative {
        begin_neighbor: SlotRef::Atom(AtomRef::Id(atom_id(begin)?)),
        end_neighbor: SlotRef::Atom(AtomRef::Id(atom_id(end)?)),
        relation,
    };
    document.apply(&[Command::SetBondConfiguration {
        bond: BondRef::Id(bond_id(bond)?),
        configuration: Some(configuration),
    }])?;
    Ok(())
}

/// Every planning fixture of the determinism check, with a label for each.
fn planning_fixtures() -> TestResult<Vec<(&'static str, MoleculeGraph)>> {
    Ok(vec![
        ("naphthalene", naphthalene_with(|_| BondOrder::Single)?),
        ("naphthalene Kekule", naphthalene_with(kekule_order)?),
        ("anthracene", anthracene_middle_first()?),
        ("phenanthrene", phenanthrene_middle_first()?),
        ("pyrene", pyrene_with(&[], "C")?),
        ("fluorene", fluorene()?),
        ("gonane", gonane()?),
        ("indane", indane()?),
        ("azulene", azulene()?),
        ("coronene", coronene()?),
        ("propellane", propellane()?),
        ("spiro[4.5]decane", spiro_4_5()?),
        ("system order", system_order()?),
        ("norbornane", norbornane()?),
        ("adamantane", adamantane()?),
        ("cyclooctyne", cyclooctyne()?),
        ("cyclododecane", cyclo(12)?),
        ("cyclotridecane", cyclo(13)?),
        ("bicyclo[11.1.1]pentadecane", bicyclo_11_1_1_pentadecane()?),
        ("cyclotetradecyne", cyclotetradecyne()?),
        ("phenalene with silicon", phenalene_with("Si")?),
        (
            "trans-cyclooctene",
            trans_cyclooctene(Relation::OppositeSides)?,
        ),
    ])
}

#[test]
fn naphthalene_equal_priorities_peel_the_lower_ring_id() -> TestResult {
    let graph = naphthalene_with(|_| BondOrder::Single)?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let ring_a = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5])?;
    let ring_b = basis_ring(&catalog, &[4, 5, 6, 7, 8, 9])?;
    assert!(
        ring_a < ring_b,
        "fixture: ring A must hold the lower ID, got {ring_a:?} and {ring_b:?}"
    );
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // Each ring has N=6, S=1 and U=0, so its priority is -99994 - 100 = -100094. The two are tied,
    // and the tie keeps ring A, the lower ID, for peeling. B is therefore the core.
    assert_eq!(
        core.core, ring_b,
        "naphthalene: the tie must peel ring A and keep B as the core"
    );
    assert_eq!(
        core.steps,
        vec![peel(ring_a, &[4, 5])?],
        "naphthalene: peeled ring A shares atoms 4 and 5 with B"
    );
    assert_eq!(
        core.construction_order(),
        vec![ring_b, ring_a],
        "naphthalene: the core is built first, then ring A"
    );
    Ok(())
}

#[test]
fn naphthalene_kekule_double_bonds_move_the_core_through_u() -> TestResult {
    let graph = naphthalene_with(kekule_order)?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let ring_a = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5])?;
    let ring_b = basis_ring(&catalog, &[4, 5, 6, 7, 8, 9])?;
    assert!(
        ring_a < ring_b,
        "fixture: ring A must hold the lower ID, got {ring_a:?} and {ring_b:?}"
    );
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // A holds three exclusive double bonds, so U=3 and its priority is -100094 - 3000 = -103094.
    // B holds two, so U=2 and its priority is -100094 - 2000 = -102094. The larger B wins, so B is
    // peeled and A is the core. This reverses the all-single tie above.
    assert_eq!(
        core.core, ring_a,
        "naphthalene Kekule: ring A (U=3) must be the core, not the peeled ring"
    );
    assert_eq!(
        core.steps,
        vec![peel(ring_b, &[4, 5])?],
        "naphthalene Kekule: peeled ring B shares atoms 4 and 5 with A"
    );
    assert_eq!(
        core.construction_order(),
        vec![ring_a, ring_b],
        "naphthalene Kekule: the core is built first, then ring B"
    );
    Ok(())
}

#[test]
fn naphthalene_aromatic_bonds_do_not_count_as_unsaturated() -> TestResult {
    let graph = naphthalene_with(|_| BondOrder::Aromatic)?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let ring_a = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5])?;
    let ring_b = basis_ring(&catalog, &[4, 5, 6, 7, 8, 9])?;
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // Aromatic bonds are excluded from U, so both rings stay at -100094, the tie keeps ring A, and
    // B is the core. The result matches the all-single case.
    assert_eq!(
        core.core, ring_b,
        "naphthalene aromatic: U=0 for both rings, so the lower ID A is peeled"
    );
    assert_eq!(
        core.steps,
        vec![peel(ring_a, &[4, 5])?],
        "naphthalene aromatic: peeled ring A shares atoms 4 and 5 with B"
    );
    assert_eq!(
        core.construction_order(),
        vec![ring_b, ring_a],
        "naphthalene aromatic: the core is built first, then ring A"
    );
    Ok(())
}

#[test]
fn anthracene_middle_ring_is_peeled_second_after_a_rebuild() -> TestResult {
    let graph = anthracene_middle_first()?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let middle = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5])?;
    let first_end = basis_ring(&catalog, &[0, 1, 6, 7, 8, 9])?;
    let second_end = basis_ring(&catalog, &[3, 4, 10, 11, 12, 13])?;
    assert!(
        middle < first_end && first_end < second_end,
        "fixture: IDs must ascend, got {middle:?}, {first_end:?}, {second_end:?}"
    );
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // Step 1: the middle ring has S=2 (-100194) and separates the two ends, so it is skipped. The
    // ends tie at -100094 and the lower ID goes first. Step 2: the middle ring's row is rebuilt
    // from the remaining pool, so S=1 and its priority is -100094. It ties the other end and keeps
    // the lower ID. The second end is the core.
    assert_eq!(
        core.core, second_end,
        "anthracene: the second end must be the core"
    );
    assert_eq!(
        core.steps,
        vec![peel(first_end, &[0, 1])?, peel(middle, &[3, 4])?],
        "anthracene: the first end is peeled, then the middle ring (S rebuilt to 1)"
    );
    assert_eq!(
        core.construction_order(),
        vec![second_end, middle, first_end],
        "anthracene: construction is the core, then the middle ring, then the first end"
    );
    Ok(())
}

#[test]
fn phenanthrene_angular_middle_ring_is_never_peeled_first() -> TestResult {
    let graph = phenanthrene_middle_first()?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let middle = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5])?;
    let first_end = basis_ring(&catalog, &[1, 2, 6, 7, 8, 9])?;
    let second_end = basis_ring(&catalog, &[0, 5, 10, 11, 12, 13])?;
    assert!(
        middle < first_end && first_end < second_end,
        "fixture: IDs must ascend, got {middle:?}, {first_end:?}, {second_end:?}"
    );
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // The middle ring has S=2 (-100194), below either end at -100094, and it separates the ends, so
    // the first end is peeled first. The middle ring then has S=1 and ties the second end at
    // -100094. The tie keeps the middle ring, the lower ID, so the second end is the core.
    assert_eq!(
        core.core, second_end,
        "phenanthrene: the second end must be the core"
    );
    assert_eq!(
        core.steps,
        vec![peel(first_end, &[1, 2])?, peel(middle, &[0, 5])?],
        "phenanthrene: the middle ring is second, never first"
    );
    assert_eq!(
        core.construction_order(),
        vec![second_end, middle, first_end],
        "phenanthrene: construction is the core, then the middle ring, then the first end"
    );
    Ok(())
}

#[test]
fn pyrene_ties_follow_ring_ids_at_each_step() -> TestResult {
    let graph = pyrene_with(&[], "C")?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let ring_1 = basis_ring(&catalog, &[0, 1, 2, 12, 13, 14])?;
    let ring_2 = basis_ring(&catalog, &[2, 3, 4, 5, 14, 15])?;
    let ring_3 = basis_ring(&catalog, &[5, 6, 7, 8, 9, 15])?;
    let ring_4 = basis_ring(&catalog, &[9, 10, 11, 12, 14, 15])?;
    assert!(
        ring_1 < ring_2 && ring_2 < ring_3 && ring_3 < ring_4,
        "fixture: IDs must ascend 1, 2, 3, 4, got {ring_1:?}, {ring_2:?}, {ring_3:?}, {ring_4:?}"
    );
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // Every ring has N=6 and U=0, and no bond is in three rings, so R and D are empty and
    // priority = -99994 - 100S. Step 1: rings 1 and 3 have S=2 (-100194) and rings 2 and 4 have S=3
    // (-100294), so the tie of 1 and 3 keeps ring 1. Step 2: rings 2, 3 and 4 all have S=2, so the
    // tie keeps ring 2. Step 3: rings 3 and 4 share one bond, so S=1 for both (-100094), the tie
    // keeps ring 3, and ring 4 is the core. Shared atoms are counted against the rings left after
    // each removal: 2, 12, 14 for step 1; 5, 14, 15 for step 2; 9, 15 for step 3.
    assert_eq!(core.core, ring_4, "pyrene: ring 4 must be the core");
    assert_eq!(
        core.steps,
        vec![
            peel(ring_1, &[2, 12, 14])?,
            peel(ring_2, &[5, 14, 15])?,
            peel(ring_3, &[9, 15])?,
        ],
        "pyrene: each tie keeps the lower ring ID, and the shared atoms follow the rings left"
    );
    assert_eq!(
        core.construction_order(),
        vec![ring_4, ring_3, ring_2, ring_1],
        "pyrene: construction is the core, then the steps in reverse"
    );
    Ok(())
}

#[test]
fn fluorene_five_ring_is_a_separator_until_a_neighbour_is_peeled() -> TestResult {
    let graph = fluorene()?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let five = basis_ring(&catalog, &[0, 1, 2, 3, 4])?;
    let ring_a = basis_ring(&catalog, &[1, 2, 5, 6, 7, 8])?;
    let ring_b = basis_ring(&catalog, &[3, 4, 9, 10, 11, 12])?;
    assert!(
        ring_a < ring_b,
        "fixture: ring A must hold the lower ID, got {ring_a:?} and {ring_b:?}"
    );
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // Step 1: the five-ring separates the two six-rings, so it is skipped. The six-rings have S=1
    // (-100094) and the lower ID A goes first. Step 2: the five-ring has N=5 and S=1, so its
    // priority is 5 - 100 = -95, which beats B at -100094.
    assert_eq!(core.core, ring_b, "fluorene: ring B must be the core");
    assert_eq!(
        core.steps,
        vec![peel(ring_a, &[1, 2])?, peel(five, &[3, 4])?],
        "fluorene: the lower six-ring first, then the five-ring, which has priority -95"
    );
    assert_eq!(
        core.construction_order(),
        vec![ring_b, five, ring_a],
        "fluorene: construction is the core, then the five-ring, then ring A"
    );
    Ok(())
}

#[test]
fn gonane_core_peels_the_five_ring_then_the_lower_id_ends() -> TestResult {
    let graph = gonane()?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let ring_a = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5])?;
    let ring_b = basis_ring(&catalog, &[4, 5, 6, 7, 8, 9])?;
    let ring_c = basis_ring(&catalog, &[6, 7, 10, 11, 12, 13])?;
    let ring_d = basis_ring(&catalog, &[10, 11, 14, 15, 16])?;
    assert!(
        ring_a < ring_b && ring_b < ring_c,
        "fixture: IDs must ascend A, B, C, got {ring_a:?}, {ring_b:?}, {ring_c:?}"
    );
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // Step 1: B and C are separators of the path A-B-C-D. Ring A has priority -100094, and the
    // five-ring D has N=5 and S=1, so its priority is -95, which wins. Step 2: B separates A from
    // C, and A and C tie at -100094, so the lower ID A goes first. Step 3: B and C share one bond,
    // so the tie keeps the lower ID B, and C is the core.
    assert_eq!(core.core, ring_c, "gonane: ring C must be the core");
    assert_eq!(
        core.steps,
        vec![
            peel(ring_d, &[10, 11])?,
            peel(ring_a, &[4, 5])?,
            peel(ring_b, &[6, 7])?,
        ],
        "gonane: the five-ring first, then the lower-ID end, then B"
    );
    assert_eq!(
        core.construction_order(),
        vec![ring_c, ring_b, ring_a, ring_d],
        "gonane: construction is the core first and the steps in reverse"
    );
    Ok(())
}

#[test]
fn indane_larger_priority_peels_the_five_ring() -> TestResult {
    let graph = indane()?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let six = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5])?;
    let five = basis_ring(&catalog, &[0, 1, 6, 7, 8])?;
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // The five-ring has priority 5 - 100 = -95 and the six-ring has -100094. The larger value wins,
    // so the five-ring is peeled and the six-ring is the core.
    assert_eq!(
        core.core, six,
        "indane: the six-ring must be the core, because the five-ring wins the larger priority"
    );
    assert_eq!(
        core.steps,
        vec![peel(five, &[0, 1])?],
        "indane: the five-ring is peeled and shares atoms 0 and 1"
    );
    assert_eq!(
        core.construction_order(),
        vec![six, five],
        "indane: construction is the six-ring, then the five-ring"
    );
    Ok(())
}

#[test]
fn azulene_seven_ring_beats_the_five_ring() -> TestResult {
    let graph = azulene()?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let seven = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5, 6])?;
    let five = basis_ring(&catalog, &[0, 1, 7, 8, 9])?;
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // The seven-ring has priority 7 - 100 = -93 and the five-ring has 5 - 100 = -95, so the larger
    // seven-ring is peeled and the five-ring is the core.
    assert_eq!(core.core, five, "azulene: the five-ring must be the core");
    assert_eq!(
        core.steps,
        vec![peel(seven, &[0, 1])?],
        "azulene: the seven-ring is peeled and shares atoms 0 and 1"
    );
    assert_eq!(
        core.construction_order(),
        vec![five, seven],
        "azulene: construction is the five-ring, then the seven-ring"
    );
    Ok(())
}

#[test]
fn coronene_central_ring_is_the_core_and_outer_rings_peel_in_cycle_order() -> TestResult {
    let graph = coronene()?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let centre = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5])?;
    let ring_0 = basis_ring(&catalog, &[0, 1, 6, 7, 12, 18])?;
    let ring_1 = basis_ring(&catalog, &[1, 2, 7, 8, 13, 19])?;
    let ring_2 = basis_ring(&catalog, &[2, 3, 8, 9, 14, 20])?;
    let ring_3 = basis_ring(&catalog, &[3, 4, 9, 10, 15, 21])?;
    let ring_4 = basis_ring(&catalog, &[4, 5, 10, 11, 16, 22])?;
    let ring_5 = basis_ring(&catalog, &[0, 5, 6, 11, 17, 23])?;
    assert!(
        centre < ring_0
            && ring_0 < ring_1
            && ring_1 < ring_2
            && ring_2 < ring_3
            && ring_3 < ring_4
            && ring_4 < ring_5,
        "fixture: the centre must have the lowest ID and the outer rings must ascend in cycle order"
    );
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // An outer ring has S=3 (-100294) at the start and the centre is at -201594, so the outer
    // rings lead. The lowest ID among the tied outer rings goes first. Each later step removes the
    // lowest-ID ring that has the fewest remaining neighbours, which walks the cycle from ring 0.
    // The centre has F=true, so its base is -199994, and it is the core in the last pair.
    assert_eq!(
        core.core, centre,
        "coronene: the central ring must be the core"
    );
    assert_eq!(
        core.steps,
        vec![
            peel(ring_0, &[0, 1, 6, 7])?,
            peel(ring_1, &[1, 2, 8])?,
            peel(ring_2, &[2, 3, 9])?,
            peel(ring_3, &[3, 4, 10])?,
            peel(ring_4, &[4, 5, 11])?,
            peel(ring_5, &[0, 5])?,
        ],
        "coronene: the six outer rings peel in cycle order from ring 0"
    );
    assert_eq!(
        core.construction_order(),
        vec![centre, ring_5, ring_4, ring_3, ring_2, ring_1, ring_0],
        "coronene: construction is the centre, then the outer rings in reverse"
    );
    Ok(())
}

#[test]
fn propellane_bridge_rings_are_peeled_by_the_r_wiring() -> TestResult {
    let graph = propellane()?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let ring_a = basis_ring(&catalog, &[0, 1, 2, 3])?;
    let ring_b = basis_ring(&catalog, &[0, 1, 4, 5])?;
    let ring_c = basis_ring(&catalog, &[0, 1, 6, 7, 8])?;
    assert!(
        ring_a < ring_b,
        "fixture: ring A must hold the lower ID, got {ring_a:?} and {ring_b:?}"
    );
    let core = regular_core(&sole_system(&plan)?.outcome)?;
    // The shared bond 0-1 is in three pairs, so every ring is prepared and R holds. Each four-ring
    // then has base 20 - 4 = 16, S=1 and O=4, so its priority is 16 - 500 = -484. The five-ring has
    // base 5, the same S and O, and priority 5 - 500 = -495. The four-rings win, so the five-ring
    // is the core. Without the R wiring the four-rings would drop below the five-ring.
    assert_eq!(
        core.core, ring_c,
        "propellane: the five-ring must be the core"
    );
    assert_eq!(
        core.steps,
        vec![peel(ring_a, &[0, 1])?, peel(ring_b, &[0, 1])?],
        "propellane: the lower four-ring first, then the other four-ring"
    );
    assert_eq!(
        core.construction_order(),
        vec![ring_c, ring_b, ring_a],
        "propellane: construction is the five-ring, then the four-rings in reverse"
    );
    Ok(())
}

#[test]
fn spiro_rings_form_two_systems_each_a_core_without_steps() -> TestResult {
    let graph = spiro_4_5()?;
    let (catalog, systems, plan) = plan_of(&graph)?;
    assert_eq!(
        plan.systems.len(),
        2,
        "spiro[4.5]decane: two rings that share one atom are two systems"
    );
    let five = basis_ring(&catalog, &[0, 1, 2, 3, 4])?;
    let six = basis_ring(&catalog, &[0, 5, 6, 7, 8, 9])?;
    for ring in [five, six] {
        let system = system_of(&systems, ring)?;
        assert_eq!(
            plan_for(&plan, system)?.outcome,
            PeelOutcome::RegularCore(RegularCore {
                core: ring,
                steps: Vec::new(),
            }),
            "spiro[4.5]decane: a single-ring system is its own core ({ring:?})"
        );
    }
    Ok(())
}

#[test]
fn systems_planned_after_the_first_touch_processed_atoms_first() -> TestResult {
    let graph = system_order()?;
    let (catalog, systems, plan) = plan_of(&graph)?;
    let three = basis_ring(&catalog, &[0, 1, 2])?;
    let four = basis_ring(&catalog, &[3, 4, 5, 6])?;
    let five = basis_ring(&catalog, &[0, 7, 8, 9, 10])?;
    let sys_three = system_of(&systems, three)?;
    let sys_four = system_of(&systems, four)?;
    let sys_five = system_of(&systems, five)?;
    assert!(
        sys_three < sys_four && sys_four < sys_five,
        "fixture: system IDs must ascend, got {sys_three:?}, {sys_four:?}, {sys_five:?}"
    );
    // Step 1 plans the lowest ID, the three-ring. The five-ring then touches atom 0, which the
    // three-ring's system holds, so it is planned before the untouched four-ring, although its
    // system ID is higher.
    let order: Vec<RingSystemId> = plan.systems.iter().map(|planned| planned.system).collect();
    assert_eq!(
        order,
        vec![sys_three, sys_five, sys_four],
        "systems touching processed atoms go first, then ascending system ID"
    );
    for (system, ring) in [(sys_three, three), (sys_five, five), (sys_four, four)] {
        assert_eq!(
            plan_for(&plan, system)?.outcome,
            PeelOutcome::RegularCore(RegularCore {
                core: ring,
                steps: Vec::new(),
            }),
            "system {} is a single ring and is its own core",
            system.index()
        );
    }
    Ok(())
}

#[test]
fn norbornane_and_adamantane_are_bridged() -> TestResult {
    for (label, graph) in [("norbornane", norbornane()?), ("adamantane", adamantane()?)] {
        let (_, _, plan) = plan_of(&graph)?;
        assert_eq!(
            sole_system(&plan)?.outcome,
            PeelOutcome::Bridged,
            "{label}: two rings of the system share more than one bond"
        );
    }
    Ok(())
}

#[test]
fn cyclooctyne_is_not_regular() -> TestResult {
    let graph = cyclooctyne()?;
    let (_, _, plan) = plan_of(&graph)?;
    assert_eq!(
        sole_system(&plan)?.outcome,
        PeelOutcome::NotRegular,
        "cyclooctyne: a ring atom ends the triple bond, so the system is not regular"
    );
    Ok(())
}

#[test]
fn trans_ring_double_bond_is_not_regular_and_cis_is_regular() -> TestResult {
    let trans = trans_cyclooctene(Relation::OppositeSides)?;
    let (_, _, trans_plan) = plan_of(&trans)?;
    assert_eq!(
        sole_system(&trans_plan)?.outcome,
        PeelOutcome::NotRegular,
        "trans-cyclooctene: the ring holds a trans double bond"
    );
    let cis = trans_cyclooctene(Relation::SameSide)?;
    let (catalog, _, cis_plan) = plan_of(&cis)?;
    let ring = basis_ring(&catalog, &[0, 1, 2, 3, 4, 5, 6, 7])?;
    assert_eq!(
        sole_system(&cis_plan)?.outcome,
        PeelOutcome::RegularCore(RegularCore {
            core: ring,
            steps: Vec::new(),
        }),
        "cis-cyclooctene: the same ring with a cis double bond is regular"
    );
    Ok(())
}

#[test]
fn twelve_ring_is_the_largest_regular_ring() -> TestResult {
    let graph = cyclo(12)?;
    let (catalog, _, plan) = plan_of(&graph)?;
    let ring = basis_ring(&catalog, &(0..12).collect::<Vec<usize>>())?;
    assert_eq!(
        sole_system(&plan)?.outcome,
        PeelOutcome::RegularCore(RegularCore {
            core: ring,
            steps: Vec::new(),
        }),
        "cyclododecane: 12 atoms is the MAX_RING_SIZE limit, so the ring stays regular"
    );
    Ok(())
}

#[test]
fn thirteen_and_fourteen_rings_are_large() -> TestResult {
    for size in [13, 14] {
        let (_, _, plan) = plan_of(&cyclo(size)?)?;
        assert_eq!(
            sole_system(&plan)?.outcome,
            PeelOutcome::LargeRing,
            "cyclo-{size}: more than twelve atoms is a large ring"
        );
    }
    Ok(())
}

#[test]
fn bicyclo_11_1_1_pentadecane_is_bridged_before_large_ring() -> TestResult {
    let graph = bicyclo_11_1_1_pentadecane()?;
    let (_, _, plan) = plan_of(&graph)?;
    assert_eq!(
        sole_system(&plan)?.outcome,
        PeelOutcome::Bridged,
        "bicyclo[11.1.1]pentadecane: the bridged refusal comes before the large-ring refusal"
    );
    Ok(())
}

#[test]
fn cyclotetradecyne_is_large_before_not_regular() -> TestResult {
    let graph = cyclotetradecyne()?;
    let (_, _, plan) = plan_of(&graph)?;
    assert_eq!(
        sole_system(&plan)?.outcome,
        PeelOutcome::LargeRing,
        "cyclotetradecyne: the large-ring refusal comes before the triple-bond refusal"
    );
    Ok(())
}

#[test]
fn bridged_systems_with_triple_bonds_stay_bridged() -> TestResult {
    for (label, graph) in [
        ("bicyclo[2.2.1]hept-2-yne", norbornyne()?),
        ("2-ethynylnorbornane", ethynylnorbornane()?),
    ] {
        let (_, _, plan) = plan_of(&graph)?;
        assert_eq!(
            sole_system(&plan)?.outcome,
            PeelOutcome::Bridged,
            "{label}: the bridged refusal comes before the triple-bond refusal"
        );
    }
    Ok(())
}

#[test]
fn phenalene_centre_is_marked_for_silicon_germanium_and_sodium() -> TestResult {
    for symbol in ["Si", "Ge", "Na"] {
        let graph = phenalene_with(symbol)?;
        let (_, _, plan) = plan_of(&graph)?;
        let expected = CentralReduction {
            centres: atom_ids(&[0])?,
            bonds: vec![bond_id(0)?, bond_id(1)?, bond_id(2)?],
            centres_adjacent: false,
        };
        assert_eq!(
            sole_system(&plan)?.central_reduction,
            expected,
            "phenalene with {symbol} at atom 0: the centre and its three spokes lie in Q"
        );
    }
    Ok(())
}

#[test]
fn phenalene_centre_is_not_marked_for_neon_or_carbon() -> TestResult {
    for symbol in ["Ne", "C"] {
        let graph = phenalene_with(symbol)?;
        let (_, _, plan) = plan_of(&graph)?;
        assert_eq!(
            sole_system(&plan)?.central_reduction,
            CentralReduction::default(),
            "phenalene with {symbol}: an element number of ten or less is not a candidate"
        );
    }
    Ok(())
}

#[test]
fn naphthalene_fusion_atom_outside_the_shared_set_is_not_marked() -> TestResult {
    let graph = naphthalene_with_silicon(&[4])?;
    let (_, _, plan) = plan_of(&graph)?;
    assert_eq!(
        sole_system(&plan)?.central_reduction,
        CentralReduction::default(),
        "naphthalene with silicon at atom 4: E(4) holds bonds outside Q, so no centre"
    );
    Ok(())
}

#[test]
fn spiro_silicon_is_not_marked_in_single_ring_systems() -> TestResult {
    let graph = silaspiro_4_5()?;
    let (_, _, plan) = plan_of(&graph)?;
    assert_eq!(plan.systems.len(), 2, "silaspiro[4.5]decane: two systems");
    for system in &plan.systems {
        assert_eq!(
            system.central_reduction,
            CentralReduction::default(),
            "silaspiro[4.5]decane: a single-ring system has an empty Q, so nothing is marked"
        );
    }
    Ok(())
}

#[test]
fn pyrene_interior_silicons_are_adjacent_centres() -> TestResult {
    let graph = pyrene_with(&[14, 15], "Si")?;
    let (_, _, plan) = plan_of(&graph)?;
    let mut bonds = vec![
        bond_between(&graph, 2, 14)?,
        bond_between(&graph, 12, 14)?,
        bond_between(&graph, 14, 15)?,
        bond_between(&graph, 5, 15)?,
        bond_between(&graph, 9, 15)?,
    ];
    bonds.sort();
    let expected = CentralReduction {
        centres: atom_ids(&[14, 15])?,
        bonds,
        centres_adjacent: true,
    };
    assert_eq!(
        sole_system(&plan)?.central_reduction,
        expected,
        "pyrene with silicon at atoms 14 and 15: two adjacent centres and their five bonds"
    );
    Ok(())
}

#[test]
fn repeated_plans_of_each_fixture_are_identical() -> TestResult {
    for (label, graph) in planning_fixtures()? {
        let (_, _, first) = plan_of(&graph)?;
        let (_, _, second) = plan_of(&graph)?;
        assert_eq!(
            first, second,
            "{label}: two plans of one graph must be identical"
        );
    }
    Ok(())
}
