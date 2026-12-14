//! Ring-fusion placement of the chain layout preview, through the public API. An ortho- or
//! peri-fused system of regular rings is placed with every bond one bond length, every ring a
//! regular polygon, the two rings that share a bond on opposite sides of it, and no two atoms
//! coincident. The system is one ring-system unit of the ring rows: a core row with peel index 0,
//! then one fused row for each other ring in build order. A substituent leaves a one-ring atom
//! along the outward radial of its ring, and a fusion atom along the bisector of its exterior
//! sector. Placement is deterministic and gives each atom the same place when the atoms are created
//! in the reverse order. Each expected value follows from the geometry of regular polygons or from
//! the placement rules named in its test.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use chemifree_domain::document::{
    Atom, AtomId, AtomRef, BondOrder, Command, Document, DocumentId, NewAtomPositions, Point,
};
use chemifree_domain::element::Element;
use chemifree_domain::layout::{self, PlacedComponent, Preview, RingRole, RingRowKind, Scope};
use chemifree_domain::scene::Selection;

/// A test or helper returns this, so that a failed setup is reported with its error.
type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The bond length of every document of this file, in pt: the default bond length.
const BOND_PT: f64 = 30.0;

/// The tolerance, in pt or in degrees, of every comparison of a computed geometry.
const GEOMETRY_TOLERANCE: f64 = 1e-9;

/// The distance, in pt, at or below which two atoms count as coincident.
const COINCIDENT_LIMIT_PT: f64 = 1e-6;

/// The tolerance, in pt, of a comparison between two placements of the same atoms.
const RENUMBER_TOLERANCE_PT: f64 = 1e-6;

/// The distance, in pt, between neighbouring places in the row where the atoms are created.
const PLACE_SPACING_PT: f64 = 40.0;

/// A molecule of the test. Its atoms are numbered from zero, its bonds carry their orders, and its
/// rings are cycles of those numbers in walk order.
struct Molecule {
    name: &'static str,
    atom_count: usize,
    bonds: Vec<(usize, usize, BondOrder)>,
    rings: Vec<Vec<usize>>,
    /// How many bonds two rings share. Each such bond has its two rings on opposite sides.
    fused_bonds: usize,
    /// How many ring systems the molecule has.
    systems: usize,
}

/// The bonds that close each cycle of `rings`, each once, as (lower, higher) pairs in ascending
/// order.
fn cycle_edges(rings: &[Vec<usize>]) -> BTreeSet<(usize, usize)> {
    let mut edges = BTreeSet::new();
    for ring in rings {
        for (&first, &second) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            edges.insert((first.min(second), first.max(second)));
        }
    }
    edges
}

/// A molecule whose rings are the given cycles and whose bonds are the edges of those cycles, all
/// single. Its atoms are numbered from zero to its largest ring atom.
fn ring_molecule(name: &'static str, rings: &[&[usize]], fused_bonds: usize) -> Molecule {
    let rings: Vec<Vec<usize>> = rings.iter().map(|ring| ring.to_vec()).collect();
    let atom_count = rings
        .iter()
        .flatten()
        .max()
        .map_or(0, |&largest| largest + 1);
    let bonds: Vec<(usize, usize, BondOrder)> = cycle_edges(&rings)
        .into_iter()
        .map(|(first, second)| (first, second, BondOrder::Single))
        .collect();
    Molecule {
        name,
        atom_count,
        bonds,
        rings,
        fused_bonds,
        systems: 1,
    }
}

/// Naphthalene: two hexagons that share a bond.
fn naphthalene() -> Molecule {
    ring_molecule(
        "naphthalene",
        &[&[0, 1, 2, 3, 4, 5], &[4, 6, 7, 8, 9, 5]],
        1,
    )
}

/// Fluorene: a five-membered ring between two hexagons. Atom 0 is the CH2 bridge of the
/// five-membered ring, and its two neighbours are fusion atoms.
fn fluorene() -> Molecule {
    ring_molecule(
        "fluorene",
        &[
            &[0, 1, 2, 3, 4],
            &[1, 2, 8, 7, 6, 5],
            &[3, 4, 12, 11, 10, 9],
        ],
        2,
    )
}

