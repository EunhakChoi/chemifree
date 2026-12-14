//! Shared-bond ring systems and spiro junctions of a ring catalog.
//!
//! Each case takes a public-chemistry fixture, builds its ring catalog and checks the systems,
//! junctions and regularity flags that `ring_systems` reports. The expected values follow from the
//! chemistry of each fixture.

use std::collections::BTreeSet;
use std::error::Error;

use chemifree_domain::document::{
    Atom, AtomId, AtomRef, Bond, BondId, BondOrder, BondRef, Command, Document, DocumentId,
    NewAtomPositions, Point,
};
use chemifree_domain::element::Element;
use chemifree_domain::graph::MoleculeGraph;
use chemifree_domain::layout::ring_catalog::{Profile, Ring, RingCatalog, RingId, ring_catalog};
use chemifree_domain::layout::ring_system::{RingSystems, SharedBondSystem, ring_systems};
use chemifree_domain::stereo::{
    BondConfiguration, DoubleBondState, Relation, Slot, SlotRef, StereoKey, StereoState,
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The two catalog positions of a pair of rings in one system, and the serials of the bonds that
/// the pair shares.
type SharingPair = (usize, usize, Vec<u32>);

/// One row of the system table: a fixture and its expected counts.
struct SystemCase {
    name: &'static str,
    graph: MoleculeGraph,
    /// The number of shared-bond systems.
    systems: usize,
    /// The serials of the atoms of each spiro junction, one list per junction in junction order.
    junction_atoms: &'static [&'static [u32]],
}

/// A flag that makes a shared-bond system irregular for a regular core.
#[derive(Clone, Copy, Debug)]
enum Irregularity {
    /// Some ring pair of the system shares more than one bond.
    MultiBond,
    /// A ring of the system holds an atom that ends a triple bond.
    TripleEnd,
}

impl Irregularity {
    fn holds(self, system: &SharedBondSystem) -> bool {
        match self {
            Self::MultiBond => system.multi_bond_overlap,
            Self::TripleEnd => system.triple_bond_endpoint,
        }
    }
}

/// The atom with 0-based fixture index `index`. Its serial is `index + 1`, so the first atom of a
/// fresh document is `a1`.
fn atom_id(index: usize) -> TestResult<AtomId> {
    let serial = u32::try_from(index + 1)?;
    let id = AtomId::from_serial(serial).ok_or("atom serials start at 1")?;
    Ok(id)
}

/// The bond with 0-based fixture index `index`. Its serial is `index + 1`.
fn bond_id(index: usize) -> TestResult<BondId> {
    let serial = u32::try_from(index + 1)?;
    let id = BondId::from_serial(serial).ok_or("bond serials start at 1")?;
    Ok(id)
}

/// A graph of `atom_count` carbons joined by `bonds`, each given by its 0-based ends and order.
/// Bond `k` has serial `k + 1`. The graph states no stereo, as `MoleculeGraph::from_parts` gives.
fn molecule(atom_count: usize, bonds: &[(usize, usize, BondOrder)]) -> TestResult<MoleculeGraph> {
    let mut atoms = Vec::with_capacity(atom_count);
    for index in 0..atom_count {
        atoms.push((atom_id(index)?, Atom::from(Element::CARBON)));
    }
    let mut records = Vec::with_capacity(bonds.len());
    for (index, (begin, end, order)) in bonds.iter().enumerate() {
        let bond = Bond::new(atom_id(*begin)?, atom_id(*end)?, order.clone());
        records.push((bond_id(index)?, bond));
    }
    Ok(MoleculeGraph::from_parts(atoms, records))
}

/// Single bonds between the given 0-based pairs, in order.
fn singles(pairs: &[(usize, usize)]) -> Vec<(usize, usize, BondOrder)> {
    pairs
        .iter()
        .map(|&(begin, end)| (begin, end, BondOrder::Single))
        .collect()
}

/// The bonds of a simple ring of `size` atoms: bond `k` joins atom `k` to atom `k + 1`, wrapping.
/// Bond 0 is a double bond when `first_double` is set, and the others are single.
fn ring_bonds(size: usize, first_double: bool) -> Vec<(usize, usize, BondOrder)> {
    (0..size)
        .map(|index| {
            let order = if index == 0 && first_double {
                BondOrder::Double
            } else {
                BondOrder::Single
            };
            (index, (index + 1) % size, order)
        })
        .collect()
}

