//! Behavioural tests of the layout ring catalog through its public API: the selected cycle basis,
//! the initial catalog, the derived entries, the component strategies and refinements, the work
//! bounds and the typed refusals. Each fixture is a public chemical structure written as 0-based
//! atom index pairs with single bonds b1, b2, ... in list order. Expected counts, sizes, orders and
//! limits come from the documented contract or from the structure, never from the producer's
//! output. Renumbering is compared on identifier-free atom sets, because a tie may change a ring ID
//! (the identifier-tie exception in the catalog documentation).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use chemifree_domain::document::{Atom, AtomId, Bond, BondId, BondOrder};
use chemifree_domain::element::Element;
use chemifree_domain::graph::MoleculeGraph;
use chemifree_domain::layout::ring_catalog::{
    CatalogError, CatalogOptions, Derived, Profile, Refinement, Ring, RingCatalog, RingId,
    RingKind, Strategy, ring_catalog, ring_catalog_with,
};

/// The result of one test step. A `?` error names the step that failed.
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// The atoms and bonds of one graph, in the form that `MoleculeGraph::from_parts` takes.
type Parts = (Vec<(AtomId, Atom)>, Vec<(BondId, Bond)>);

/// The two atoms of each bond, by bond ID.
type BondEnds = BTreeMap<BondId, (AtomId, AtomId)>;

/// The number of fixtures in [`fixtures`], pinned so that a dropped fixture fails the loop.
const FIXTURE_COUNT: usize = 26;

/// The fixtures that the forced high-rank producer must handle.
const FORCED_FIXTURES: [&str; 9] = [
    "benzene",
    "naphthalene",
    "norbornane",
    "bicyclo[1.1.1]pentane",
    "K4",
    "cubane",
    "adamantane",
    "spiro[4.5]decane",
    "pyrene",
];

/// The pinned values of one fixture. `initial_sizes` holds the atom count of each initial ring in
/// catalog order. `derived_bonds` holds the bond count of each derived entry in ascending order,
/// and `atom_numbers` holds the a-numbers of each initial ring in catalog order. A `None` leaves
/// the value unpinned.
struct Expected {
    fixture: &'static str,
    basis: usize,
    alternatives: usize,
    initial_sizes: &'static [usize],
    derived_bonds: Option<&'static [usize]>,
    atom_numbers: Option<&'static [&'static [u32]]>,
}

/// The pinned fixture values. Each row names the structure's chemistry where it is not obvious.
const EXPECTED: &[Expected] = &[
    // One hexagon.
    Expected {
        fixture: "benzene",
        basis: 1,
        alternatives: 0,
        initial_sizes: &[6],
        derived_bonds: Some(&[]),
        atom_numbers: None,
    },
    // Two hexagons sharing one bond; their symmetric difference is the ten-atom perimeter.
    Expected {
        fixture: "naphthalene",
        basis: 2,
        alternatives: 0,
        initial_sizes: &[6, 6],
        derived_bonds: Some(&[10]),
        atom_numbers: None,
    },
    // A pentagon and a hexagon sharing one bond.
    Expected {
        fixture: "indane",
        basis: 2,
        alternatives: 0,
        initial_sizes: &[5, 6],
        derived_bonds: Some(&[9]),
        atom_numbers: None,
    },
    // Three hexagons fused in a line; the pair sums and the outer perimeter are derived.
    Expected {
        fixture: "anthracene",
        basis: 3,
        alternatives: 0,
        initial_sizes: &[6, 6, 6],
        derived_bonds: Some(&[10, 10, 14]),
        atom_numbers: None,
    },
    // Three hexagons fused in an angle.
    Expected {
        fixture: "phenanthrene",
        basis: 3,
        alternatives: 0,
        initial_sizes: &[6, 6, 6],
        derived_bonds: Some(&[10, 10, 14]),
        atom_numbers: None,
    },
    // Four hexagons; the alternatives and derived entries are not pinned.
    Expected {
        fixture: "pyrene",
        basis: 4,
        alternatives: 0,
        initial_sizes: &[6, 6, 6, 6],
        derived_bonds: None,
        atom_numbers: None,
    },
    // A hexagon and a pentagon sharing only one atom, so they form no shared-bond system.
    Expected {
        fixture: "spiro[4.5]decane",
        basis: 2,
        alternatives: 0,
        initial_sizes: &[5, 6],
        derived_bonds: Some(&[]),
        atom_numbers: None,
    },
    // Two pentagons sharing only one atom.
    Expected {
        fixture: "spiro[4.4]nonane",
        basis: 2,
        alternatives: 0,
        initial_sizes: &[5, 5],
        derived_bonds: Some(&[]),
        atom_numbers: None,
    },
    // Two triangles sharing only one atom.
    Expected {
        fixture: "spiro[2.2]pentane",
        basis: 2,
        alternatives: 0,
        initial_sizes: &[3, 3],
        derived_bonds: Some(&[]),
        atom_numbers: None,
    },
    // Two pentagons sharing two bonds; their symmetric difference is a hexagon.
    Expected {
        fixture: "norbornane",
        basis: 2,
        alternatives: 0,
        initial_sizes: &[5, 5],
        derived_bonds: Some(&[6]),
        atom_numbers: None,
    },
    // Four hexagons with one alternative; the derived entries are not pinned.
    Expected {
        fixture: "adamantane",
        basis: 3,
        alternatives: 1,
        initial_sizes: &[6, 6, 6, 6],
        derived_bonds: None,
        atom_numbers: None,
    },
    // Six squares with one alternative; the derived entries are not pinned.
    Expected {
        fixture: "cubane",
        basis: 5,
        alternatives: 1,
        initial_sizes: &[4, 4, 4, 4, 4, 4],
        derived_bonds: None,
        atom_numbers: None,
    },
    // One twelve-membered ring.
    Expected {
        fixture: "cyclododecane",
        basis: 1,
        alternatives: 0,
        initial_sizes: &[12],
        derived_bonds: Some(&[]),
        atom_numbers: None,
    },
    // Three squares on two bridgeheads; the third square is the alternative of the two basis rings.
    Expected {
        fixture: "bicyclo[1.1.1]pentane",
        basis: 2,
        alternatives: 1,
        initial_sizes: &[4, 4, 4],
        derived_bonds: Some(&[]),
        atom_numbers: None,
    },
    // A triangle and a square sharing one bond; their symmetric difference is a pentagon.
    Expected {
        fixture: "bicyclo[2.1.0]pentane",
        basis: 2,
        alternatives: 0,
        initial_sizes: &[3, 4],
        derived_bonds: Some(&[5]),
        atom_numbers: None,
    },
    // Two triangles joined by one bond that lies in no ring.
    Expected {
        fixture: "bicyclopropyl",
        basis: 2,
        alternatives: 0,
        initial_sizes: &[3, 3],
        derived_bonds: Some(&[]),
        atom_numbers: None,
    },
    // A triangle with a dangling chain. The chain is pruned, so the ring is a0-a1-a2 only.
    Expected {
        fixture: "propylcyclopropane",
        basis: 1,
        alternatives: 0,
        initial_sizes: &[3],
        derived_bonds: Some(&[]),
        atom_numbers: Some(&[&[1, 2, 3]]),
    },
];