/// Pyrene: four hexagons, in which atoms 14 and 15 are each shared by three of them.
fn pyrene() -> Molecule {
    ring_molecule(
        "pyrene",
        &[
            &[0, 1, 2, 14, 12, 13],
            &[2, 3, 4, 5, 15, 14],
            &[5, 6, 7, 8, 9, 15],
            &[9, 10, 11, 12, 14, 15],
        ],
        5,
    )
}

/// The fused systems of the table, each a system of regular rings, in the order they are checked.
fn fused_table() -> Vec<Molecule> {
    vec![
        naphthalene(),
        ring_molecule(
            "anthracene",
            &[
                &[0, 1, 2, 3, 4, 5],
                &[0, 1, 6, 7, 8, 9],
                &[3, 4, 10, 11, 12, 13],
            ],
            2,
        ),
        ring_molecule(
            "phenanthrene",
            &[
                &[0, 1, 2, 3, 4, 5],
                &[1, 2, 6, 7, 8, 9],
                &[0, 10, 11, 12, 13, 5],
            ],
            2,
        ),
        pyrene(),
        fluorene(),
        ring_molecule("indane", &[&[0, 1, 2, 3, 4, 5], &[0, 1, 6, 7, 8]], 1),
        ring_molecule("azulene", &[&[0, 1, 2, 3, 4, 5, 6], &[0, 1, 7, 8, 9]], 1),
        ring_molecule(
            "gonane",
            &[
                &[0, 1, 2, 3, 4, 5],
                &[4, 5, 6, 7, 8, 9],
                &[6, 7, 10, 11, 12, 13],
                &[10, 11, 14, 15, 16],
            ],
            3,
        ),
        ring_molecule(
            "biphenylene",
            &[&[0, 1, 2, 3, 4, 5], &[6, 7, 8, 9, 10, 11], &[4, 5, 6, 7]],
            2,
        ),
        ring_molecule(
            "two octagons",
            &[&[0, 1, 2, 3, 4, 5, 6, 7], &[6, 7, 8, 9, 10, 11, 12, 13]],
            1,
        ),
    ]
}

/// `base` with one more carbon, which is named `name` and single-bonded to atom `on`.
fn with_methyl(mut base: Molecule, name: &'static str, on: usize) -> Molecule {
    base.bonds.push((on, base.atom_count, BondOrder::Single));
    base.atom_count += 1;
    base.name = name;
    base
}

/// Cyclooctyne: an eight-membered ring with a triple bond between atoms 0 and 1.
fn cyclooctyne() -> Molecule {
    let mut molecule = ring_molecule("cyclooctyne", &[&[0, 1, 2, 3, 4, 5, 6, 7]], 0);
    for (first, second, order) in &mut molecule.bonds {
        if (*first, *second) == (0, 1) {
            *order = BondOrder::Triple;
        }
    }
    molecule
}

/// Two hexagons, 0 to 5 and 6 to 11, joined by the single bond from atom 0 to atom 6.
fn two_hexagons_joined_by_a_bond() -> Molecule {
    let mut molecule = ring_molecule(
        "two hexagons joined by a bond",
        &[&[0, 1, 2, 3, 4, 5], &[6, 7, 8, 9, 10, 11]],
        0,
    );
    molecule.bonds.push((0, 6, BondOrder::Single));
    molecule.systems = 2;
    molecule
}

/// Two naphthalenes, on atoms 0 to 9 and 10 to 19, joined by the chain 0-20-21-10.
fn two_naphthalenes_joined_by_a_chain() -> Molecule {
    let mut molecule = ring_molecule(
        "two naphthalenes joined by a chain",
        &[
            &[0, 1, 2, 3, 4, 5],
            &[4, 6, 7, 8, 9, 5],
            &[10, 11, 12, 13, 14, 15],
            &[14, 16, 17, 18, 19, 15],
        ],
        2,
    );
    // Carbons 20 and 21 are the two-carbon chain from atom 0 to atom 10.
    molecule.atom_count = 22;
    molecule.bonds.extend([
        (0, 20, BondOrder::Single),
        (20, 21, BondOrder::Single),
        (21, 10, BondOrder::Single),
    ]);
    molecule.systems = 2;
    molecule
}

