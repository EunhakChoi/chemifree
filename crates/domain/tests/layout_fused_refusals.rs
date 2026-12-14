//! The fused ring layout of P43 S3 through the public API: the refusals of ring systems that are
//! not laid out, the placement of a cage that the ring analysis calls regular, the order in which
//! the checks report, the spiro and central-reduction boundaries, and the questions that placement
//! asks its interrupt. Every molecule is numbered from atom 1, and the bonds are listed zero-based.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::ops::RangeInclusive;

use chemifree_domain::budget::{Interrupt, Interrupted};
use chemifree_domain::document::{
    Atom, AtomId, AtomRef, BondOrder, Command, Document, DocumentId, NewAtomPositions, Point,
};
use chemifree_domain::element::Element;
use chemifree_domain::layout::{self, LayoutError, Preparation, Scope};
use chemifree_domain::scene::Selection;

/// A test returns this, so that a setup failure is reported with its error and `?` can be used.
type TestResult = Result<(), Box<dyn Error>>;

/// The bond length of a new document, in pt. A placed fused system draws every bond at this length.
const BOND_LENGTH_PT: f64 = 30.0;

/// The tolerance, in pt, of a placed bond length against [`BOND_LENGTH_PT`].
const BOND_TOLERANCE_PT: f64 = 1e-9;

/// The atom with the given serial. A document numbers its atoms from 1.
fn atom(serial: u32) -> Result<AtomId, Box<dyn Error>> {
    AtomId::from_serial(serial).ok_or_else(|| format!("serial {serial} is not an atom id").into())
}

/// The atoms with the serials in `serials`, ascending.
fn serial_atoms(serials: RangeInclusive<u32>) -> Result<Vec<AtomId>, Box<dyn Error>> {
    serials.map(atom).collect()
}

/// A new, empty document.
fn new_document() -> Result<Document, Box<dyn Error>> {
    let id = DocumentId::parse("fused-refusals").ok_or("the document id is not valid")?;
    Ok(Document::new(id, "Fused refusals")?)
}

/// Prepares the atoms in `selected` of the first instance of `document` as one selection.
fn prepare_selection(
    document: &Document,
    selected: &[AtomId],
    scope: Scope,
) -> Result<Preparation, LayoutError> {
    let selection = Selection {
        atoms: selected.iter().copied().collect(),
        ..Selection::default()
    };
    layout::prepare(document, document.first_instance(), &selection, scope)
}

/// The place of atom `index`, counted from zero, on a row 40 pt from the previous place. The places
/// only need to exist: the refusals and the placements under test follow from the graph.
fn row_point(index: usize) -> Result<Point, Box<dyn Error>> {
    Ok(Point::new(40.0 * f64::from(u32::try_from(index)?), 0.0)?)
}

/// A bond between two zero-based atom indices, of the given order.
#[derive(Clone, Debug)]
struct Edge {
    begin: usize,
    end: usize,
    order: BondOrder,
}

/// Single bonds for each pair in `pairs`.
fn singles(pairs: &[(usize, usize)]) -> Vec<Edge> {
    pairs
        .iter()
        .map(|&(begin, end)| Edge {
            begin,
            end,
            order: BondOrder::Single,
        })
        .collect()
}

/// Makes the bond between zero-based atoms `begin` and `end` a triple bond.
fn set_triple(edges: &mut [Edge], begin: usize, end: usize) -> Result<(), Box<dyn Error>> {
    let edge = edges
        .iter_mut()
        .find(|edge| {
            (edge.begin, edge.end) == (begin, end) || (edge.begin, edge.end) == (end, begin)
        })
        .ok_or_else(|| format!("no bond joins {begin} and {end}"))?;
    edge.order = BondOrder::Triple;
    Ok(())
}

/// A molecule of atoms `elements`, numbered from atom 1 on a row and joined by `edges`.
fn molecule(elements: &[Element], edges: &[Edge]) -> Result<Document, Box<dyn Error>> {
    let mut commands: Vec<Command> = Vec::with_capacity(elements.len() + edges.len());
    for (index, &element) in elements.iter().enumerate() {
        commands.push(Command::AddAtom {
            atom: Atom::from(element),
            positions: NewAtomPositions::Single(row_point(index)?),
            bond_to: None,
        });
    }
    for edge in edges {
        commands.push(Command::AddBond {
            begin: AtomRef::Created(edge.begin),
            end: AtomRef::Created(edge.end),
            order: edge.order.clone(),
        });
    }
    let mut document = new_document()?;
    document.apply(&commands)?;
    Ok(document)
}