/// A named fixture: its atom count and its single bonds as 0-based atom index pairs.
struct Fixture {
    name: &'static str,
    atoms: usize,
    edges: Vec<(usize, usize)>,
}

impl Fixture {
    /// The atoms and bonds of the fixture, ready for `MoleculeGraph::from_parts`.
    fn parts(&self) -> TestResult<Parts> {
        build_parts(self.atoms, &singles(&self.edges))
    }

    /// The graph of the fixture.
    fn graph(&self) -> TestResult<MoleculeGraph> {
        let (atoms, bonds) = self.parts()?;
        Ok(MoleculeGraph::from_parts(atoms, bonds))
    }
}

/// The bonds of the cycle of `len` atoms that starts at atom index `start`, in walk order.
fn cycle(start: usize, len: usize) -> Vec<(usize, usize)> {
    (0..len)
        .map(|step| (start + step, start + (step + 1) % len))
        .collect()
}

/// The edges of `base` followed by `more`.
fn chain(mut base: Vec<(usize, usize)>, more: &[(usize, usize)]) -> Vec<(usize, usize)> {
    base.extend_from_slice(more);
    base
}

/// Two hexagons that share the bond between atoms 4 and 5.
fn naphthalene_edges() -> Vec<(usize, usize)> {
    chain(cycle(0, 6), &[(4, 6), (6, 7), (7, 8), (8, 9), (9, 5)])
}

/// Two `sides`-membered rings joined by one bond at each corner.
fn prism_edges(sides: usize) -> Vec<(usize, usize)> {
    let rungs: Vec<(usize, usize)> = (0..sides).map(|corner| (corner, corner + sides)).collect();
    chain(chain(cycle(0, sides), &cycle(sides, sides)), &rungs)
}

/// `count` cyclopropanes in a row, each sharing one atom with the next.
fn spiro_cyclopropanes(count: usize) -> Vec<(usize, usize)> {
    (0..count)
        .flat_map(|k| {
            [
                (2 * k, 2 * k + 1),
                (2 * k + 1, 2 * k + 2),
                (2 * k + 2, 2 * k),
            ]
        })
        .collect()
}

/// `count` cyclopropanes that share no atom.
fn disconnected_cyclopropanes(count: usize) -> Vec<(usize, usize)> {
    (0..count)
        .flat_map(|k| {
            [
                (3 * k, 3 * k + 1),
                (3 * k + 1, 3 * k + 2),
                (3 * k + 2, 3 * k),
            ]
        })
        .collect()
}

/// Every fixture of this file, in a fixed order.
fn fixtures() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "benzene",
            atoms: 6,
            edges: cycle(0, 6),
        },
        Fixture {
            name: "naphthalene",
            atoms: 10,
            edges: naphthalene_edges(),
        },
        Fixture {
            name: "decalin",
            atoms: 10,
            edges: naphthalene_edges(),
        },
        Fixture {
            name: "indane",
            atoms: 9,
            edges: chain(cycle(0, 6), &[(4, 6), (6, 7), (7, 8), (8, 5)]),
        },
        Fixture {
            name: "anthracene",
            atoms: 14,
            edges: chain(
                naphthalene_edges(),
                &[(7, 10), (10, 11), (11, 12), (12, 13), (13, 8)],
            ),
        },
        Fixture {
            name: "phenanthrene",
            atoms: 14,
            edges: chain(
                naphthalene_edges(),
                &[(6, 10), (10, 11), (11, 12), (12, 13), (13, 7)],
            ),
        },
        Fixture {
            name: "pyrene",
            atoms: 16,
            edges: chain(
                (0..14).map(|index| (index, (index + 1) % 14)).collect(),
                &[(14, 0), (14, 4), (15, 7), (15, 11), (14, 15)],
            ),
        },
        Fixture {
            name: "spiro[4.5]decane",
            atoms: 10,
            edges: chain(cycle(0, 6), &[(0, 6), (6, 7), (7, 8), (8, 9), (9, 0)]),
        },
        Fixture {
            name: "spiro[4.4]nonane",
            atoms: 9,
            edges: chain(cycle(0, 5), &[(0, 5), (5, 6), (6, 7), (7, 8), (8, 0)]),
        },
        Fixture {
            name: "norbornane",
            atoms: 7,
            edges: vec![
                (0, 1),
                (1, 2),
                (2, 3),
                (0, 4),
                (4, 5),
                (5, 3),
                (0, 6),
                (6, 3),
            ],
        },
        Fixture {
            name: "adamantane",
            atoms: 10,
            edges: vec![
                (0, 4),
                (4, 1),
                (0, 5),
                (5, 2),
                (0, 6),
                (6, 3),
                (1, 7),
                (7, 2),
                (1, 8),
                (8, 3),
                (2, 9),
                (9, 3),
            ],
        },
        Fixture {
            name: "cubane",
            atoms: 8,
            edges: vec![
                (0, 1),
                (0, 2),
                (0, 4),
                (1, 3),
                (1, 5),
                (2, 3),
                (2, 6),
                (3, 7),
                (4, 5),
                (4, 6),
                (5, 7),
                (6, 7),
            ],
        },
        Fixture {
            name: "cyclododecane",
            atoms: 12,
            edges: cycle(0, 12),
        },
        Fixture {
            name: "twelve_plus_six",
            atoms: 15,
            edges: chain(cycle(0, 12), &[(2, 12), (12, 13), (13, 14), (14, 0)]),
        },
        Fixture {
            name: "octagonal prism",
            atoms: 16,
            edges: prism_edges(8),
        },
        Fixture {
            name: "nonagonal prism",
            atoms: 18,
            edges: prism_edges(9),
        },
        Fixture {
            name: "K4",
            atoms: 4,
            edges: vec![(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)],
        },
        Fixture {
            name: "bicyclo[1.1.1]pentane",
            atoms: 5,
            edges: vec![(0, 2), (2, 1), (0, 3), (3, 1), (0, 4), (4, 1)],
        },
        Fixture {
            name: "bicyclo[2.1.0]pentane",
            atoms: 5,
            edges: vec![(0, 1), (0, 2), (2, 3), (3, 1), (0, 4), (4, 1)],
        },
        Fixture {
            name: "spiro[2.2]pentane",
            atoms: 5,
            edges: vec![(0, 1), (1, 2), (2, 0), (0, 3), (3, 4), (4, 0)],
        },
        Fixture {
            name: "bicyclopropyl",
            atoms: 6,
            edges: vec![(0, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 5), (5, 3)],
        },
        Fixture {
            name: "propylcyclopropane",
            atoms: 6,
            edges: vec![(0, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 5)],
        },
        Fixture {
            name: "ten spiro cyclopropanes",
            atoms: 21,
            edges: spiro_cyclopropanes(10),
        },
        Fixture {
            name: "ten disconnected cyclopropanes",
            atoms: 30,
            edges: disconnected_cyclopropanes(10),
        },
        Fixture {
            name: "benzene+cyclobutane+cyclopropane",
            atoms: 13,
            edges: chain(chain(cycle(0, 6), &cycle(6, 4)), &cycle(10, 3)),
        },
        Fixture {
            name: "hexane",
            atoms: 6,
            edges: vec![(0, 1), (1, 2), (2, 3), (3, 4), (4, 5)],
        },
    ]
}