/// The creation order that keeps the atom numbers of `molecule`.
fn identity_order(molecule: &Molecule) -> Vec<usize> {
    (0..molecule.atom_count).collect()
}

/// The creation order that numbers the atoms of `molecule` backwards.
fn reversed_order(molecule: &Molecule) -> Vec<usize> {
    (0..molecule.atom_count).rev().collect()
}

/// The place of molecule atom `index` in its document: a point in one row, `PLACE_SPACING_PT`
/// from its neighbour. Each atom has its own place, so that its placed position can be matched to
/// it by its molecule number.
fn place_of(index: usize) -> TestResult<Point> {
    let column = f64::from(u32::try_from(index)?);
    Ok(Point::new(PLACE_SPACING_PT * column, 0.0)?)
}

/// The creation index of molecule atom `atom`, which is its position in `order`.
fn created_index(order: &[usize], atom: usize) -> TestResult<usize> {
    order
        .iter()
        .position(|&index| index == atom)
        .ok_or_else(|| format!("atom {atom} is not in the creation order").into())
}

/// A document of carbons. Created atom `k` is molecule atom `order[k]`, at its own place, and the
/// bonds are those of `molecule`.
fn build_document(molecule: &Molecule, order: &[usize]) -> TestResult<Document> {
    let id = DocumentId::parse("fused-placement").ok_or("the document id is not valid")?;
    let mut document = Document::new(id, "Fused placement")?;
    let mut commands: Vec<Command> = Vec::with_capacity(order.len() + molecule.bonds.len());
    for &index in order {
        commands.push(Command::AddAtom {
            atom: Atom::from(Element::CARBON),
            positions: NewAtomPositions::Single(place_of(index)?),
            bond_to: None,
        });
    }
    for (begin, end, bond_order) in &molecule.bonds {
        commands.push(Command::AddBond {
            begin: AtomRef::Created(created_index(order, *begin)?),
            end: AtomRef::Created(created_index(order, *end)?),
            order: bond_order.clone(),
        });
    }
    document.apply(&commands)?;
    Ok(document)
}

/// Prepares every atom of `document` as one selection of its first instance, in the scope
/// Selection.
fn prepare_all(document: &Document) -> TestResult<layout::Preparation> {
    let atoms: BTreeSet<AtomId> = document.atoms().map(|(id, _)| id).collect();
    let selection = Selection {
        atoms,
        ..Selection::default()
    };
    Ok(layout::prepare(
        document,
        document.first_instance(),
        &selection,
        Scope::Selection,
    )?)
}

/// A placed molecule: the layout preview, the placed position of each atom by molecule number, and
/// the molecule number of each atom identifier.
struct Placed {
    preview: Preview,
    positions: BTreeMap<usize, Point>,
    index_of: BTreeMap<AtomId, usize>,
}

/// The placed position of each atom of `preview`, by molecule number. The `before` place of each
/// placement must be the place the atom was created at, which ties each number to its atom.
fn positions_by_index(
    preview: &Preview,
    index_of: &BTreeMap<AtomId, usize>,
) -> TestResult<BTreeMap<usize, Point>> {
    let mut positions = BTreeMap::new();
    for placement in &preview.positions {
        let index = index_of
            .get(&placement.atom)
            .copied()
            .ok_or("a placed atom is not in the molecule")?;
        let expected = place_of(index)?;
        let before = placement.before;
        let gap = distance(before, expected);
        assert!(
            gap <= GEOMETRY_TOLERANCE,
            "atom {index} was created at {expected:?} but is placed from {before:?}"
        );
        positions.insert(index, placement.after);
    }
    Ok(positions)
}

/// Creates `molecule` with its atoms in `order`, selects every atom, and places the selection.
fn place_in_order(molecule: &Molecule, order: &[usize]) -> TestResult<Placed> {
    let document = build_document(molecule, order)?;
    let ids: Vec<AtomId> = document.atoms().map(|(id, _)| id).collect();
    let index_of: BTreeMap<AtomId, usize> = ids.into_iter().zip(order.iter().copied()).collect();
    let prepared = prepare_all(&document)?;
    let preview = layout::place(&prepared)?;
    let positions = positions_by_index(&preview, &index_of)?;
    Ok(Placed {
        preview,
        positions,
        index_of,
    })
}

