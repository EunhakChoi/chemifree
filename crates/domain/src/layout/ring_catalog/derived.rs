//! Derived ring entries of the catalog (profile 4): symmetric differences of selected basis rings
//! and retained alternatives, generated for each shared-bond system.
//!
//! [`derive`] runs one generation for each system with at least two selected rings. The seed pool
//! holds the system's selected rings. When the system has more selected rings than the depth, the
//! pool also holds every retained alternative of the catalog. The generation forms the pairs of
//! seeds that share a bond, then extends each frontier by one seed per level, up to the smaller of
//! the depth and the system's selected-ring count. The depth bounds the levels after the pair
//! stage; the pair stage does not depend on it. A candidate map keeps the first representation of
//! each bond set, and a later representation replaces it only when it is strictly shorter. Its keys
//! are materialized in map order, except a key equal to a record that already exists.
//!
//! The simple-cycle guard applies when the pool holds a ring that shares more than one bond with
//! another ring of its system, or when an atom of the pool has three neighbours inside the pool.
//! With the guard on, a pair of two selected basis rings is accepted without the test, while every
//! other pair and every later-level result must be one simple cycle. Work is bounded by the number
//! of symmetric differences formed, never by a clock. Running out of that budget keeps no entry.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::bits::IndexSet;
use super::prepare::Prepared;

/// The inputs of derived generation. Each slice holds one entry per initial catalog ring, indexed
/// by its ring ID. The slices are read together, so the shortest one bounds the rings that take
/// part, and a length mismatch cannot index past a slice.
pub(super) struct DerivedInput<'a> {
    /// The prepared graph, which gives the two atoms of every bond.
    pub(super) prepared: &'a Prepared,
    /// The bond set of each initial ring.
    pub(super) bonds: &'a [IndexSet],
    /// The atom set of each initial ring.
    pub(super) atoms: &'a [IndexSet],
    /// Whether each initial ring is a retained alternative rather than a selected basis ring.
    pub(super) alternative: &'a [bool],
    /// The shared-bond system of each initial ring.
    pub(super) systems: &'a [usize],
    /// Whether each initial ring shares more than one bond with another ring of its system.
    pub(super) multi_bond_overlap: &'a [bool],
}

/// A derived entry: a bond set and the catalog positions of the rings that represent it.
pub(super) struct DerivedEntry {
    /// The symmetric difference of the representing rings.
    pub(super) bonds: IndexSet,
    /// The ascending catalog positions of the representing rings.
    pub(super) representation: Vec<usize>,
}

/// What derived generation produced.
pub(super) enum DerivedOutcome {
    /// Generation finished. `entries` are the new records in candidate-map order, and `candidates`
    /// counts the symmetric differences formed.
    Complete {
        entries: Vec<DerivedEntry>,
        candidates: usize,
    },
    /// Generation ran out of its candidate budget. No entry is kept.
    WorkLimit,
}

/// Generates the derived entries of a catalog, one shared-bond system after another.
///
/// `depth` is the requested depth, and `limit` is the most symmetric differences that may be
/// formed. A system's candidates are materialized after its generation, unless their bond set
/// already has a record: an initial ring or an entry of an earlier system. The entries leave here
/// without a system. The caller assigns each one the system of its lowest representation ID.
#[must_use]
pub(super) fn derive(input: &DerivedInput<'_>, depth: usize, limit: usize) -> DerivedOutcome {
    let members = members_of(input);
    // The systems that hold a selected ring, in ascending order. A system with no selected ring
    // has no pair, so skipping it changes nothing.
    let mut systems: Vec<usize> = members
        .iter()
        .filter(|member| !member.alternative)
        .map(|member| member.system)
        .collect();
    systems.sort_unstable();
    systems.dedup();
    let alternatives: Vec<&Member<'_>> =
        members.iter().filter(|member| member.alternative).collect();
    // The bond sets that already have a catalog record: the initial rings, then the entries.
    let mut recorded: BTreeSet<MapKey> = members
        .iter()
        .map(|member| MapKey(member.bonds.clone()))
        .collect();
    let mut entries = Vec::new();
    let mut budget = Budget { used: 0, limit };
    for system in systems {
        let basis: Vec<&Member<'_>> = members
            .iter()
            .filter(|member| !member.alternative && member.system == system)
            .collect();
        // A system with fewer than two selected rings has no pair to combine.
        if basis.len() < 2 {
            continue;
        }
        let Some(candidates) =
            system_candidates(input.prepared, depth, &mut budget, &basis, &alternatives)
        else {
            return DerivedOutcome::WorkLimit;
        };
        for (key, representation) in candidates {
            if recorded.insert(key.clone()) {
                entries.push(DerivedEntry {
                    bonds: key.0,
                    representation,
                });
            }
        }
    }
    DerivedOutcome::Complete {
        entries,
        candidates: budget.used,
    }
}