/// `count` carbons.
fn carbons(count: usize) -> Vec<Element> {
    vec![Element::CARBON; count]
}

/// The pairs that close a cycle through `members` in order: each member is joined to the next, and
/// the last to the first.
fn cycle(members: &[usize]) -> Vec<(usize, usize)> {
    members
        .iter()
        .zip(members.iter().cycle().skip(1))
        .map(|(&from, &to)| (from, to))
        .collect()
}

/// The pairs of a ring of `count` atoms, numbered from zero.
fn ring_pairs(count: usize) -> Vec<(usize, usize)> {
    let members: Vec<usize> = (0..count).collect();
    cycle(&members)
}

/// A single ring of `count` carbons on atoms 1 to `count`.
fn ring(count: usize) -> Result<Document, Box<dyn Error>> {
    molecule(&carbons(count), &singles(&ring_pairs(count)))
}

/// The pairs of a hexagon on zero-based atoms 0 to 5 and a ring of `second` atoms that shares its
/// bond 0-1. The second ring runs 0, 6, 7 and so on, and back to 1, so the two rings hold
/// `second + 4` atoms together.
fn hexagon_fused_to(second: usize) -> Vec<(usize, usize)> {
    let mut pairs = ring_pairs(6);
    let mut members = vec![0];
    members.extend(6..6 + second - 2);
    members.push(1);
    // The closing pair 1-0 of the second ring is the shared bond, which is listed already.
    pairs.extend(cycle(&members).into_iter().filter(|&pair| pair != (1, 0)));
    pairs
}

/// Norbornane (bicyclo[2.2.1]heptane) on atoms 1 to 7, where atom 7 bridges atoms 1 and 4.
fn norbornane() -> Result<Document, Box<dyn Error>> {
    let pairs = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 0),
        (0, 6),
        (6, 3),
    ];
    molecule(&carbons(7), &singles(&pairs))
}

/// Adamantane on atoms 1 to 10. Atoms 2, 4, 6 and 8 are its bridgeheads, and six CH2 bridges (atoms
/// 1, 3, 5, 7, 9 and 10) join them in pairs.
fn adamantane() -> Result<Document, Box<dyn Error>> {
    let pairs = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 0),
        (5, 6),
        (6, 7),
        (7, 8),
        (7, 9),
        (8, 1),
        (9, 3),
    ];
    molecule(&carbons(10), &singles(&pairs))
}

/// Benzocyclooctyne on atoms 1 to 12: a hexagon on atoms 1 to 6 and an octagon that shares its bond
/// 1-2 with it. The octagon's bond between atoms 9 and 10 is a triple bond.
fn benzocyclooctyne() -> Result<Document, Box<dyn Error>> {
    let mut pairs = ring_pairs(6);
    // The octagon [0, 6, 7, 8, 9, 10, 11, 1] shares the bond 0-1, so its closing pair 1-0 is not
    // listed again.
    pairs.extend(
        cycle(&[0, 6, 7, 8, 9, 10, 11, 1])
            .into_iter()
            .filter(|&pair| pair != (1, 0)),
    );
    let mut edges = singles(&pairs);
    set_triple(&mut edges, 8, 9)?;
    molecule(&carbons(12), &edges)
}

/// The pairs of naphthalene on atoms 1 to 10: the rings 1-2-3-4-5-6 and 5-7-8-9-10-6 share the bond
/// 5-6, in one-based numbering.
fn naphthalene_pairs() -> Vec<(usize, usize)> {
    vec![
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
    ]
}

/// Naphthalene on atoms 1 to 10.
fn naphthalene() -> Result<Document, Box<dyn Error>> {
    molecule(&carbons(10), &singles(&naphthalene_pairs()))
}

/// Naphthalene with a triple bond from atom 1 to the exocyclic carbon 11. Atom 1 is a system atom
/// that ends the triple bond.
fn naphthalene_with_triple_from_atom_1() -> Result<Document, Box<dyn Error>> {
    let mut edges = singles(&naphthalene_pairs());
    edges.push(Edge {
        begin: 0,
        end: 10,
        order: BondOrder::Triple,
    });
    molecule(&carbons(11), &edges)
}