/// The fixture with this name.
fn fixture_named(name: &str) -> TestResult<Fixture> {
    fixtures()
        .into_iter()
        .find(|fixture| fixture.name == name)
        .ok_or_else(|| format!("unknown fixture {name}").into())
}

/// A carbon atom.
fn carbon() -> Atom {
    Atom::from(Element::CARBON)
}

/// The atom `a{number}`, numbered from 1.
fn atom_number(number: usize) -> TestResult<AtomId> {
    let serial = u32::try_from(number)?;
    let id = AtomId::from_serial(serial).ok_or("atom numbers start at 1")?;
    Ok(id)
}

/// The bond `b{number}`, numbered from 1.
fn bond_number(number: usize) -> TestResult<BondId> {
    let serial = u32::try_from(number)?;
    let id = BondId::from_serial(serial).ok_or("bond numbers start at 1")?;
    Ok(id)
}

/// The atoms `a1..a{atom_count}` of carbon and the bonds `b1..` in list order, each given by
/// its two 0-based atom indices and its order. Nothing is checked, so a test can build an invalid
/// graph.
fn build_parts(atom_count: usize, bonds: &[(usize, usize, BondOrder)]) -> TestResult<Parts> {
    let atoms = (1..=atom_count)
        .map(|number| -> TestResult<(AtomId, Atom)> { Ok((atom_number(number)?, carbon())) })
        .collect::<TestResult<Vec<_>>>()?;
    let bonds = bonds
        .iter()
        .enumerate()
        .map(
            |(index, (begin, end, order))| -> TestResult<(BondId, Bond)> {
                let bond = Bond::new(
                    atom_number(begin + 1)?,
                    atom_number(end + 1)?,
                    order.clone(),
                );
                Ok((bond_number(index + 1)?, bond))
            },
        )
        .collect::<TestResult<Vec<_>>>()?;
    Ok((atoms, bonds))
}

/// The edges as single bonds.
fn singles(edges: &[(usize, usize)]) -> Vec<(usize, usize, BondOrder)> {
    edges
        .iter()
        .map(|&(begin, end)| (begin, end, BondOrder::Single))
        .collect()
}

/// A graph of carbons with single bonds from 0-based atom index pairs.
fn single_bond_graph(atom_count: usize, edges: &[(usize, usize)]) -> TestResult<MoleculeGraph> {
    let (atoms, bonds) = build_parts(atom_count, &singles(edges))?;
    Ok(MoleculeGraph::from_parts(atoms, bonds))
}

/// `count` isolated carbons.
fn isolated_atoms(count: usize) -> TestResult<Vec<(AtomId, Atom)>> {
    (1..=count)
        .map(|number| -> TestResult<(AtomId, Atom)> { Ok((atom_number(number)?, carbon())) })
        .collect()
}

/// The options with a refinement comparison limit and the other limits at their defaults.
fn refinement_limited(refinement_comparisons: usize) -> CatalogOptions {
    CatalogOptions {
        refinement_comparisons,
        ..CatalogOptions::default()
    }
}

/// The options with a high-rank path limit and the other limits at their defaults.
fn high_rank_limited(high_rank_paths: usize) -> CatalogOptions {
    CatalogOptions {
        high_rank_paths,
        ..CatalogOptions::default()
    }
}

/// The options with a derived candidate limit and the other limits at their defaults.
fn derived_limited(derived_candidates: usize) -> CatalogOptions {
    CatalogOptions {
        derived_candidates,
        ..CatalogOptions::default()
    }
}

/// The ring with this ID, or an error when the ID is not a catalog position.
fn ring_at(catalog: &RingCatalog, id: RingId) -> TestResult<&Ring> {
    catalog
        .ring(id)
        .ok_or_else(|| format!("ring {} is not in the catalog", id.index()).into())
}

/// The catalog positions of some rings.
fn indices(ids: &[RingId]) -> Vec<usize> {
    ids.iter().map(|id| id.index()).collect()
}

/// The atom counts of the rings of one profile, in catalog order.
fn atom_counts(catalog: &RingCatalog, profile: Profile) -> TestResult<Vec<usize>> {
    catalog
        .profile(profile)
        .into_iter()
        .map(|id| -> TestResult<usize> { Ok(ring_at(catalog, id)?.atoms.len()) })
        .collect()
}

/// The bond counts of the rings of one profile, in catalog order.
fn bond_counts(catalog: &RingCatalog, profile: Profile) -> TestResult<Vec<usize>> {
    catalog
        .profile(profile)
        .into_iter()
        .map(|id| -> TestResult<usize> { Ok(ring_at(catalog, id)?.bonds.len()) })
        .collect()
}

/// The a-numbers of the atoms of each initial ring, in catalog order, without identifiers.
fn initial_atom_numbers(catalog: &RingCatalog) -> BTreeSet<BTreeSet<u32>> {
    catalog
        .rings()
        .iter()
        .take(catalog.initial_len())
        .map(|ring| ring.atoms.iter().map(|atom| atom.serial()).collect())
        .collect()
}

/// The bonds as a set.
fn bond_set(bonds: &[BondId]) -> BTreeSet<BondId> {
    bonds.iter().copied().collect()
}

/// The bond ends of a graph, by bond ID.
fn bond_ends(graph: &MoleculeGraph) -> BondEnds {
    graph
        .bonds()
        .map(|(id, bond)| (id, (bond.begin, bond.end)))
        .collect()
}