/// The candidate map of one shared-bond system, or `None` when the budget runs out first.
///
/// `basis` holds the system's selected rings and `alternatives` every retained alternative of the
/// catalog. Both are in ascending position order.
fn system_candidates<'a>(
    prepared: &Prepared,
    depth: usize,
    budget: &mut Budget,
    basis: &[&Member<'a>],
    alternatives: &[&Member<'a>],
) -> Option<CandidateMap> {
    let expanded = basis.len() > depth;
    let mut seeds: Vec<&Member<'a>> = basis.to_vec();
    if expanded {
        seeds.extend_from_slice(alternatives);
        seeds.sort_by_key(|member| member.position);
        seeds.dedup_by_key(|member| member.position);
    }
    let mut pool_atoms = IndexSet::new();
    for seed in &seeds {
        pool_atoms.union_with(seed.atoms);
    }
    let guard = seeds.iter().any(|seed| seed.multi_bond_overlap)
        || has_induced_degree_three(prepared, &pool_atoms);
    let max_level = depth.min(basis.len());
    let max_seed_atoms = seeds
        .iter()
        .map(|seed| seed.atoms.count())
        .max()
        .unwrap_or(0);

    let mut map = CandidateMap::new();
    let mut frontier: Vec<(IndexSet, Vec<usize>)> = Vec::new();
    for (offset, first) in seeds.iter().enumerate() {
        for second in seeds.iter().skip(offset + 1) {
            if !first.bonds.intersects(second.bonds) {
                continue;
            }
            if !budget.spend() {
                return None;
            }
            let xor = first.bonds.xor(second.bonds);
            if xor.is_empty() {
                continue;
            }
            // A pair of two selected basis rings is accepted without the test. Any other pair
            // must pass it while the guard is on.
            let basis_pair = !first.alternative && !second.alternative;
            if guard && !basis_pair && !is_simple_cycle(prepared, &xor) {
                continue;
            }
            let representation = vec![first.position, second.position];
            map.entry(MapKey(xor.clone()))
                .or_insert_with(|| representation.clone());
            frontier.push((xor, representation));
        }
    }

    for _ in 3..=max_level {
        let mut next: Vec<(IndexSet, Vec<usize>)> = Vec::new();
        for (candidate, representation) in &frontier {
            for extra in &seeds {
                if representation.contains(&extra.position) || !extra.bonds.intersects(candidate) {
                    continue;
                }
                if !budget.spend() {
                    return None;
                }
                let xor = candidate.xor(extra.bonds);
                if xor.is_empty() {
                    continue;
                }
                // With an expanded pool, a result no larger than the largest seed ring is
                // rejected when it equals a seed ring.
                if expanded
                    && xor.count() <= max_seed_atoms
                    && seeds.iter().any(|seed| *seed.bonds == xor)
                {
                    continue;
                }
                // The basis-pair bypass does not reach the later levels.
                if guard && !is_simple_cycle(prepared, &xor) {
                    continue;
                }
                let mut extended = representation.clone();
                let insert_at = extended.partition_point(|&position| position < extra.position);
                extended.insert(insert_at, extra.position);
                let key = MapKey(xor);
                // A stored representation survives unless the new one is strictly shorter.
                let keeps_stored = map
                    .get(&key)
                    .is_some_and(|stored| stored.len() <= extended.len());
                if !keeps_stored {
                    next.push((key.0.clone(), extended.clone()));
                    map.insert(key, extended);
                }
            }
        }
        frontier = next;
        if frontier.is_empty() {
            break;
        }
    }
    Some(map)
}

/// Whether `bonds` form exactly one closed simple cycle.
///
/// The walk starts at the lower end of the lowest selected bond. Every atom at the end of a
/// selected bond must carry exactly two selected bonds, and the walk is accepted only when it
/// closes after consuming every selected bond. An empty set, an open end, a branch and an early
/// return to the start are all rejected.
#[must_use]
fn is_simple_cycle(prepared: &Prepared, bonds: &IndexSet) -> bool {
    let Some(first) = bonds.lowest() else {
        return false;
    };
    let total = bonds.count();
    for bond in bonds.iter() {
        let Some(&(lower, higher)) = prepared.ends.get(bond) else {
            return false;
        };
        if selected_neighbours(prepared, lower, bonds).len() != 2
            || selected_neighbours(prepared, higher, bonds).len() != 2
        {
            return false;
        }
    }
    let Some(&(start, second_end)) = prepared.ends.get(first) else {
        return false;
    };
    let mut current = second_end;
    let mut previous = first;
    let mut consumed: usize = 1;
    while current != start {
        if consumed >= total {
            return false;
        }
        let neighbours = selected_neighbours(prepared, current, bonds);
        let Some(&(next_atom, next_bond)) = neighbours.iter().find(|&&(_, bond)| bond != previous)
        else {
            return false;
        };
        previous = next_bond;
        current = next_atom;
        consumed += 1;
    }
    consumed == total
}

/// The selected bonds at `atom` as `(neighbour, bond)` pairs, in ascending bond index. An atom past
/// the last atom has none.
fn selected_neighbours(prepared: &Prepared, atom: usize, bonds: &IndexSet) -> Vec<(usize, usize)> {
    let Some(entries) = prepared.incident.get(atom) else {
        return Vec::new();
    };
    entries
        .iter()
        .copied()
        .filter(|&(_, bond)| bonds.contains(bond))
        .collect()
}

/// Whether some atom of `atoms` has at least three neighbours that also lie in `atoms`. Every graph
/// bond counts, including a chord that no seed ring uses.
#[must_use]
fn has_induced_degree_three(prepared: &Prepared, atoms: &IndexSet) -> bool {
    atoms
        .iter()
        .any(|atom| prepared.degree_within(atom, atoms) >= 3)
}

/// One initial ring as the generation reads it.
struct Member<'a> {
    /// The ring ID, which is the catalog position.
    position: usize,
    bonds: &'a IndexSet,
    atoms: &'a IndexSet,
    alternative: bool,
    system: usize,
    multi_bond_overlap: bool,
}