/// Naphthalene with an ethynyl on atom 1: a single bond from atom 1 to atom 11 and a triple bond
/// from atom 11 to atom 12. No atom of the naphthalene ends the triple bond.
fn naphthalene_with_ethynyl() -> Result<Document, Box<dyn Error>> {
    let mut edges = singles(&naphthalene_pairs());
    edges.push(Edge {
        begin: 0,
        end: 10,
        order: BondOrder::Single,
    });
    edges.push(Edge {
        begin: 10,
        end: 11,
        order: BondOrder::Triple,
    });
    molecule(&carbons(12), &edges)
}

/// Cubane on atoms 1 to 8: the squares 1-2-3-4 and 5-6-7-8, joined by the bonds 1-5, 2-6, 3-7 and
/// 4-8.
fn cubane() -> Result<Document, Box<dyn Error>> {
    let mut pairs = cycle(&[0, 1, 2, 3]);
    pairs.extend(cycle(&[4, 5, 6, 7]));
    pairs.extend([(0, 4), (1, 5), (2, 6), (3, 7)]);
    molecule(&carbons(8), &singles(&pairs))
}

/// [1.1.1]propellane on atoms 1 to 5. Atoms 1 and 2 are the bridgeheads and atoms 3, 4 and 5 are
/// one-atom bridges, so three triangles share the bond 1-2.
fn propellane() -> Result<Document, Box<dyn Error>> {
    let pairs = [(0, 1), (0, 2), (2, 1), (0, 3), (3, 1), (0, 4), (4, 1)];
    molecule(&carbons(5), &singles(&pairs))
}

/// Cyclooctyne on atoms 1 to 8: one eight-membered ring with a triple bond between atoms 1 and 2.
fn cyclooctyne() -> Result<Document, Box<dyn Error>> {
    let mut edges = singles(&ring_pairs(8));
    set_triple(&mut edges, 0, 1)?;
    molecule(&carbons(8), &edges)
}

/// Bicyclo[11.1.1]pentadecane on atoms 1 to 15: bridgeheads 1 and 13, an 11-atom bridge 2 to 12,
/// and one-atom bridges 14 and 15. Its 14-membered ring and its 4-membered ring share two bonds.
fn bicyclo_11_1_1_pentadecane() -> Result<Document, Box<dyn Error>> {
    let members: Vec<usize> = (0..=13).collect();
    let mut pairs = cycle(&members);
    pairs.extend([(12, 14), (14, 0)]);
    molecule(&carbons(15), &singles(&pairs))
}

/// Naphthalene with a cyclopentane on atom 1, which is not a fusion atom, so the two rings share
/// atom 1 only.
fn naphthalene_with_spiro_cyclopentane() -> Result<Document, Box<dyn Error>> {
    let mut pairs = naphthalene_pairs();
    pairs.extend(cycle(&[0, 10, 11, 12, 13]));
    molecule(&carbons(14), &singles(&pairs))
}

/// Spiro[4.5]decane: a hexagon on atoms 1 to 6 and a cyclopentane on atoms 1 and 7 to 10, which
/// share atom 1.
fn spiro_decane() -> Result<Document, Box<dyn Error>> {
    let mut pairs = ring_pairs(6);
    pairs.extend(cycle(&[0, 6, 7, 8, 9]));
    molecule(&carbons(10), &singles(&pairs))
}

/// Phenalene on atoms 1 to 13: a perimeter of atoms 1 to 12 and a centre, atom 13, bonded to atoms
/// 1, 5 and 9. Each pair of its three six-membered rings shares one bond through the centre. The
/// centre is `centre`, and every other atom is carbon.
fn phenalene(centre: Element) -> Result<Document, Box<dyn Error>> {
    let mut pairs = ring_pairs(12);
    pairs.extend([(12, 0), (12, 4), (12, 8)]);
    let mut elements = carbons(12);
    elements.push(centre);
    molecule(&elements, &singles(&pairs))
}

/// An interrupt that counts the questions asked of it. It answers `TimeLimit` to the question
/// numbered `stop_at`, counted from 1, and never stops when it has no such question.
struct Probe {
    asked: Cell<usize>,
    stop_at: Option<usize>,
}