/// The two atoms of one bond.
fn ends_of(ends: &BondEnds, bond: BondId) -> TestResult<(AtomId, AtomId)> {
    let Some(&pair) = ends.get(&bond) else {
        return Err(format!("bond {bond} is not in the graph").into());
    };
    Ok(pair)
}

/// The atoms that the bonds touch, in ascending order.
fn endpoints_of(bonds: &[BondId], ends: &BondEnds) -> TestResult<Vec<AtomId>> {
    let mut atoms = BTreeSet::new();
    for &bond in bonds {
        let (begin, end) = ends_of(ends, bond)?;
        atoms.insert(begin);
        atoms.insert(end);
    }
    Ok(atoms.into_iter().collect())
}

/// The symmetric difference of the bond sets of the rings with these IDs.
fn xor_of(catalog: &RingCatalog, ids: &[RingId]) -> TestResult<BTreeSet<BondId>> {
    let mut total: BTreeSet<BondId> = BTreeSet::new();
    for &id in ids {
        let bonds = bond_set(&ring_at(catalog, id)?.bonds);
        total = total.symmetric_difference(&bonds).copied().collect();
    }
    Ok(total)
}

/// The number of connected components of a graph, where an atom with no bond is a component.
fn component_count(graph: &MoleculeGraph) -> usize {
    let mut neighbours: BTreeMap<AtomId, Vec<AtomId>> =
        graph.atoms().map(|(id, _)| (id, Vec::new())).collect();
    for (_, bond) in graph.bonds() {
        neighbours.entry(bond.begin).or_default().push(bond.end);
        neighbours.entry(bond.end).or_default().push(bond.begin);
    }
    let mut seen: BTreeSet<AtomId> = BTreeSet::new();
    let mut components = 0_usize;
    for &start in neighbours.keys() {
        if !seen.insert(start) {
            continue;
        }
        components += 1;
        let mut frontier = vec![start];
        while let Some(atom) = frontier.pop() {
            for &next in neighbours.get(&atom).into_iter().flatten() {
                if seen.insert(next) {
                    frontier.push(next);
                }
            }
        }
    }
    components
}

/// The cycle rank of a whole graph: its bonds minus its atoms plus its components. It is counted
/// here, without the catalog.
fn cycle_rank(graph: &MoleculeGraph) -> TestResult<usize> {
    let bonds = graph.bonds().len();
    let atoms = graph.atoms().len();
    let Some(rank) = (bonds + component_count(graph)).checked_sub(atoms) else {
        return Err("bonds plus components must cover the atoms".into());
    };
    Ok(rank)
}

/// Whether the bond sets are linearly independent over GF(2). Each row is reduced by the row whose
/// pivot is its least bond, so a set that reduces to nothing is a combination of earlier rows.
fn gf2_independent(sets: &[BTreeSet<BondId>]) -> bool {
    let mut pivots: BTreeMap<BondId, BTreeSet<BondId>> = BTreeMap::new();
    for set in sets {
        let mut reduced = set.clone();
        loop {
            let Some(&lead) = reduced.first() else {
                return false;
            };
            if let Some(row) = pivots.get(&lead) {
                reduced = reduced.symmetric_difference(row).copied().collect();
            } else {
                pivots.insert(lead, reduced);
                break;
            }
        }
    }
    true
}

/// Whether the bonds form one simple cycle: every atom they touch has exactly two of them, and
/// the atoms are connected.
fn is_simple_cycle(bonds: &[BondId], ends: &BondEnds) -> TestResult<bool> {
    let mut neighbours: BTreeMap<AtomId, Vec<AtomId>> = BTreeMap::new();
    for &bond in bonds {
        let (begin, end) = ends_of(ends, bond)?;
        neighbours.entry(begin).or_default().push(end);
        neighbours.entry(end).or_default().push(begin);
    }
    if neighbours.values().any(|adjacent| adjacent.len() != 2) {
        return Ok(false);
    }
    let Some(&start) = neighbours.keys().next() else {
        return Ok(false);
    };
    let mut reached = BTreeSet::from([start]);
    let mut frontier = vec![start];
    while let Some(atom) = frontier.pop() {
        for &next in neighbours.get(&atom).into_iter().flatten() {
            if reached.insert(next) {
                frontier.push(next);
            }
        }
    }
    Ok(reached.len() == neighbours.len())
}

/// The order key of the initial catalog: the atom count, then the ascending bond IDs.
fn order_key(ring: &Ring) -> (usize, &[BondId]) {
    (ring.atoms.len(), ring.bonds.as_slice())
}

/// Records a mismatch of one pinned value, naming the fixture.
fn expect_eq<T: Debug + PartialEq>(
    mismatches: &mut Vec<String>,
    fixture: &str,
    what: &str,
    actual: T,
    expected: T,
) {
    if actual != expected {
        mismatches.push(format!(
            "{fixture}: {what} is {actual:?}, expected {expected:?}"
        ));
    }
}