/// The initial rings in position order. Zipping the input slices stops at the shortest one, so a
/// position without an entry in every slice is left out.
fn members_of<'a>(input: &DerivedInput<'a>) -> Vec<Member<'a>> {
    input
        .bonds
        .iter()
        .zip(input.atoms)
        .zip(input.alternative)
        .zip(input.systems)
        .zip(input.multi_bond_overlap)
        .enumerate()
        .map(
            |(position, ((((bonds, atoms), &alternative), &system), &multi_bond_overlap))| Member {
                position,
                bonds,
                atoms,
                alternative,
                system,
                multi_bond_overlap,
            },
        )
        .collect()
}

/// The symmetric differences that one derived generation may still form.
struct Budget {
    /// The symmetric differences formed so far.
    used: usize,
    /// The most symmetric differences that may be formed.
    limit: usize,
}

impl Budget {
    /// Spends one unit before a symmetric difference is formed. Returns `false`, and spends
    /// nothing, when the budget is already spent.
    fn spend(&mut self) -> bool {
        if self.used >= self.limit {
            return false;
        }
        self.used += 1;
        true
    }
}

/// A bond set in the order of the candidate map, [`IndexSet::map_cmp`]. Two keys are equal exactly
/// when their bond sets are.
#[derive(Clone, Eq, PartialEq)]
struct MapKey(IndexSet);

impl Ord for MapKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.map_cmp(&other.0)
    }
}

impl PartialOrd for MapKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The candidate map of one system: the representation that each bond set keeps, in map order.
type CandidateMap = BTreeMap<MapKey, Vec<usize>>;