impl Probe {
    /// A probe that counts every question and never stops.
    fn counting() -> Self {
        Self {
            asked: Cell::new(0),
            stop_at: None,
        }
    }

    /// A probe that stops at question `question`.
    fn stopping_at(question: usize) -> Self {
        Self {
            asked: Cell::new(0),
            stop_at: Some(question),
        }
    }
}

impl Interrupt for Probe {
    fn check(&self) -> Result<(), Interrupted> {
        let asked = self.asked.get() + 1;
        self.asked.set(asked);
        if self.stop_at == Some(asked) {
            Err(Interrupted::TimeLimit)
        } else {
            Ok(())
        }
    }
}

/// The distance in pt between two points.
fn distance(first: Point, second: Point) -> f64 {
    (first.x() - second.x()).hypot(first.y() - second.y())
}

#[test]
fn a_bridged_system_is_refused_as_fused_ring_and_the_message_names_bridged_rings() -> TestResult {
    let cases: [(&str, Document, u32); 2] = [
        ("norbornane", norbornane()?, 7),
        ("adamantane", adamantane()?, 10),
    ];
    for (name, document, count) in cases {
        let selected = serial_atoms(1..=count)?;
        let Some(error) = prepare_selection(&document, &selected, Scope::Selection).err() else {
            return Err(format!("{name}: a bridged system must be refused").into());
        };
        assert_eq!(
            error,
            LayoutError::FusedRingInLayoutSet { atoms: selected },
            "{name}: every atom of the system is listed",
        );
        assert!(
            error.to_string().contains("bridged"),
            "{name}: the message must name bridged rings, got {error}",
        );
    }
    Ok(())
}

#[test]
fn a_multi_ring_system_that_ends_a_triple_bond_is_ring_core_not_regular_at_prepare() -> TestResult {
    let cases: [(&str, Document, u32); 2] = [
        (
            "benzocyclooctyne: the octagon's bond between atoms 9 and 10 is triple",
            benzocyclooctyne()?,
            12,
        ),
        (
            "naphthalene: atom 1 ends a triple bond to atom 11",
            naphthalene_with_triple_from_atom_1()?,
            10,
        ),
    ];
    for (name, document, count) in cases {
        let selected = serial_atoms(1..=count)?;
        assert_eq!(
            prepare_selection(&document, &selected, Scope::Selection).err(),
            Some(LayoutError::RingCoreNotRegular { atoms: selected }),
            "{name}",
        );
    }
    Ok(())
}

#[test]
fn a_triple_bond_that_ends_no_system_atom_leaves_the_system_regular_at_prepare() -> TestResult {
    // REA refuses a ring that holds an atom of the prepared triple-bond-endpoint atom set. The
    // ethynyl's triple bond ends at atoms 11 and 12, which are not in the naphthalene, so the
    // naphthalene is regular and is prepared with atoms 11 and 12 fixed.
    let document = naphthalene_with_ethynyl()?;
    let selected = serial_atoms(1..=10)?;
    let prepared = prepare_selection(&document, &selected, Scope::Selection)?;
    assert_eq!(
        prepared.layout_atoms,
        selected.iter().copied().collect::<BTreeSet<AtomId>>(),
    );
    assert_eq!(prepared.fixed_atom_count, 2, "atoms 11 and 12 stay fixed");
    Ok(())
}

/// Asserts that the cage `document` of `count` atoms is prepared, and that its placement refuses
/// the polygons that do not close with `RingCoreNotRegular` over all its atoms.
fn refused_at_placement(name: &str, document: &Document, count: u32) -> TestResult {
    let selected = serial_atoms(1..=count)?;
    let prepared = prepare_selection(document, &selected, Scope::Selection)
        .map_err(|error| format!("{name}: prepare must accept the cage, got {error}"))?;
    assert_eq!(
        layout::place(&prepared),
        Err(LayoutError::RingCoreNotRegular { atoms: selected }),
        "{name}: placement must refuse polygons that do not close",
    );
    Ok(())
}

#[test]
fn cubane_is_refused_at_placement_by_the_geometry_check() -> TestResult {
    refused_at_placement("cubane", &cubane()?, 8)
}

#[test]
fn propellane_is_refused_at_placement_by_the_geometry_check() -> TestResult {
    refused_at_placement("[1.1.1]propellane", &propellane()?, 5)
}