/// A graph whose rings are the given cycles of 0-based atom indices. Each cycle contributes its
/// single bonds, and a bond that two cycles share is one bond. The atom count is the largest index
/// plus one.
fn cycles(rings: &[&[usize]]) -> TestResult<MoleculeGraph> {
    let mut edges = BTreeSet::new();
    let mut atom_count: usize = 0;
    for ring in rings {
        for (&first, &second) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            let (low, high) = (first.min(second), first.max(second));
            edges.insert((low, high));
            atom_count = atom_count.max(high + 1);
        }
    }
    let bonds: Vec<(usize, usize, BondOrder)> = edges
        .into_iter()
        .map(|(low, high)| (low, high, BondOrder::Single))
        .collect();
    molecule(atom_count, &bonds)
}

/// Naphthalene: two six-membered rings that share one bond.
fn naphthalene() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3, 4, 5], &[4, 5, 6, 7, 8, 9]])
}

/// Anthracene: three six-membered rings in a row, each sharing one bond with the next.
fn anthracene() -> TestResult<MoleculeGraph> {
    cycles(&[
        &[0, 1, 2, 3, 4, 5],
        &[2, 3, 6, 7, 8, 9],
        &[7, 8, 10, 11, 12, 13],
    ])
}

/// Pyrene: four six-membered rings on 16 atoms, of which five bonds are each shared by two rings.
fn pyrene() -> TestResult<MoleculeGraph> {
    cycles(&[
        &[0, 1, 2, 14, 12, 13],
        &[2, 3, 4, 5, 15, 14],
        &[5, 6, 7, 8, 9, 15],
        &[9, 10, 11, 12, 14, 15],
    ])
}

/// Spiro[4.5]decane: a five-membered and a six-membered ring that share atom a1 only.
fn spiro_4_5() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3, 4], &[0, 5, 6, 7, 8, 9]])
}

/// Spiro[4.4]nonane: two five-membered rings that share atom a1 only.
fn spiro_4_4() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3, 4], &[0, 5, 6, 7, 8]])
}

/// Spiro[2.2]pentane: two cyclopropanes that share atom a1 only.
fn spiro_2_2() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2], &[0, 3, 4]])
}

/// Bicyclopropyl: two cyclopropanes joined by the bridge bond from atom 0 to atom 3.
fn bicyclopropyl() -> TestResult<MoleculeGraph> {
    molecule(
        6,
        &singles(&[(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (0, 3)]),
    )
}

/// Benzene, cyclobutane and cyclopropane as three separate components.
fn three_components() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3, 4, 5], &[6, 7, 8, 9], &[10, 11, 12]])
}

/// Norbornane: two five-membered rings that share two bonds, both at the one-atom bridge 6.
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

/// Bicyclo[1.1.1]pentane: bridgeheads 0 and 2, joined through the one-atom bridges 1, 3 and 4.
fn bicyclo_1_1_1_pentane() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3], &[0, 1, 2, 4]])
}

/// Cubane: the six square faces of a cube on eight atoms.
fn cubane() -> TestResult<MoleculeGraph> {
    cycles(&[
        &[0, 1, 2, 3],
        &[4, 5, 6, 7],
        &[0, 1, 5, 4],
        &[1, 2, 6, 5],
        &[2, 3, 7, 6],
        &[0, 3, 7, 4],
    ])
}

/// Cyclooctane: one eight-membered ring of single bonds.
fn cyclooctane() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2, 3, 4, 5, 6, 7]])
}

/// Cyclooctyne: an eight-membered ring with one triple bond inside the ring.
fn cyclooctyne() -> TestResult<MoleculeGraph> {
    let mut bonds = vec![(0, 1, BondOrder::Triple)];
    bonds.extend(singles(&[
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 0),
    ]));
    molecule(8, &bonds)
}

/// Ethynylcyclohexane: a six-membered ring of single bonds, and a triple bond from ring atom 0 to
/// the exocyclic atom 6.
fn ethynylcyclohexane() -> TestResult<MoleculeGraph> {
    let mut bonds = singles(&[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0)]);
    bonds.push((0, 6, BondOrder::Triple));
    molecule(7, &bonds)
}

/// Three triangles (0, 1, 2), (0, 3, 4) and (0, 1, 3). The first and third share bond 0-1, the
/// second and third share bond 0-3, and the first and second touch only at atom 0.
fn touching_triangles() -> TestResult<MoleculeGraph> {
    cycles(&[&[0, 1, 2], &[0, 3, 4], &[0, 1, 3]])
}