/// The catalog properties that hold for every fixture. Each message names the fixture.
fn check_invariants(name: &str, graph: &MoleculeGraph, catalog: &RingCatalog) -> TestResult {
    let ends = bond_ends(graph);
    let rings = catalog.rings();
    let initial = catalog.initial_len();
    let basis = catalog.profile(Profile::Basis);
    let alternatives = catalog.profile(Profile::Alternatives);

    let rank = cycle_rank(graph)?;
    let component_rank: usize = catalog
        .components()
        .iter()
        .map(|component| component.rank)
        .sum();
    assert_eq!(
        component_rank, rank,
        "{name}: component ranks must sum to bonds - atoms + components"
    );
    assert_eq!(
        basis.len(),
        rank,
        "{name}: profile 0 must hold one ring per unit of cycle rank"
    );

    let basis_sets = basis
        .iter()
        .map(|&id| -> TestResult<BTreeSet<BondId>> { Ok(bond_set(&ring_at(catalog, id)?.bonds)) })
        .collect::<TestResult<Vec<_>>>()?;
    assert!(
        gf2_independent(&basis_sets),
        "{name}: profile 0 rings must be GF(2)-independent"
    );

    let every_ring = catalog.profile(Profile::WithDerived);
    let positions: Vec<usize> = (0..rings.len()).collect();
    assert_eq!(
        indices(&every_ring),
        positions,
        "{name}: ring IDs must equal catalog positions"
    );
    for (id, ring) in every_ring.iter().zip(rings) {
        assert_eq!(
            catalog.ring(*id),
            Some(ring),
            "{name}: ring {} must be found at its own ID",
            id.index()
        );
    }

    for (position, ring) in rings.iter().enumerate() {
        let endpoints = endpoints_of(&ring.bonds, &ends)?;
        assert_eq!(
            ring.atoms, endpoints,
            "{name}: ring {position} atoms must be the sorted endpoints of its bonds"
        );
        assert!(
            ring.bonds
                .windows(2)
                .all(|pair| matches!(pair, [first, second] if first < second)),
            "{name}: ring {position} bonds must ascend without repeats"
        );
        assert!(
            ring.representation
                .windows(2)
                .all(|pair| matches!(pair, [first, second] if first < second)),
            "{name}: ring {position} representation must ascend"
        );
        match ring.kind {
            RingKind::Basis => assert_eq!(
                indices(&ring.representation),
                [position],
                "{name}: basis ring {position} must represent itself"
            ),
            RingKind::Alternative => {
                for &id in &ring.representation {
                    assert_eq!(
                        ring_at(catalog, id)?.kind,
                        RingKind::Basis,
                        "{name}: alternative ring {position} must be represented by basis rings"
                    );
                }
                assert_eq!(
                    xor_of(catalog, &ring.representation)?,
                    bond_set(&ring.bonds),
                    "{name}: alternative ring {position} must equal the XOR of its representation"
                );
            }
            RingKind::Derived => {
                assert!(
                    ring.representation.iter().all(|id| id.index() < initial),
                    "{name}: derived ring {position} must be seeded by initial rings"
                );
                assert_eq!(
                    xor_of(catalog, &ring.representation)?,
                    bond_set(&ring.bonds),
                    "{name}: derived ring {position} must be the symmetric difference of its seeds"
                );
            }
        }
    }

    for (position, ring) in rings.iter().enumerate().take(initial) {
        assert!(
            is_simple_cycle(&ring.bonds, &ends)?,
            "{name}: initial ring {position} must be a simple cycle"
        );
    }

    let initial_rings: Vec<&Ring> = rings.iter().take(initial).collect();
    for (position, pair) in initial_rings.windows(2).enumerate() {
        if let [first, second] = pair {
            assert!(
                order_key(first) < order_key(second),
                "{name}: initial rings {position} and {} are out of catalog order",
                position + 1
            );
        }
    }

    let distinct: BTreeSet<&[BondId]> = rings.iter().map(|ring| ring.bonds.as_slice()).collect();
    assert_eq!(
        distinct.len(),
        rings.len(),
        "{name}: no two rings may share a bond set"
    );

    assert_eq!(
        initial,
        basis.len() + alternatives.len(),
        "{name}: profile 1 must hold profile 0 and the alternatives"
    );
    let derived = catalog.profile(Profile::Derived).len();
    assert_eq!(
        initial + derived,
        rings.len(),
        "{name}: profile 3 must hold the rings after the initial catalog"
    );
    assert_eq!(
        every_ring.len(),
        rings.len(),
        "{name}: profile 4 must hold every ring"
    );
    Ok(())
}

#[test]
fn catalog_invariants_hold_for_every_fixture() -> TestResult {
    let fixtures = fixtures();
    assert_eq!(
        fixtures.len(),
        FIXTURE_COUNT,
        "the fixture list must hold {FIXTURE_COUNT} fixtures"
    );
    let mut visited: Vec<&str> = Vec::new();
    for fixture in &fixtures {
        let graph = fixture.graph()?;
        let catalog = ring_catalog(&graph)?;
        check_invariants(fixture.name, &graph, &catalog)?;
        visited.push(fixture.name);
    }
    assert_eq!(
        visited.len(),
        FIXTURE_COUNT,
        "every fixture must be visited"
    );
    Ok(())
}

#[test]
fn fixture_expectations() -> TestResult {
    let mut mismatches: Vec<String> = Vec::new();
    for row in EXPECTED {
        let name = row.fixture;
        let catalog = ring_catalog(&fixture_named(name)?.graph()?)?;
        let initial = catalog.initial_len();
        let sizes: Vec<usize> = catalog
            .rings()
            .iter()
            .take(initial)
            .map(|ring| ring.atoms.len())
            .collect();
        let mut derived: Vec<usize> = catalog
            .rings()
            .iter()
            .skip(initial)
            .map(|ring| ring.bonds.len())
            .collect();
        derived.sort_unstable();
        expect_eq(
            &mut mismatches,
            name,
            "profile 0 count",
            catalog.profile(Profile::Basis).len(),
            row.basis,
        );
        expect_eq(
            &mut mismatches,
            name,
            "profile 1 ring atom counts",
            sizes,
            row.initial_sizes.to_vec(),
        );
        expect_eq(
            &mut mismatches,
            name,
            "profile 2 count",
            catalog.profile(Profile::Alternatives).len(),
            row.alternatives,
        );
        if let Some(expected) = row.derived_bonds {
            expect_eq(
                &mut mismatches,
                name,
                "derived bond counts",
                derived,
                expected.to_vec(),
            );
            expect_eq(
                &mut mismatches,
                name,
                "profile 4 count",
                catalog.profile(Profile::WithDerived).len(),
                initial + expected.len(),
            );
        }
        if let Some(expected) = row.atom_numbers {
            let actual: Vec<Vec<u32>> = catalog
                .rings()
                .iter()
                .take(initial)
                .map(|ring| ring.atoms.iter().map(|atom| atom.serial()).collect())
                .collect();
            expect_eq(
                &mut mismatches,
                name,
                "initial ring atom numbers",
                actual,
                expected.iter().map(|numbers| numbers.to_vec()).collect(),
            );
        }
    }
    assert!(
        mismatches.is_empty(),
        "fixture expectations differ:\n{}",
        mismatches.join("\n")
    );
    Ok(())
}

#[test]
fn decalin_and_naphthalene_give_equal_catalogs() -> TestResult {
    let decalin = ring_catalog(&fixture_named("decalin")?.graph()?)?;
    let naphthalene = fixture_named("naphthalene")?;
    let alternating: Vec<(usize, usize, BondOrder)> = naphthalene
        .edges
        .iter()
        .enumerate()
        .map(|(index, &(begin, end))| {
            let order = if index % 2 == 0 {
                BondOrder::Double
            } else {
                BondOrder::Single
            };
            (begin, end, order)
        })
        .collect();
    let (atoms, bonds) = build_parts(naphthalene.atoms, &alternating)?;
    let aromatic = ring_catalog(&MoleculeGraph::from_parts(atoms, bonds))?;
    assert_eq!(
        aromatic, decalin,
        "naphthalene with alternating double bonds must give the decalin catalog"
    );
    Ok(())
}