/// The placed position of molecule atom `index`.
fn position_of(positions: &BTreeMap<usize, Point>, index: usize) -> TestResult<Point> {
    positions
        .get(&index)
        .copied()
        .ok_or_else(|| format!("atom {index} has no placed position").into())
}

/// The molecule numbers of `atoms`, as a set.
fn indices_of(atoms: &[AtomId], index_of: &BTreeMap<AtomId, usize>) -> TestResult<BTreeSet<usize>> {
    let mut indices = BTreeSet::new();
    for atom in atoms {
        let index = index_of
            .get(atom)
            .copied()
            .ok_or_else(|| format!("{atom:?} is not in the molecule"))?;
        indices.insert(index);
    }
    Ok(indices)
}

/// The one layout component of `preview`.
fn only_component(preview: &Preview) -> TestResult<&PlacedComponent> {
    match preview.components.as_slice() {
        [component] => Ok(component),
        other => Err(format!("expected one layout component, got {}", other.len()).into()),
    }
}

/// The distance in pt between `first` and `second`.
fn distance(first: Point, second: Point) -> f64 {
    (second.x() - first.x()).hypot(second.y() - first.y())
}

/// The interior angle in degrees at `apex` between the directions to `first` and to `second`,
/// from 0 to 180, computed with atan2.
fn interior_angle(apex: Point, first: Point, second: Point) -> f64 {
    let (ux, uy) = (first.x() - apex.x(), first.y() - apex.y());
    let (vx, vy) = (second.x() - apex.x(), second.y() - apex.y());
    (ux * vy - uy * vx)
        .abs()
        .atan2(ux * vx + uy * vy)
        .to_degrees()
}

/// The direction in degrees from `from` to `to`, measured from +x towards +y.
fn direction(from: Point, to: Point) -> f64 {
    (to.y() - from.y()).atan2(to.x() - from.x()).to_degrees()
}

/// The smaller of the two angles between the directions `first` and `second`, from 0 to 180.
fn angle_gap(first: f64, second: f64) -> f64 {
    let turn = (first - second).rem_euclid(360.0);
    turn.min(360.0 - turn)
}

/// The sign-carrying cross product that tells which side of the line from `start` to `finish`
/// `point` lies on: positive on one side, negative on the other.
fn side_of(start: Point, finish: Point, point: Point) -> f64 {
    (finish.x() - start.x()) * (point.y() - start.y())
        - (finish.y() - start.y()) * (point.x() - start.x())
}

/// The mean of the placed positions of the atoms of `ring`, which is the centre of a regular
/// polygon through them.
fn centroid(ring: &[usize], positions: &BTreeMap<usize, Point>) -> TestResult<Point> {
    let count = f64::from(u32::try_from(ring.len())?);
    let mut sum_x = 0.0;
    let mut sum_y = 0.0;
    for &atom in ring {
        let at = position_of(positions, atom)?;
        sum_x += at.x();
        sum_y += at.y();
    }
    Ok(Point::new(sum_x / count, sum_y / count)?)
}

/// Each atom of `cycle` with its two neighbours in the cycle, as (before, atom, after).
fn corners(cycle: &[usize]) -> Vec<(usize, usize, usize)> {
    let count = cycle.len();
    let before = cycle
        .iter()
        .cycle()
        .skip(count.saturating_sub(1))
        .take(count);
    let after = cycle.iter().cycle().skip(1).take(count);
    before
        .zip(cycle)
        .zip(after)
        .map(|((&previous, &atom), &next)| (previous, atom, next))
        .collect()
}

/// Whether `first` and `second` are neighbours in `cycle`, which closes from its last atom to its
/// first.
fn holds_bond(cycle: &[usize], first: usize, second: usize) -> bool {
    cycle
        .iter()
        .zip(cycle.iter().cycle().skip(1))
        .any(|(&from, &to)| (from == first && to == second) || (from == second && to == first))
}