#[test]
fn a_single_ring_with_a_triple_bond_is_never_not_regular_and_is_placed_as_one_ring() -> TestResult {
    let document = cyclooctyne()?;
    let prepared = prepare_selection(&document, &serial_atoms(1..=8)?, Scope::Selection)?;
    let preview = layout::place(&prepared)?;
    assert_eq!(preview.positions.len(), 8, "every ring atom is placed");
    let [component] = preview.components.as_slice() else {
        return Err("the cyclooctyne must place as one component".into());
    };
    let [ring] = component.rings.as_slice() else {
        return Err("the cyclooctyne must place as one ring".into());
    };
    assert_eq!(ring.atoms.len(), 8, "the ring holds its eight atoms");
    Ok(())
}

#[test]
fn a_ring_of_more_than_twelve_atoms_is_large_alone_and_when_fused_to_benzene() -> TestResult {
    let cases: [(&str, Document, u32); 2] = [
        ("a 14-membered ring", ring(14)?, 14),
        (
            "a 13-membered ring fused to benzene",
            molecule(&carbons(17), &singles(&hexagon_fused_to(13)))?,
            17,
        ),
    ];
    for (name, document, count) in cases {
        let selected = serial_atoms(1..=count)?;
        assert_eq!(
            prepare_selection(&document, &selected, Scope::Selection).err(),
            Some(LayoutError::LargeRingInLayoutSet {
                atoms: selected,
                limit: 12,
            }),
            "{name}: the limit is 12 atoms per ring",
        );
    }
    Ok(())
}

#[test]
fn a_twelve_ring_fused_to_benzene_is_placed_with_every_bond_at_the_layout_length() -> TestResult {
    let document = molecule(&carbons(16), &singles(&hexagon_fused_to(12)))?;
    let prepared = prepare_selection(&document, &serial_atoms(1..=16)?, Scope::Selection)?;
    assert_eq!(
        prepared.bond_length_pt, BOND_LENGTH_PT,
        "the document draws bonds at 30 pt",
    );
    let preview = layout::place(&prepared)?;
    assert_eq!(
        preview.positions.len(),
        16,
        "every atom of the system is placed"
    );
    let placed: BTreeMap<AtomId, Point> = preview
        .positions
        .iter()
        .map(|placement| (placement.atom, placement.after))
        .collect();
    let mut checked = 0;
    for (bond_id, bond) in document.bonds() {
        let (Some(begin), Some(end)) = (placed.get(&bond.begin), placed.get(&bond.end)) else {
            return Err(format!("bond {bond_id:?} has an end without a placed position").into());
        };
        let length = distance(*begin, *end);
        assert!(
            (length - BOND_LENGTH_PT).abs() <= BOND_TOLERANCE_PT,
            "bond {bond_id:?} is {length} pt long, not {BOND_LENGTH_PT} pt",
        );
        checked += 1;
    }
    assert_eq!(
        checked, 17,
        "the system has 17 bonds, and each one was checked"
    );
    Ok(())
}

#[test]
fn bridged_is_reported_before_large_and_large_before_not_regular() -> TestResult {
    let mut edges = singles(&hexagon_fused_to(13));
    set_triple(&mut edges, 8, 9)?;
    let cases: [(&str, Document, Vec<AtomId>, LayoutError); 2] = [
        (
            "bicyclo[11.1.1]pentadecane: bridged (5b) before its 14-ring is large (5d)",
            bicyclo_11_1_1_pentadecane()?,
            serial_atoms(1..=15)?,
            LayoutError::FusedRingInLayoutSet {
                atoms: serial_atoms(1..=15)?,
            },
        ),
        (
            "benzene fused to a 13-ring with a triple bond in the 13-ring: large (5d) before 5e",
            molecule(&carbons(17), &edges)?,
            serial_atoms(1..=17)?,
            LayoutError::LargeRingInLayoutSet {
                atoms: serial_atoms(1..=17)?,
                limit: 12,
            },
        ),
    ];
    for (name, document, selected, expected) in cases {
        assert_eq!(
            prepare_selection(&document, &selected, Scope::Selection).err(),
            Some(expected),
            "{name}",
        );
    }
    Ok(())
}