#[test]
fn prism_rank_boundary_selects_producer() -> TestResult {
    let octagonal = ring_catalog(&fixture_named("octagonal prism")?.graph()?)?;
    let [component] = octagonal.components() else {
        return Err("the octagonal prism must form one component".into());
    };
    assert_eq!(component.rank, 9, "octagonal prism: component rank");
    assert_eq!(
        component.strategy,
        Strategy::LowRank,
        "octagonal prism: rank 9 must use the low-rank producer"
    );
    assert_eq!(
        octagonal.profile(Profile::Basis).len(),
        9,
        "octagonal prism: profile 0 count"
    );

    let nonagonal = ring_catalog(&fixture_named("nonagonal prism")?.graph()?)?;
    let [component] = nonagonal.components() else {
        return Err("the nonagonal prism must form one component".into());
    };
    assert_eq!(component.rank, 10, "nonagonal prism: component rank");
    assert_eq!(
        component.strategy,
        Strategy::HighRank,
        "nonagonal prism: rank 10 must use the high-rank producer"
    );
    assert!(
        component.paths > 0,
        "nonagonal prism: the high-rank producer must create path states, found {}",
        component.paths
    );
    assert_eq!(
        nonagonal.profile(Profile::Basis).len(),
        10,
        "nonagonal prism: profile 0 count"
    );
    Ok(())
}

#[test]
fn ten_disconnected_cyclopropanes_use_low_rank_each() -> TestResult {
    let catalog = ring_catalog(&fixture_named("ten disconnected cyclopropanes")?.graph()?)?;
    assert_eq!(
        catalog.components().len(),
        10,
        "ten disconnected cyclopropanes: component count"
    );
    for component in catalog.components() {
        assert_eq!(
            component.rank, 1,
            "ten disconnected cyclopropanes: each component has rank 1"
        );
        assert_eq!(
            component.strategy,
            Strategy::LowRank,
            "ten disconnected cyclopropanes: a rank 1 component must use the low-rank producer, \
             whatever the total rank"
        );
    }
    assert_eq!(
        catalog.profile(Profile::Basis).len(),
        10,
        "ten disconnected cyclopropanes: profile 0 count"
    );
    Ok(())
}

#[test]
fn ten_spiro_cyclopropanes_use_high_rank() -> TestResult {
    let catalog = ring_catalog(&fixture_named("ten spiro cyclopropanes")?.graph()?)?;
    let [component] = catalog.components() else {
        return Err("the spiro chain must form one component".into());
    };
    assert_eq!(
        component.rank, 10,
        "ten spiro cyclopropanes: component rank"
    );
    assert_eq!(
        component.strategy,
        Strategy::HighRank,
        "ten spiro cyclopropanes: rank 10 must use the high-rank producer"
    );
    assert_eq!(
        atom_counts(&catalog, Profile::Basis)?,
        [3; 10],
        "ten spiro cyclopropanes: every basis ring must be a cyclopropane"
    );
    Ok(())
}

#[test]
fn forced_high_rank_yields_rank_independent_simple_rings() -> TestResult {
    let options = CatalogOptions {
        force_high_rank: true,
        ..CatalogOptions::default()
    };
    for name in FORCED_FIXTURES {
        let graph = fixture_named(name)?.graph()?;
        let catalog = ring_catalog_with(&graph, &options)?;
        assert!(
            !catalog.components().is_empty(),
            "{name}: a cyclic fixture must have a component"
        );
        for component in catalog.components() {
            assert_eq!(
                component.strategy,
                Strategy::HighRank,
                "{name}: a forced component must use the high-rank producer"
            );
            assert_eq!(
                component.refinement,
                Refinement::NotRun,
                "{name}: the high-rank producer runs no refinement"
            );
        }
        check_invariants(name, &graph, &catalog)?;
        if name == "bicyclo[1.1.1]pentane" {
            assert_eq!(
                catalog.profile(Profile::Alternatives).len(),
                1,
                "bicyclo[1.1.1]pentane: the forced producer must keep its equal-length alternative"
            );
        }
    }
    Ok(())
}

#[test]
fn same_size_rings_order_by_first_bond_member() -> TestResult {
    // Two disjoint triangles. The first holds b1, b5 and b6 and the second holds b2, b3 and b4.
    let graph = single_bond_graph(6, &[(0, 1), (3, 4), (4, 5), (5, 3), (1, 2), (2, 0)])?;
    let catalog = ring_catalog(&graph)?;
    let [first, second] = catalog.rings() else {
        return Err("two disjoint triangles must give two rings".into());
    };
    assert_eq!(
        first.bonds,
        [bond_number(1)?, bond_number(5)?, bond_number(6)?],
        "two triangles: ring 0 must be the one whose first bond is b1"
    );
    assert_eq!(
        first.atoms,
        [atom_number(1)?, atom_number(2)?, atom_number(3)?],
        "two triangles: ring 0 must hold atoms a1, a2 and a3"
    );
    assert_eq!(
        second.bonds,
        [bond_number(2)?, bond_number(3)?, bond_number(4)?],
        "two triangles: ring 1 must be the triangle of b2, b3 and b4"
    );
    Ok(())
}

#[test]
fn rings_order_by_atom_count_across_components() -> TestResult {
    let catalog = ring_catalog(&fixture_named("benzene+cyclobutane+cyclopropane")?.graph()?)?;
    assert_eq!(
        atom_counts(&catalog, Profile::WithDerived)?,
        [3, 4, 6],
        "benzene, cyclobutane and cyclopropane: rings must order by atom count"
    );
    let expected: Vec<Vec<AtomId>> = [1..=6, 7..=10, 11..=13]
        .into_iter()
        .map(|range| range.map(atom_number).collect::<TestResult<Vec<AtomId>>>())
        .collect::<TestResult<_>>()?;
    let components: Vec<Vec<AtomId>> = catalog
        .components()
        .iter()
        .map(|component| component.atoms.clone())
        .collect();
    assert_eq!(
        components, expected,
        "benzene, cyclobutane and cyclopropane: components must list by lowest atom"
    );
    Ok(())
}

#[test]
fn catalog_is_deterministic() -> TestResult {
    for name in [
        "naphthalene",
        "cubane",
        "bicyclo[1.1.1]pentane",
        "nonagonal prism",
    ] {
        let (atoms, bonds) = fixture_named(name)?.parts()?;
        let first = ring_catalog(&MoleculeGraph::from_parts(atoms.clone(), bonds.clone()))?;
        for _ in 1..20 {
            let again = ring_catalog(&MoleculeGraph::from_parts(atoms.clone(), bonds.clone()))?;
            assert_eq!(
                again, first,
                "{name}: a repeated build must give the same catalog"
            );
        }
        let reversed_atoms: Vec<(AtomId, Atom)> = atoms.into_iter().rev().collect();
        let reversed_bonds: Vec<(BondId, Bond)> = bonds.into_iter().rev().collect();
        let reversed = ring_catalog(&MoleculeGraph::from_parts(reversed_atoms, reversed_bonds))?;
        assert_eq!(
            reversed, first,
            "{name}: listing atoms and bonds in reverse order must give the same catalog"
        );
    }
    Ok(())
}