/// Asserts that `actual` is within `GEOMETRY_TOLERANCE` of (`x`, `y`) on both axes.
fn assert_near(actual: Point, x: f64, y: f64, label: &str) {
    assert!(
        (actual.x() - x).abs() <= GEOMETRY_TOLERANCE
            && (actual.y() - y).abs() <= GEOMETRY_TOLERANCE,
        "{label}: expected ({x}, {y}), got ({}, {})",
        actual.x(),
        actual.y()
    );
}

/// Asserts that the points of `first` and `second` are the same set within
/// `RENUMBER_TOLERANCE_PT`, each point matched by exactly one point of the other placement.
fn assert_same_point_set(
    name: &str,
    first: &BTreeMap<usize, Point>,
    second: &BTreeMap<usize, Point>,
) {
    let left: Vec<Point> = first.values().copied().collect();
    let right: Vec<Point> = second.values().copied().collect();
    assert_eq!(
        left.len(),
        right.len(),
        "{name}: both placements have the same number of atoms"
    );
    for (from, to) in [(&left, &right), (&right, &left)] {
        for point in from {
            let partners = to
                .iter()
                .filter(|other| distance(*point, **other) <= RENUMBER_TOLERANCE_PT)
                .count();
            assert_eq!(
                partners, 1,
                "{name}: {point:?} has {partners} partners in the other placement"
            );
        }
    }
}

/// Asserts the ring roles of a molecule with `systems` ring systems. Every system has one core row
/// with peel index 0, and its fused rows have the peel indices 1, 2, ... in build order.
fn assert_roles(name: &str, roles: &[RingRole], systems: usize) {
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    for role in roles {
        assert!(
            role.system < systems,
            "{name}: a ring row names system {} of {systems}",
            role.system
        );
        seen.insert(role.system);
    }
    assert_eq!(
        seen.len(),
        systems,
        "{name}: every ring system has a ring row"
    );
    for system in 0..systems {
        let own: Vec<RingRole> = roles
            .iter()
            .copied()
            .filter(|role| role.system == system)
            .collect();
        let cores: Vec<RingRole> = own
            .iter()
            .copied()
            .filter(|role| role.kind == RingRowKind::Core)
            .collect();
        assert_eq!(cores.len(), 1, "{name}: system {system} has one core row");
        assert!(
            cores.iter().all(|role| role.peel_index == 0),
            "{name}: the core row of system {system} has peel index 0"
        );
        let mut fused: Vec<usize> = own
            .iter()
            .filter(|role| role.kind == RingRowKind::Fused)
            .map(|role| role.peel_index)
            .collect();
        fused.sort_unstable();
        let expected: Vec<usize> = (1..=fused.len()).collect();
        assert_eq!(
            fused, expected,
            "{name}: the fused rows of system {system} have peel indices 1, 2, ... in build order"
        );
    }
}