#[test]
fn a_spiro_pair_keeps_spiro_ring_in_layout_set() -> TestResult {
    let cases: [(&str, Document, u32); 2] = [
        (
            "naphthalene with a spiro cyclopentane",
            naphthalene_with_spiro_cyclopentane()?,
            14,
        ),
        ("spiro[4.5]decane", spiro_decane()?, 10),
    ];
    for (name, document, count) in cases {
        let selected = serial_atoms(1..=count)?;
        assert_eq!(
            prepare_selection(&document, &selected, Scope::Selection).err(),
            Some(LayoutError::SpiroRingInLayoutSet { atoms: selected }),
            "{name}",
        );
    }
    Ok(())
}

#[test]
fn only_an_element_above_ten_at_a_phenalene_centre_is_a_central_reduction_candidate() -> TestResult
{
    let selected = serial_atoms(1..=13)?;
    let cases: [(&str, &str, Result<(), LayoutError>); 4] = [
        ("carbon centre, element 6", "C", Ok(())),
        ("neon centre, element 10", "Ne", Ok(())),
        (
            "sodium centre, element 11",
            "Na",
            Err(LayoutError::FusedRingInLayoutSet {
                atoms: serial_atoms(1..=13)?,
            }),
        ),
        (
            "silicon centre, element 14",
            "Si",
            Err(LayoutError::FusedRingInLayoutSet {
                atoms: serial_atoms(1..=13)?,
            }),
        ),
    ];
    for (name, symbol, expected) in cases {
        let centre =
            Element::from_symbol(symbol).ok_or_else(|| format!("{symbol} is not an element"))?;
        let outcome = prepare_selection(&phenalene(centre)?, &selected, Scope::Selection);
        assert_eq!(outcome.map(|_| ()), expected, "{name}");
    }
    Ok(())
}

#[test]
fn placement_asks_once_per_planner_step_ring_component_atom_and_overlap_row() -> TestResult {
    let document = naphthalene()?;
    let prepared = prepare_selection(&document, &serial_atoms(1..=10)?, Scope::Selection)?;
    let probe = Probe::counting();
    let expected = layout::place(&prepared)?;
    assert_eq!(layout::place_with(&prepared, &probe), Ok(Ok(expected)));
    // One question for the planner's one system, one for its one peel step, one for each of the two
    // construction rings, one for the component, one for each of the ten atoms and one for each of
    // the ten overlap rows: 1 + 1 + 2 + 1 + 10 + 10 = 25.
    assert_eq!(
        probe.asked.get(),
        25,
        "the questions of the naphthalene placement"
    );
    Ok(())
}

#[test]
fn an_interrupt_at_any_planner_construction_component_atom_or_overlap_question_stops_placement()
-> TestResult {
    let document = naphthalene()?;
    let prepared = prepare_selection(&document, &serial_atoms(1..=10)?, Scope::Selection)?;
    // Question 1 is the planner's, 2 its peel step, 3 and 4 the construction's, 5 the component,
    // 6 to 15 the atoms and 16 to 25 the overlap rows.
    for question in [1, 2, 3, 4, 5, 15, 16, 25] {
        let probe = Probe::stopping_at(question);
        assert_eq!(
            layout::place_with(&prepared, &probe),
            Err(Interrupted::TimeLimit),
            "a stop at question {question} stops the placement",
        );
        assert_eq!(
            probe.asked.get(),
            question,
            "no question is asked after question {question}",
        );
    }
    let past_the_end = Probe::stopping_at(26);
    let expected = layout::place(&prepared)?;
    assert_eq!(
        layout::place_with(&prepared, &past_the_end),
        Ok(Ok(expected)),
        "a stop at question 26 is never asked",
    );
    assert_eq!(
        past_the_end.asked.get(),
        25,
        "the placement asks 25 questions in all"
    );
    Ok(())
}

#[test]
fn a_chain_asks_only_component_atom_and_overlap_questions() -> TestResult {
    let document = molecule(&carbons(4), &singles(&[(0, 1), (1, 2), (2, 3)]))?;
    let prepared = prepare_selection(&document, &serial_atoms(1..=4)?, Scope::Selection)?;
    let probe = Probe::counting();
    let expected = layout::place(&prepared)?;
    assert_eq!(layout::place_with(&prepared, &probe), Ok(Ok(expected)));
    // One question for the component, one before each of the four atoms and one for each of the
    // four overlap rows: 1 + 4 + 4.
    assert_eq!(probe.asked.get(), 9, "a chain asks 1 + 4 + 4 questions");
    Ok(())
}