#[test]
fn renumbering_keeps_ring_atom_sets() -> TestResult {
    for name in ["naphthalene", "anthracene", "spiro[4.5]decane"] {
        let fixture = fixture_named(name)?;
        let count = fixture.atoms;
        let original = initial_atom_numbers(&ring_catalog(&fixture.graph()?)?);
        // Atom index i moves to count - 1 - i, so a(i + 1) becomes a(count - i), and the bonds
        // are listed in reverse order.
        let reversed: Vec<(usize, usize)> = fixture
            .edges
            .iter()
            .rev()
            .map(|&(begin, end)| (count - 1 - begin, count - 1 - end))
            .collect();
        let renumbered = ring_catalog(&single_bond_graph(count, &reversed)?)?;
        let total = u32::try_from(count + 1)?;
        let mapped: BTreeSet<BTreeSet<u32>> = initial_atom_numbers(&renumbered)
            .into_iter()
            .map(|set| set.into_iter().map(|number| total - number).collect())
            .collect();
        assert_eq!(
            mapped, original,
            "{name}: renumbering must keep the initial ring atom sets"
        );
    }
    Ok(())
}

#[test]
fn refinement_guard_trips_one_below_its_measured_cost() -> TestResult {
    for (name, basis_count) in [("naphthalene", 2), ("cubane", 5)] {
        let graph = fixture_named(name)?.graph()?;
        let default = ring_catalog(&graph)?;
        let [component] = default.components() else {
            return Err(format!("{name} must form one component").into());
        };
        let Refinement::Complete { comparisons } = component.refinement else {
            return Err(format!(
                "{name}: the default refinement must finish, found {:?}",
                component.refinement
            )
            .into());
        };
        assert!(
            comparisons >= (1_usize << component.rank) - 1,
            "{name}: a finished traversal examines every subset, found {comparisons} comparisons"
        );

        let at_cost = ring_catalog_with(&graph, &refinement_limited(comparisons))?;
        assert_eq!(
            at_cost, default,
            "{name}: a limit equal to the measured cost must keep the catalog"
        );

        let below = ring_catalog_with(&graph, &refinement_limited(comparisons - 1))?;
        let [below_component] = below.components() else {
            return Err(format!("{name} must form one component").into());
        };
        assert_eq!(
            below_component.refinement,
            Refinement::Tripped {
                comparisons: comparisons - 1
            },
            "{name}: one comparison below the measured cost must trip the guard"
        );
        assert_eq!(
            below.profile(Profile::Basis).len(),
            basis_count,
            "{name}: a tripped refinement must keep its basis"
        );
        assert!(
            below.profile(Profile::Alternatives).is_empty(),
            "{name}: a tripped refinement must materialize no alternatives"
        );

        let zero = ring_catalog_with(&graph, &refinement_limited(0))?;
        let [zero_component] = zero.components() else {
            return Err(format!("{name} must form one component").into());
        };
        assert_eq!(
            zero_component.refinement,
            Refinement::Tripped { comparisons: 0 },
            "{name}: a zero limit must trip before the first subset"
        );
    }
    Ok(())
}

#[test]
fn high_rank_path_limit_boundary() -> TestResult {
    let graph = fixture_named("nonagonal prism")?.graph()?;
    let default = ring_catalog(&graph)?;
    let [component] = default.components() else {
        return Err("the nonagonal prism must form one component".into());
    };
    let paths = component.paths;
    assert!(
        paths > 0,
        "nonagonal prism: the high-rank producer must create path states"
    );
    let at_count = ring_catalog_with(&graph, &high_rank_limited(paths))?;
    assert_eq!(
        at_count, default,
        "nonagonal prism: a path limit equal to the measured count must keep the catalog"
    );
    assert_eq!(
        ring_catalog_with(&graph, &high_rank_limited(paths - 1)),
        Err(CatalogError::WorkLimit { limit: paths - 1 }),
        "nonagonal prism: one path state below the measured count must refuse with the work limit"
    );
    Ok(())
}

#[test]
fn derived_work_limit_boundary() -> TestResult {
    let graph = fixture_named("anthracene")?.graph()?;
    let default = ring_catalog(&graph)?;
    let Derived::Complete { candidates } = default.derived() else {
        return Err("anthracene's derived generation must finish under the default limit".into());
    };
    assert!(
        candidates >= 3,
        "anthracene: at least three symmetric differences must be formed, found {candidates}"
    );
    assert_eq!(
        default.attempted_depth(),
        3,
        "anthracene: the attempted depth"
    );

    let at_count = ring_catalog_with(&graph, &derived_limited(candidates))?;
    assert_eq!(
        at_count, default,
        "anthracene: a candidate limit equal to the measured count must keep the catalog"
    );

    let below = ring_catalog_with(&graph, &derived_limited(candidates - 1))?;
    assert_eq!(
        below.derived(),
        Derived::WorkLimit {
            limit: candidates - 1
        },
        "anthracene: one candidate below the measured count must stop at the limit"
    );
    assert_eq!(
        below.profile(Profile::WithDerived),
        below.profile(Profile::Initial),
        "anthracene: a work limit must keep no derived entry"
    );
    assert_eq!(
        below.rings().len(),
        below.initial_len(),
        "anthracene: a work limit must keep profiles 0 and 1 only"
    );
    assert_eq!(
        below.attempted_depth(),
        3,
        "anthracene: the attempted depth is recorded even at a work limit"
    );
    Ok(())
}

#[test]
fn twelve_ring_with_fused_hexagon_records_relation() -> TestResult {
    let catalog = ring_catalog(&fixture_named("twelve_plus_six")?.graph()?)?;
    assert_eq!(
        atom_counts(&catalog, Profile::Basis)?,
        [6, 12],
        "twelve_plus_six: basis ring atom counts"
    );
    let relations = catalog.large_ring_relations();
    let [relation] = relations else {
        return Err(format!(
            "twelve_plus_six: expected one large-ring relation, found {}",
            relations.len()
        )
        .into());
    };
    assert_eq!(
        relation.ring.index(),
        1,
        "twelve_plus_six: the twelve-membered ring must be the relation's ring"
    );
    assert_eq!(
        indices(&relation.neighbours),
        [0],
        "twelve_plus_six: the hexagon must be the only neighbour"
    );
    let remainder: Vec<BondId> = (3..=12).map(bond_number).collect::<TestResult<_>>()?;
    assert_eq!(
        relation.remainder, remainder,
        "twelve_plus_six: the remainder must be bonds b3 to b12"
    );
    assert_eq!(
        catalog.profile(Profile::WithDerived).len(),
        3,
        "twelve_plus_six: two basis rings and one derived entry"
    );
    assert_eq!(
        bond_counts(&catalog, Profile::Derived)?,
        [14],
        "twelve_plus_six: the derived entry must have 14 bonds"
    );

    let plain = ring_catalog(&fixture_named("cyclododecane")?.graph()?)?;
    assert!(
        plain.large_ring_relations().is_empty(),
        "cyclododecane: a single ring records no relation"
    );
    Ok(())
}