/// Asserts what every placement of a fused molecule must show: one component, every bond one bond
/// length, every ring a regular polygon, the two rings that share a bond on opposite sides of it,
/// no two atoms coincident, one ring row per ring, and the ring roles of its systems.
fn assert_fused_layout(molecule: &Molecule, placed: &Placed) -> TestResult {
    let name = molecule.name;
    let positions = &placed.positions;
    assert_eq!(
        placed.preview.components.len(),
        1,
        "{name}: the molecule is one layout component"
    );
    assert_eq!(
        positions.len(),
        molecule.atom_count,
        "{name}: every atom has a placed position"
    );
    for (first, second, _) in &molecule.bonds {
        let length = distance(
            position_of(positions, *first)?,
            position_of(positions, *second)?,
        );
        assert!(
            (length - BOND_PT).abs() <= GEOMETRY_TOLERANCE,
            "{name}: bond {first}-{second} is {length} pt, expected {BOND_PT} pt"
        );
    }
    for ring in &molecule.rings {
        let sides = f64::from(u32::try_from(ring.len())?);
        let expected = 180.0 - 360.0 / sides;
        for (before, atom, after) in corners(ring) {
            let apex = position_of(positions, atom)?;
            let next = position_of(positions, after)?;
            let angle = interior_angle(apex, position_of(positions, before)?, next);
            assert!(
                (angle - expected).abs() <= GEOMETRY_TOLERANCE,
                "{name}: the angle at {atom} of ring {ring:?} is {angle} degrees, \
                 expected {expected}"
            );
            let side = distance(apex, next);
            assert!(
                (side - BOND_PT).abs() <= GEOMETRY_TOLERANCE,
                "{name}: the side {atom}-{after} of ring {ring:?} is {side} pt"
            );
        }
    }
    let mut shared = 0;
    for (index, first) in molecule.rings.iter().enumerate() {
        for second in molecule.rings.iter().skip(index + 1) {
            let common: Vec<usize> = first
                .iter()
                .copied()
                .filter(|atom| second.contains(atom))
                .collect();
            let &[begin, end] = common.as_slice() else {
                continue;
            };
            assert!(
                holds_bond(first, begin, end) && holds_bond(second, begin, end),
                "{name}: rings {first:?} and {second:?} share atoms {begin} and {end} \
                 but not a bond"
            );
            shared += 1;
            let start = position_of(positions, begin)?;
            let finish = position_of(positions, end)?;
            let first_side = side_of(start, finish, centroid(first, positions)?);
            let second_side = side_of(start, finish, centroid(second, positions)?);
            assert!(
                first_side * second_side < 0.0,
                "{name}: rings sharing bond {begin}-{end} lie on one side of it, \
                 at {first_side} and {second_side}"
            );
        }
    }
    assert_eq!(
        shared, molecule.fused_bonds,
        "{name}: the number of bonds that two rings share"
    );
    let points: Vec<Point> = positions.values().copied().collect();
    for (index, first) in points.iter().enumerate() {
        for second in points.iter().skip(index + 1) {
            let gap = distance(*first, *second);
            assert!(
                gap > COINCIDENT_LIMIT_PT,
                "{name}: two atoms are {gap} pt apart, at {first:?} and {second:?}"
            );
        }
    }
    let component = only_component(&placed.preview)?;
    assert_eq!(
        component.rings.len(),
        molecule.rings.len(),
        "{name}: one ring row per ring"
    );
    assert_eq!(
        component.ring_roles.len(),
        component.rings.len(),
        "{name}: one role per ring row"
    );
    let mut row_sets: Vec<BTreeSet<usize>> = Vec::with_capacity(component.rings.len());
    for row in &component.rings {
        row_sets.push(indices_of(&row.atoms, &placed.index_of)?);
    }
    let distinct_rows: BTreeSet<BTreeSet<usize>> = row_sets.iter().cloned().collect();
    let rings: BTreeSet<BTreeSet<usize>> = molecule
        .rings
        .iter()
        .map(|ring| ring.iter().copied().collect::<BTreeSet<usize>>())
        .collect();
    assert_eq!(
        distinct_rows.len(),
        row_sets.len(),
        "{name}: no two ring rows name the same atoms"
    );
    assert_eq!(
        distinct_rows, rings,
        "{name}: the ring rows name exactly the rings of the molecule"
    );
    assert_roles(name, &component.ring_roles, molecule.systems);
    Ok(())
}

#[test]
fn fused_systems_are_regular_polygons_on_shared_bonds() -> TestResult {
    for molecule in fused_table() {
        let placed = place_in_order(&molecule, &identity_order(&molecule))
            .map_err(|error| format!("{}: {error}", molecule.name))?;
        assert_fused_layout(&molecule, &placed)?;
    }
    Ok(())
}

#[test]
fn methyl_on_an_alpha_atom_leaves_along_the_outward_radial() -> TestResult {
    let molecule = with_methyl(naphthalene(), "1-methylnaphthalene", 0);
    let placed = place_in_order(&molecule, &identity_order(&molecule))?;
    assert_fused_layout(&molecule, &placed)?;
    // Atom 0 lies on the hexagon of atoms 0 to 5, and the methyl is atom 10.
    let centre = centroid(&[0, 1, 2, 3, 4, 5], &placed.positions)?;
    let alpha = position_of(&placed.positions, 0)?;
    let methyl = position_of(&placed.positions, 10)?;
    let (dx, dy) = (alpha.x() - centre.x(), alpha.y() - centre.y());
    let radius = dx.hypot(dy);
    assert_near(
        methyl,
        alpha.x() + BOND_PT * dx / radius,
        alpha.y() + BOND_PT * dy / radius,
        "the methyl on atom 0 leaves along the radial of its hexagon",
    );
    Ok(())
}