/// Ten cyclopropanes in a chain. Each neighbouring pair shares one atom, the spiro atoms a3, a5 and
/// so on up to a19, so the chain has 21 atoms, 30 bonds and rank 10.
fn spiro_cyclopropane_chain() -> TestResult<MoleculeGraph> {
    let mut rings: Vec<Vec<usize>> = vec![vec![0, 1, 2]];
    for shared in 1..=9 {
        rings.push(vec![2 * shared, 2 * shared + 1, 2 * shared + 2]);
    }
    let slices: Vec<&[usize]> = rings.iter().map(Vec::as_slice).collect();
    cycles(&slices)
}

/// A document of `atom_count` carbons, each at its own place on a row, joined by `bonds` in the
/// order given. Bond `k` has serial `k + 1`, and the document states no stereo.
fn build_document(atom_count: usize, bonds: &[(usize, usize, BondOrder)]) -> TestResult<Document> {
    let id = DocumentId::parse("ring-systems").ok_or("the fixture id is canonical")?;
    let mut document = Document::new(id, "Ring systems")?;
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

/// The ring catalog of `graph` and the shared-bond systems of that catalog.
fn analyse(graph: &MoleculeGraph) -> TestResult<(RingCatalog, RingSystems)> {
    let catalog = ring_catalog(graph)?;
    let systems = ring_systems(graph, &catalog);
    Ok((catalog, systems))
}

/// The ring with catalog ID `id`.
fn ring_of(catalog: &RingCatalog, id: RingId) -> TestResult<&Ring> {
    let ring = catalog
        .ring(id)
        .ok_or("a ring ID must be a catalog position")?;
    Ok(ring)
}

/// The bond that joins the 0-based atoms `first` and `second`, in either direction.
fn bond_between(graph: &MoleculeGraph, first: usize, second: usize) -> TestResult<BondId> {
    let (a, b) = (atom_id(first)?, atom_id(second)?);
    let found = graph
        .bonds()
        .find(|(_, bond)| (bond.begin, bond.end) == (a, b) || (bond.begin, bond.end) == (b, a));
    let (id, _) = found.ok_or_else(|| format!("no bond joins atoms {first} and {second}"))?;
    Ok(id)
}

/// The serials of `atoms`, in their order.
fn serials(atoms: &[AtomId]) -> Vec<u32> {
    atoms.iter().map(|atom| atom.serial()).collect()
}

/// The serials of `bonds`, in their order.
fn bond_serials(bonds: &[BondId]) -> Vec<u32> {
    bonds.iter().map(|bond| bond.serial()).collect()
}

/// The catalog positions of `ids`, in their order.
fn ring_indices(ids: &[RingId]) -> Vec<usize> {
    ids.iter().map(|id| id.index()).collect()
}

/// The pairs of `rings` that share a bond, found by comparing their bond lists directly. Each pair
/// gives its catalog positions and the serials of the shared bonds, in catalog order.
fn sharing_pair_oracle(catalog: &RingCatalog, rings: &[RingId]) -> TestResult<Vec<SharingPair>> {
    let mut pairs = Vec::new();
    for (position, &first) in rings.iter().enumerate() {
        for &second in rings.iter().skip(position + 1) {
            let left = ring_of(catalog, first)?;
            let right = ring_of(catalog, second)?;
            let shared: Vec<u32> = left
                .bonds
                .iter()
                .filter(|bond| right.bonds.contains(*bond))
                .map(|bond| bond.serial())
                .collect();
            if !shared.is_empty() {
                pairs.push((first.index(), second.index(), shared));
            }
        }
    }
    Ok(pairs)
}

#[test]
fn systems_and_junctions_match_each_fixture() -> TestResult {
    let cases = [
        SystemCase {
            name: "naphthalene",
            graph: naphthalene()?,
            systems: 1,
            junction_atoms: &[],
        },
        SystemCase {
            name: "anthracene",
            graph: anthracene()?,
            systems: 1,
            junction_atoms: &[],
        },
        SystemCase {
            name: "pyrene",
            graph: pyrene()?,
            systems: 1,
            junction_atoms: &[],
        },
        SystemCase {
            name: "spiro[4.5]decane",
            graph: spiro_4_5()?,
            systems: 2,
            junction_atoms: &[&[1]],
        },
        SystemCase {
            name: "spiro[4.4]nonane",
            graph: spiro_4_4()?,
            systems: 2,
            junction_atoms: &[&[1]],
        },
        SystemCase {
            name: "spiro[2.2]pentane",
            graph: spiro_2_2()?,
            systems: 2,
            junction_atoms: &[&[1]],
        },
        SystemCase {
            name: "bicyclopropyl",
            graph: bicyclopropyl()?,
            systems: 2,
            junction_atoms: &[],
        },
        SystemCase {
            name: "benzene, cyclobutane and cyclopropane",
            graph: three_components()?,
            systems: 3,
            junction_atoms: &[],
        },
    ];
    for case in cases {
        let name = case.name;
        let (catalog, found) = analyse(&case.graph)?;
        assert_eq!(
            ring_systems(&case.graph, &catalog),
            found,
            "{name}: a repeated call must give the same systems and junctions"
        );
        assert_eq!(found.systems.len(), case.systems, "{name}: system count");
        for (position, system) in found.systems.iter().enumerate() {
            assert_eq!(
                system.id.index(),
                position,
                "{name}: systems are numbered from 0 in order"
            );
        }
        let junctions: Vec<Vec<u32>> = found
            .junctions
            .iter()
            .map(|junction| serials(&junction.atoms))
            .collect();
        let expected: Vec<Vec<u32>> = case
            .junction_atoms
            .iter()
            .map(|atoms| atoms.to_vec())
            .collect();
        assert_eq!(
            junctions, expected,
            "{name}: junction atoms, one list per junction in order"
        );
    }
    Ok(())
}

#[test]
fn spiro_junction_names_its_rings_and_systems() -> TestResult {
    let (catalog, found) = analyse(&spiro_4_5()?)?;
    let [junction] = found.junctions.as_slice() else {
        return Err(format!("expected one junction, found {}", found.junctions.len()).into());
    };
    assert_eq!(
        (junction.rings.0.index(), junction.rings.1.index()),
        (0, 1),
        "the five-membered ring is catalog ring 0 and the six-membered ring is catalog ring 1"
    );
    let sizes = (
        ring_of(&catalog, junction.rings.0)?.atoms.len(),
        ring_of(&catalog, junction.rings.1)?.atoms.len(),
    );
    assert_eq!(
        sizes,
        (5, 6),
        "the junction joins a five-membered ring and a six-membered ring"
    );
    assert_eq!(
        (junction.systems.0.index(), junction.systems.1.index()),
        (0, 1),
        "each ring of the junction is in its own system"
    );
    assert_eq!(
        serials(&junction.atoms),
        [1],
        "the only shared atom is the spiro atom a1"
    );
    let [first, second] = found.systems.as_slice() else {
        return Err(format!("expected two systems, found {}", found.systems.len()).into());
    };
    assert_eq!(
        ring_indices(&first.rings),
        [0],
        "system 0 holds catalog ring 0"
    );
    assert_eq!(
        ring_indices(&second.rings),
        [1],
        "system 1 holds catalog ring 1"
    );
    Ok(())
}

#[test]
fn touching_rings_inside_one_system_are_not_junctions() -> TestResult {
    let (_, found) = analyse(&touching_triangles()?)?;
    let [system] = found.systems.as_slice() else {
        return Err(format!("expected one system, found {}", found.systems.len()).into());
    };
    assert_eq!(system.rings.len(), 3, "the three triangles form one system");
    assert_eq!(
        system.overlaps.len(),
        2,
        "two pairs share a bond; the pair that touches only at atom 0 is not an overlap"
    );
    assert!(
        found.junctions.is_empty(),
        "rings of one system that touch at an atom are not junctions, found {}",
        found.junctions.len()
    );
    Ok(())
}

#[test]
fn regular_compatibility_follows_the_system_flags() -> TestResult {
    let cases = [
        ("naphthalene", naphthalene()?, None),
        ("anthracene", anthracene()?, None),
        ("pyrene", pyrene()?, None),
        ("cubane", cubane()?, None),
        ("spiro[4.5]decane", spiro_4_5()?, None),
        ("cyclooctane", cyclooctane()?, None),
        ("norbornane", norbornane()?, Some(Irregularity::MultiBond)),
        ("adamantane", adamantane()?, Some(Irregularity::MultiBond)),
        (
            "bicyclo[1.1.1]pentane",
            bicyclo_1_1_1_pentane()?,
            Some(Irregularity::MultiBond),
        ),
        ("cyclooctyne", cyclooctyne()?, Some(Irregularity::TripleEnd)),
        (
            "ethynylcyclohexane",
            ethynylcyclohexane()?,
            Some(Irregularity::TripleEnd),
        ),
    ];
    for (name, graph, irregularity) in cases {
        let (_, found) = analyse(&graph)?;
        match irregularity {
            None => {
                for system in &found.systems {
                    assert!(
                        system.is_regular_compatible(),
                        "{name}: system {} must be regular-compatible, found {system:?}",
                        system.id.index()
                    );
                }
            }
            Some(kind) => {
                let flagged: Vec<&SharedBondSystem> = found
                    .systems
                    .iter()
                    .filter(|system| kind.holds(system))
                    .collect();
                assert!(!flagged.is_empty(), "{name}: a system must show {kind:?}");
                for system in flagged {
                    assert!(
                        !system.is_regular_compatible(),
                        "{name}: a system that shows {kind:?} must not be regular-compatible"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn overlaps_pair_rings_by_their_shared_bonds() -> TestResult {
    let cases = [("anthracene", anthracene()?, 2), ("pyrene", pyrene()?, 5)];
    for (name, graph, sharing) in cases {
        let (catalog, found) = analyse(&graph)?;
        let [system] = found.systems.as_slice() else {
            return Err(
                format!("{name}: expected one system, found {}", found.systems.len()).into(),
            );
        };
        let initial = catalog.profile(Profile::Initial);
        assert_eq!(
            ring_indices(&system.rings),
            ring_indices(&initial),
            "{name}: the system lists the initial catalog rings in ascending order"
        );
        let expected = sharing_pair_oracle(&catalog, &system.rings)?;
        assert_eq!(
            expected.len(),
            sharing,
            "{name}: the number of ring pairs that share a bond"
        );
        let reported: Vec<SharingPair> = system
            .overlaps
            .iter()
            .map(|overlap| {
                (
                    overlap.rings.0.index(),
                    overlap.rings.1.index(),
                    bond_serials(&overlap.bonds),
                )
            })
            .collect();
        assert_eq!(
            reported, expected,
            "{name}: each overlap lists the bonds that its two rings share"
        );
        assert!(
            system
                .overlaps
                .iter()
                .all(|overlap| overlap.bonds.len() == 1),
            "{name}: each fused pair shares exactly one bond"
        );
    }
    Ok(())
}

#[test]
fn ten_spiro_cyclopropanes_give_nine_one_atom_junctions() -> TestResult {
    let (_, found) = analyse(&spiro_cyclopropane_chain()?)?;
    assert_eq!(
        found.systems.len(),
        10,
        "no two cyclopropanes share a bond, so each is its own system"
    );
    assert_eq!(
        found.junctions.len(),
        9,
        "each neighbouring pair of cyclopropanes shares one atom"
    );
    let mut shared: Vec<u32> = Vec::new();
    for junction in &found.junctions {
        assert_eq!(
            junction.atoms.len(),
            1,
            "a junction of this chain shares exactly one atom"
        );
        shared.extend(serials(&junction.atoms));
    }
    shared.sort_unstable();
    let expected: Vec<u32> = (1..=9).map(|step: u32| 2 * step + 1).collect();
    assert_eq!(shared, expected, "the shared atoms are a3, a5, ..., a19");
    let pairs: Vec<(usize, usize)> = found
        .junctions
        .iter()
        .map(|junction| (junction.rings.0.index(), junction.rings.1.index()))
        .collect();
    assert!(
        pairs
            .windows(2)
            .all(|pair| matches!(pair, [first, second] if first < second)),
        "junctions ascend by their basis-ring pair, found {pairs:?}"
    );
    Ok(())
}

#[test]
fn bridge_bond_is_in_no_system_ring() -> TestResult {
    let graph = bicyclopropyl()?;
    let bridge = bond_between(&graph, 0, 3)?;
    let (catalog, found) = analyse(&graph)?;
    assert_eq!(
        found.systems.len(),
        2,
        "two cyclopropanes joined by a bridge bond are two systems"
    );
    assert!(
        found.junctions.is_empty(),
        "the two cyclopropanes share no atom"
    );
    for system in &found.systems {
        assert_eq!(
            system.rings.len(),
            1,
            "system {} holds one cyclopropane",
            system.id.index()
        );
        for &ring_id in &system.rings {
            let ring = ring_of(&catalog, ring_id)?;
            assert!(
                !ring.bonds.contains(&bridge),
                "system {} must not hold the bridge bond {bridge}",
                system.id.index()
            );
        }
    }
    Ok(())
}

#[test]
fn disconnected_components_are_separate_systems() -> TestResult {
    let (catalog, found) = analyse(&three_components()?)?;
    let mut sizes = Vec::new();
    for system in &found.systems {
        let [ring_id] = system.rings.as_slice() else {
            return Err(format!("system {} must hold one ring", system.id.index()).into());
        };
        sizes.push(ring_of(&catalog, *ring_id)?.atoms.len());
    }
    sizes.sort_unstable();
    assert_eq!(
        sizes,
        [3, 4, 6],
        "each component is one system holding its one ring"
    );
    assert!(
        found.junctions.is_empty(),
        "separate components share no atom, found {} junctions",
        found.junctions.len()
    );
    Ok(())
}

#[test]
fn ring_relative_trans_double_bond_follows_the_stored_relation() -> TestResult {
    let cases = [
        (Some(Relation::OppositeSides), true),
        (Some(Relation::SameSide), false),
        (None, false),
    ];
    for (relation, trans) in cases {
        // Cyclooctene a1..a8 with the double bond a1=a2. Its ring neighbours are a8 at a1 and a3 at
        // a2, which sit on opposite sides for a trans ring bond.
        let mut document = build_document(8, &ring_bonds(8, true))?;
        if let Some(relation) = relation {
            set_relative(&mut document, 0, 7, 2, relation)?;
        }
        let graph = MoleculeGraph::from_document(&document);
        let (_, found) = analyse(&graph)?;
        let [system] = found.systems.as_slice() else {
            return Err(format!("expected one system, found {}", found.systems.len()).into());
        };
        assert_eq!(
            system.trans_double_bond, trans,
            "a stored relation of {relation:?} must give trans_double_bond {trans}"
        );
    }
    Ok(())
}

#[test]
fn stored_reference_outside_the_ring_is_flipped() -> TestResult {
    // Atom a1 is a methyl on a2 of the eight-membered ring a2..a9, and the double bond is a2=a3.
    let bonds = [
        (0, 1, BondOrder::Single),
        (1, 2, BondOrder::Double),
        (2, 3, BondOrder::Single),
        (3, 4, BondOrder::Single),
        (4, 5, BondOrder::Single),
        (5, 6, BondOrder::Single),
        (6, 7, BondOrder::Single),
        (7, 8, BondOrder::Single),
        (8, 1, BondOrder::Single),
    ];
    let mut document = build_document(9, &bonds)?;
    // Naming a9 at a2 and a4 at a3 on opposite sides is stored from the lowest neighbour of a2,
    // which is a1, so the relation is flipped to SameSide.
    set_relative(&mut document, 1, 8, 3, Relation::OppositeSides)?;
    let graph = MoleculeGraph::from_document(&document);
    let stored = graph.stereo().get(StereoKey::DoubleBond(bond_id(1)?));
    let canonical = StereoState::DoubleBond(DoubleBondState::Relative {
        begin_ref: Slot::Atom(atom_id(0)?),
        end_ref: Slot::Atom(atom_id(3)?),
        relation: Relation::SameSide,
    });
    assert_eq!(
        stored,
        Some(&canonical),
        "the stored begin must be the lowest neighbour a1 with relation SameSide"
    );
    let (_, found) = analyse(&graph)?;
    let [system] = found.systems.as_slice() else {
        return Err(format!("expected one system, found {}", found.systems.len()).into());
    };
    assert!(
        system.trans_double_bond,
        "a9 and a4 lie on opposite sides of a2=a3 in the ring, so the double bond is trans"
    );
    Ok(())
}

#[test]
fn mismatched_graph_and_catalog_do_not_panic() -> TestResult {
    let (catalog, _) = analyse(&naphthalene()?)?;
    let benzene = molecule(6, &ring_bonds(6, false))?;
    let systems = ring_systems(&benzene, &catalog);
    assert_eq!(
        systems.systems.len(),
        1,
        "the systems come from the catalog, whatever the graph holds"
    );
    let [system] = systems.systems.as_slice() else {
        return Err("expected one system".into());
    };
    assert_eq!(
        system.rings.len(),
        2,
        "the system keeps both naphthalene rings"
    );
    Ok(())
}