#[test]
fn acyclic_and_bounds() -> TestResult {
    let hexane = ring_catalog(&fixture_named("hexane")?.graph()?)?;
    assert!(
        hexane.rings().is_empty(),
        "hexane: an acyclic graph has no rings"
    );
    assert!(
        hexane.components().is_empty(),
        "hexane: an acyclic graph has no cyclic component"
    );
    assert_eq!(
        hexane.derived(),
        Derived::Complete { candidates: 0 },
        "hexane: derived generation must form no candidates"
    );

    let accepted = ring_catalog(&MoleculeGraph::from_parts(isolated_atoms(500)?, Vec::new()))?;
    assert!(
        accepted.rings().is_empty() && accepted.components().is_empty(),
        "500 isolated atoms: the largest accepted graph has no rings"
    );

    let refused = ring_catalog(&MoleculeGraph::from_parts(isolated_atoms(501)?, Vec::new()));
    let Err(error) = refused else {
        return Err("501 isolated atoms must be refused".into());
    };
    assert_eq!(
        error,
        CatalogError::TooLarge {
            atoms: 501,
            bonds: 0
        },
        "501 isolated atoms must be refused as too large"
    );
    assert_eq!(
        error.code(),
        "resource_limit",
        "501 isolated atoms: the refusal code"
    );
    Ok(())
}

#[test]
fn invalid_graphs_are_refused() -> TestResult {
    let repeated_atom: Parts = (
        vec![(atom_number(1)?, carbon()), (atom_number(1)?, carbon())],
        Vec::new(),
    );
    let cases: [(&str, Parts); 4] = [
        (
            "a bond to an unlisted atom",
            build_parts(3, &singles(&[(0, 3)]))?,
        ),
        ("a self-loop", build_parts(2, &singles(&[(0, 0)]))?),
        (
            "two bonds between the same atoms",
            build_parts(2, &singles(&[(0, 1), (1, 0)]))?,
        ),
        ("a repeated atom identifier", repeated_atom),
    ];
    for (case, (atoms, bonds)) in cases {
        let graph = MoleculeGraph::from_parts(atoms, bonds);
        assert_eq!(
            ring_catalog(&graph),
            Err(CatalogError::InvalidGraph),
            "{case}: must be refused as an invalid graph"
        );
    }
    assert_eq!(
        CatalogError::InvalidGraph.code(),
        "invalid_graph",
        "an invalid graph must carry the invalid_graph code"
    );
    Ok(())
}

#[test]
fn profile_numbers_and_queries() -> TestResult {
    let profiles = [
        Profile::Basis,
        Profile::Initial,
        Profile::Alternatives,
        Profile::Derived,
        Profile::WithDerived,
    ];
    for (number, profile) in profiles.into_iter().enumerate() {
        let number = u32::try_from(number)?;
        assert_eq!(
            Profile::from_number(number),
            profile,
            "profile number {number} must map to its profile"
        );
        assert_eq!(
            profile.number(),
            number,
            "profile {profile:?} must have number {number}"
        );
    }
    assert_eq!(
        Profile::from_number(5),
        Profile::Basis,
        "an unrecognized profile number must select the basis"
    );
    assert_eq!(
        Profile::from_number(u32::MAX),
        Profile::Basis,
        "the largest profile number must select the basis"
    );

    let catalog = ring_catalog(&fixture_named("naphthalene")?.graph()?)?;
    let fusion_atom = atom_number(5)?;
    assert_eq!(
        indices(&catalog.rings_with_atom(Profile::Basis, fusion_atom)),
        [0, 1],
        "naphthalene: the basis rings through the fusion atom a5"
    );
    assert_eq!(
        indices(&catalog.rings_with_atom(Profile::WithDerived, fusion_atom)),
        [0, 1, 2],
        "naphthalene: the rings with derived entries through the fusion atom a5"
    );
    assert!(
        catalog
            .rings_with_atom(Profile::Basis, atom_number(99)?)
            .is_empty(),
        "naphthalene: an atom outside the graph lies in no ring"
    );
    let fusion_bond = bond_number(5)?;
    assert_eq!(
        indices(&catalog.rings_with_bond(Profile::Basis, fusion_bond)),
        [0, 1],
        "naphthalene: the basis rings through the fusion bond b5"
    );
    assert!(
        catalog
            .rings_with_bond(Profile::Basis, bond_number(99)?)
            .is_empty(),
        "naphthalene: a bond outside the graph lies in no ring"
    );
    Ok(())
}

#[test]
fn derived_and_alternative_representations_name_their_seeds() -> TestResult {
    let naphthalene = ring_catalog(&fixture_named("naphthalene")?.graph()?)?;
    let derived = naphthalene
        .rings()
        .iter()
        .find(|ring| ring.kind == RingKind::Derived)
        .ok_or("naphthalene must have a derived ring")?;
    assert_eq!(
        derived.bonds.len(),
        10,
        "naphthalene: the derived ring is the ten-bond perimeter"
    );
    assert_eq!(
        indices(&derived.representation),
        indices(&naphthalene.profile(Profile::Basis)),
        "naphthalene: the derived ring is seeded by both basis rings"
    );

    let bicyclo = ring_catalog(&fixture_named("bicyclo[1.1.1]pentane")?.graph()?)?;
    let alternative = bicyclo
        .rings()
        .iter()
        .find(|ring| ring.kind == RingKind::Alternative)
        .ok_or("bicyclo[1.1.1]pentane must have an alternative ring")?;
    assert_eq!(
        indices(&alternative.representation),
        indices(&bicyclo.profile(Profile::Basis)),
        "bicyclo[1.1.1]pentane: the alternative is represented by both basis rings"
    );
    Ok(())
}

#[test]
fn bicyclopropyl_bridge_bond_is_in_no_ring() -> TestResult {
    let catalog = ring_catalog(&fixture_named("bicyclopropyl")?.graph()?)?;
    assert!(
        catalog
            .rings_with_bond(Profile::WithDerived, bond_number(4)?)
            .is_empty(),
        "bicyclopropyl: the bridge bond b4 must lie in no ring"
    );
    Ok(())
}