#[test]
fn methyl_on_a_fusion_atom_leaves_along_the_exterior_bisector() -> TestResult {
    let molecule = with_methyl(naphthalene(), "4a-methylnaphthalene", 4);
    let placed = place_in_order(&molecule, &identity_order(&molecule))?;
    assert_fused_layout(&molecule, &placed)?;
    // Atoms 4 and 5 are the two fusion atoms. At atom 4 the exterior sector is the one that
    // lies opposite the shared bond, so the methyl points away from atom 5.
    let fusion = position_of(&placed.positions, 4)?;
    let partner = position_of(&placed.positions, 5)?;
    let methyl = position_of(&placed.positions, 10)?;
    let gap = angle_gap(
        direction(fusion, methyl),
        direction(fusion, partner) + 180.0,
    );
    assert!(
        gap <= GEOMETRY_TOLERANCE,
        "the methyl on fusion atom 4 is {gap} degrees from the bisector opposite atom 5"
    );
    Ok(())
}

#[test]
fn two_naphthalenes_joined_by_a_chain_are_two_systems_in_one_component() -> TestResult {
    let molecule = two_naphthalenes_joined_by_a_chain();
    let placed = place_in_order(&molecule, &identity_order(&molecule))?;
    assert_fused_layout(&molecule, &placed)?;
    let component = only_component(&placed.preview)?;
    assert_eq!(
        component.rings.len(),
        4,
        "four ring rows, two per naphthalene"
    );
    // Each system is one naphthalene: its ring rows lie all on atoms 0 to 9 or all on atoms 10 to
    // 19, and the two systems lie on different sides of the chain.
    let mut sides: BTreeMap<usize, BTreeSet<bool>> = BTreeMap::new();
    for (row, role) in component.rings.iter().zip(&component.ring_roles) {
        let atoms = indices_of(&row.atoms, &placed.index_of)?;
        let first = atoms.iter().all(|index| (0..10).contains(index));
        let second = atoms.iter().all(|index| (10..20).contains(index));
        assert!(
            first || second,
            "a ring row of system {} straddles the two naphthalenes: {atoms:?}",
            role.system
        );
        sides.entry(role.system).or_default().insert(first);
    }
    for (system, side) in &sides {
        assert_eq!(side.len(), 1, "system {system} lies in one naphthalene");
    }
    let distinct: BTreeSet<bool> = sides
        .values()
        .filter_map(|side| side.first().copied())
        .collect();
    assert_eq!(
        distinct.len(),
        2,
        "the two systems are the two naphthalenes"
    );
    Ok(())
}

#[test]
fn placing_the_same_preparation_twice_gives_equal_previews() -> TestResult {
    for molecule in [
        pyrene(),
        with_methyl(naphthalene(), "1-methylnaphthalene", 0),
    ] {
        let document = build_document(&molecule, &identity_order(&molecule))?;
        let prepared = prepare_all(&document)?;
        let first = layout::place(&prepared)?;
        let second = layout::place(&prepared)?;
        assert_eq!(
            first, second,
            "{}: one preparation placed twice",
            molecule.name
        );
        let again = layout::place(&prepare_all(&document)?)?;
        assert_eq!(
            first, again,
            "{}: a second preparation of the same document",
            molecule.name
        );
    }
    Ok(())
}

#[test]
fn reversed_creation_order_gives_the_same_point_set_for_symmetric_systems() -> TestResult {
    let molecules = [
        pyrene(),
        two_naphthalenes_joined_by_a_chain(),
        with_methyl(fluorene(), "9-methylfluorene", 0),
    ];
    for molecule in molecules {
        let forward = place_in_order(&molecule, &identity_order(&molecule))?;
        let backward = place_in_order(&molecule, &reversed_order(&molecule))?;
        assert_same_point_set(molecule.name, &forward.positions, &backward.positions);
    }
    Ok(())
}

#[test]
fn reversed_creation_order_places_each_atom_of_an_asymmetric_molecule_at_the_same_point()
-> TestResult {
    // The methyl on atom 5 of fluorene, a benzene carbon next to a fusion atom, leaves the two
    // benzene rings without a symmetry that fixes the methyl.
    let molecules = [
        with_methyl(naphthalene(), "1-methylnaphthalene", 0),
        with_methyl(fluorene(), "5-methylfluorene", 5),
    ];
    for molecule in molecules {
        let forward = place_in_order(&molecule, &identity_order(&molecule))?;
        let backward = place_in_order(&molecule, &reversed_order(&molecule))?;
        for index in 0..molecule.atom_count {
            let before = position_of(&forward.positions, index)?;
            let after = position_of(&backward.positions, index)?;
            let gap = distance(before, after);
            assert!(
                gap <= RENUMBER_TOLERANCE_PT,
                "{}: atom {index} is at {before:?} created in order and at {after:?} \
                 created in reverse, {gap} pt apart",
                molecule.name
            );
        }
    }
    Ok(())
}

#[test]
fn cyclooctyne_alone_is_one_core_row_placed_as_a_regular_octagon() -> TestResult {
    let molecule = cyclooctyne();
    let placed = place_in_order(&molecule, &identity_order(&molecule))?;
    assert_fused_layout(&molecule, &placed)?;
    let component = only_component(&placed.preview)?;
    assert_eq!(
        component.ring_roles,
        [RingRole {
            system: 0,
            kind: RingRowKind::Core,
            peel_index: 0,
        }],
        "a lone ring is its own core row of system 0"
    );
    Ok(())
}

#[test]
fn two_separate_hexagons_joined_by_a_bond_are_two_core_rows() -> TestResult {
    let molecule = two_hexagons_joined_by_a_bond();
    let placed = place_in_order(&molecule, &identity_order(&molecule))?;
    assert_fused_layout(&molecule, &placed)?;
    let component = only_component(&placed.preview)?;
    for row in &component.rings {
        assert_eq!(row.atoms.len(), 6, "a lone hexagon row has its six atoms");
    }
    let mut roles = component.ring_roles.clone();
    roles.sort_by_key(|role| role.system);
    assert_eq!(
        roles,
        [
            RingRole {
                system: 0,
                kind: RingRowKind::Core,
                peel_index: 0,
            },
            RingRole {
                system: 1,
                kind: RingRowKind::Core,
                peel_index: 0,
            },
        ],
        "each lone hexagon is the core row of its own system"
    );
    Ok(())
}

/// The molecule numbers of the atoms of the core ring row of the placed molecule.
fn core_ring_atoms(placed: &Placed) -> TestResult<BTreeSet<usize>> {
    let component = only_component(&placed.preview)?;
    let row = component
        .rings
        .iter()
        .zip(&component.ring_roles)
        .find(|(_, role)| role.kind == RingRowKind::Core)
        .map(|(row, _)| row)
        .ok_or("the system has no core row")?;
    indices_of(&row.atoms, &placed.index_of)
}

#[test]
fn an_exocyclic_substituent_does_not_change_the_core_of_naphthalene() -> TestResult {
    // The planner reads the whole molecule graph, so O counts a substituent. O only enters the
    // priority when the ring is in the prepared set R, which needs a bond shared by more than two
    // working-set pairs. No planar ortho-fused system reaches that, so a substituent cannot change
    // the S2 priority outcome here, and the core stays what the bare system gives.
    let bare = naphthalene();
    let on_first = with_methyl(naphthalene(), "naphthalene with methyl on ring 0", 0);
    let on_second = with_methyl(naphthalene(), "naphthalene with methyl on ring 1", 7);
    let expected = core_ring_atoms(&place_in_order(&bare, &identity_order(&bare))?)?;
    for molecule in [&on_first, &on_second] {
        let core = core_ring_atoms(&place_in_order(molecule, &identity_order(molecule))?)?;
        assert_eq!(core, expected, "{}", molecule.name);
    }
    Ok(())
}
