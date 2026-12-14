//! The high-rank path-frontier producer of the ring catalog. It builds a component whose cycle rank
//! exceeds `LOW_RANK_MAX_RANK`, and any component when the high-rank producer is forced.
//!
//! [`topology::start`] prepares the working topology and the seed junctions. Each wave then
//! lengthens every live path by one bond and runs two endpoint-contact passes and two
//! common-last-bond passes. A contact pass compares sorted path states pairwise, emits union
//! candidates for some pairs and marks states for deferred removal. Every emitted candidate is
//! classified, and an accepted one applies the topology feedback at once, which retires the path
//! states that meet the chain it removes.
//!
//! The deterministic calculation has no frontier-size or clock stop, so it runs until the selected
//! cycles reach the component rank or the frontier empties. REA's 800-frontier and timer stop is
//! not implemented. A path never repeats a bond and each wave adds one to every surviving path, so
//! the waves end. [`CatalogError::WorkLimit`] bounds the path states of one component.
//!
//! Dense indices follow identifier order, so every ascending scan here is an ascending identifier
//! scan. Compaction is not a stable filter, and the permutation it leaves in the frontier decides
//! the order of equal keys in later sorts, so the exact compaction and sort are part of the output.

use super::CatalogError;
use super::bits::IndexSet;
use super::classifier::{Classifier, Record};
use super::prepare::{Prepared, PreparedComponent};
use super::sort;
use super::topology::{self, Start, Topology};

/// The records and the path-state count of one high-rank component.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct HighRank {
    /// The component's records after the final alternative cleanup, in catalog order.
    pub(super) records: Vec<Record>,
    /// The path states the component created, seeds included.
    pub(super) paths: usize,
}

/// One path of the frontier, from an origin junction to its current endpoint.
#[derive(Clone)]
struct PathState {
    /// The junction at which the path starts.
    origin: usize,
    /// The atom before the endpoint. The next step may not return to it.
    predecessor: usize,
    /// The atom the path currently ends at.
    endpoint: usize,
    /// The bond at the origin.
    first: usize,
    /// The bond at the endpoint.
    last: usize,
    /// The bonds of the path, as dense bond indices.
    bonds: IndexSet,
    /// The atoms of the path, as dense atom indices.
    atoms: IndexSet,
}

/// The state of one high-rank build. A null frontier slot is a path that a contact pass or the
/// feedback rule retired. The frontier is compacted after every operation, so a null slot never
/// survives into the next operation.
struct Search<'prepared> {
    prepared: &'prepared Prepared,
    topology: Topology,
    classifier: Classifier,
    frontier: Vec<Option<PathState>>,
    /// The path states created so far, seeds included.
    created: usize,
    /// The most path states the component may create.
    path_limit: usize,
}

/// Builds the high-rank records of `component`, one cyclic component of `prepared`.
///
/// The preaccepted cycles and the remainder of the topology enter the classifier first. Then waves
/// run until the selected cycles reach the component rank. `path_limit` bounds the path states the
/// build may create.
///
/// # Errors
///
/// Returns [`CatalogError::Unsupported`] when the topology refuses a region, or when the frontier
/// empties before the selected cycles reach the component rank. Returns
/// [`CatalogError::WorkLimit`] when the build would create more than `path_limit` path states.
pub(super) fn high_rank(
    prepared: &Prepared,
    component: &PreparedComponent,
    path_limit: usize,
) -> Result<HighRank, CatalogError> {
    let Start {
        topology,
        preaccepted,
        seeds,
        remainder,
    } = topology::start(prepared, component)?;
    let mut classifier = Classifier::new();
    for bonds in preaccepted {
        classifier.insert_selected(bonds);
    }
    if let Some(bonds) = remainder {
        classifier.insert_selected(bonds);
    }
    let mut search = Search {
        prepared,
        topology,
        classifier,
        frontier: Vec::new(),
        created: 0,
        path_limit,
    };
    search.seed(&seeds)?;
    let target = component.rank;
    while search.classifier.selected_count() < target {
        // Every operation leaves the frontier compacted, so an empty vector is the only empty
        // frontier.
        if search.frontier.is_empty() {
            return Err(CatalogError::Unsupported);
        }
        search.expand()?;
        search.endpoint_pass(true);
        search.endpoint_pass(false);
        search.last_bond_pass(true);
        search.last_bond_pass(false);
    }
    Ok(HighRank {
        records: search.classifier.finish(),
        paths: search.created,
    })
}

impl Search<'_> {
    /// Adds the one-bond paths of the seed junctions, in seed order and then in stored incidence
    /// order. A neighbour counts only when it is a working atom.
    fn seed(&mut self, seeds: &[usize]) -> Result<(), CatalogError> {
        let prepared = self.prepared;
        for &seed in seeds {
            for &(neighbour, bond) in neighbours(prepared, seed) {
                if !self.topology.w.contains(neighbour) {
                    continue;
                }
                self.push(PathState {
                    origin: seed,
                    predecessor: seed,
                    endpoint: neighbour,
                    first: bond,
                    last: bond,
                    bonds: IndexSet::from_indices([bond]),
                    atoms: IndexSet::from_indices([seed, neighbour]),
                })?;
            }
        }
        Ok(())
    }

    /// Appends a path state to the frontier. Each creation counts against the path limit, and the
    /// build refuses the state when the count already equals the limit.
    fn push(&mut self, state: PathState) -> Result<(), CatalogError> {
        if self.created == self.path_limit {
            return Err(CatalogError::WorkLimit {
                limit: self.path_limit,
            });
        }
        self.created += 1;
        self.frontier.push(Some(state));
        Ok(())
    }

    /// Extends every path that is live at the start of the wave by one bond. A neighbour extends a
    /// path when it is a working atom other than the predecessor, and when none of its incident
    /// bonds is already on the path. The extended paths replace the old ones, and the frontier is
    /// compacted afterwards.
    fn expand(&mut self) -> Result<(), CatalogError> {
        let prepared = self.prepared;
        let live = self.frontier.len();
        for slot in 0..live {
            let Some(state) = self.frontier.get_mut(slot).and_then(Option::take) else {
                continue;
            };
            for &(neighbour, bond) in neighbours(prepared, state.endpoint) {
                if neighbour == state.predecessor || !self.topology.w.contains(neighbour) {
                    continue;
                }
                let touches_path = neighbours(prepared, neighbour)
                    .iter()
                    .any(|&(_, incident)| state.bonds.contains(incident));
                if touches_path {
                    continue;
                }
                let mut bonds = state.bonds.clone();
                bonds.insert(bond);
                let mut atoms = state.atoms.clone();
                atoms.insert(neighbour);
                self.push(PathState {
                    origin: state.origin,
                    predecessor: state.endpoint,
                    endpoint: neighbour,
                    first: state.first,
                    last: bond,
                    bonds,
                    atoms,
                })?;
            }
        }
        self.compact();
        Ok(())
    }

    /// Moves the last live state into the first null slot, repeatedly, after trimming the trailing
    /// null slots. This is not a stable filter, and the order it leaves decides later sorts.
    fn compact(&mut self) {
        loop {
            while matches!(self.frontier.last(), Some(None)) {
                self.frontier.pop();
            }
            let Some(hole) = self.frontier.iter().position(Option::is_none) else {
                return;
            };
            // The trimmed frontier ends in a live state that lies after the hole, so the hole stays
            // in range after the pop.
            let moved = self.frontier.pop().flatten();
            if let Some(slot) = self.frontier.get_mut(hole) {
                *slot = moved;
            }
        }
    }

    /// Sorts the frontier by `key` and keeps the resulting order. The sort orders the slot indices
    /// by the key of the state in each slot, and the frontier is rebuilt in that order, so the
    /// permutation of equal keys carries into later sorts. The frontier is compacted before every
    /// sort, so no null slot is present.
    fn sort_frontier(&mut self, key: impl Fn(&PathState) -> (usize, usize)) {
        let mut previous = std::mem::take(&mut self.frontier);
        let mut order: Vec<usize> = (0..previous.len()).collect();
        sort::exact_sort(&mut order, |slot| {
            previous.get(slot).and_then(Option::as_ref).map(&key)
        });
        self.frontier = order
            .into_iter()
            .map(|slot| previous.get_mut(slot).and_then(Option::take))
            .collect();
    }

    /// The endpoint-contact pass. Paths are sorted by `(endpoint, origin)` when `by_origin` holds,
    /// and by `(endpoint, first)` otherwise. The first pass compares paths with equal origins. The
    /// second compares paths with equal first bonds and different origins, skipping equal origins.
    /// A pair that enters the origin and first-bond decision marks both paths when the common
    /// endpoint is not a junction, whether or not it emits a candidate.
    fn endpoint_pass(&mut self, by_origin: bool) {
        if by_origin {
            self.sort_frontier(|state| (state.endpoint, state.origin));
        } else {
            self.sort_frontier(|state| (state.endpoint, state.first));
        }
        let slots = self.frontier.len();
        let mut marked = vec![false; slots];
        for i in 0..slots {
            for k in i + 1..slots {
                // A slot retired by feedback during this pass is skipped, and it does not end the
                // group for later slots.
                let Some(p) = self.frontier.get(i).and_then(Option::as_ref) else {
                    break;
                };
                let Some(q) = self.frontier.get(k).and_then(Option::as_ref) else {
                    continue;
                };
                if q.endpoint != p.endpoint {
                    break;
                }
                if by_origin && q.origin != p.origin {
                    break;
                }
                if !by_origin {
                    if q.first != p.first {
                        break;
                    }
                    if q.origin == p.origin {
                        continue;
                    }
                }
                if p.last == q.last {
                    continue;
                }
                let shared_bonds = p.bonds.intersection_count(&q.bonds);
                let shared_atoms = p.atoms.intersection_count(&q.atoms);
                let junction_free = !self.topology.j.contains(p.endpoint);
                let (emit, mark) = if p.origin == q.origin && p.first != q.first {
                    (shared_bonds == 0 && shared_atoms == 2, junction_free)
                } else if p.first == q.first && p.origin != q.origin {
                    (shared_bonds == 1 && shared_atoms == 3, junction_free)
                } else {
                    (false, junction_free)
                };
                if mark {
                    marked[i] = true;
                    marked[k] = true;
                }
                if emit {
                    let candidate = union_of(&p.bonds, &q.bonds);
                    self.accept(candidate);
                }
            }
        }
        self.retire(&marked);
    }

    /// The common-last-bond pass. Paths are sorted by `(last, origin)` when `by_origin` holds, and
    /// by `(last, first)` otherwise. The first pass compares paths with equal origins. The second
    /// compares paths with equal first bonds and different origins, skipping equal origins. A pair
    /// marks both paths unless its origins and first bonds are both equal, whether or not it emits.
    /// No junction test applies, unlike the endpoint pass.
    fn last_bond_pass(&mut self, by_origin: bool) {
        if by_origin {
            self.sort_frontier(|state| (state.last, state.origin));
        } else {
            self.sort_frontier(|state| (state.last, state.first));
        }
        let slots = self.frontier.len();
        let mut marked = vec![false; slots];
        for i in 0..slots {
            for k in i + 1..slots {
                let Some(p) = self.frontier.get(i).and_then(Option::as_ref) else {
                    break;
                };
                let Some(q) = self.frontier.get(k).and_then(Option::as_ref) else {
                    continue;
                };
                if q.last != p.last {
                    break;
                }
                if by_origin && q.origin != p.origin {
                    break;
                }
                if !by_origin {
                    if q.first != p.first {
                        break;
                    }
                    if q.origin == p.origin {
                        continue;
                    }
                }
                if q.endpoint == p.endpoint {
                    continue;
                }
                let shared_bonds = p.bonds.intersection_count(&q.bonds);
                let shared_atoms = p.atoms.intersection_count(&q.atoms);
                let (emit, mark) = if p.origin == q.origin && p.first != q.first {
                    (shared_bonds == 1 && shared_atoms == 3, true)
                } else if p.first == q.first && p.origin != q.origin {
                    (false, true)
                } else {
                    (false, false)
                };
                if mark {
                    marked[i] = true;
                    marked[k] = true;
                }
                if emit {
                    let candidate = union_of(&p.bonds, &q.bonds);
                    self.accept(candidate);
                }
            }
        }
        self.retire(&marked);
    }

    /// Retires the marked slots at the end of a pass, then compacts the frontier.
    fn retire(&mut self, marked: &[bool]) {
        for (slot, &retired) in self.frontier.iter_mut().zip(marked) {
            if retired {
                *slot = None;
            }
        }
        self.compact();
    }

    /// Classifies an emitted candidate. When the classifier accepts it, which includes a retained
    /// alternative, the feedback rule applies at once and retires every path state that meets the
    /// chain it removes. The removal is not deferred to the end of the pass.
    fn accept(&mut self, bonds: IndexSet) {
        let prepared = self.prepared;
        let atoms = prepared.atoms_of(&bonds);
        let count = bonds.count();
        if !self.classifier.classify(bonds).accepted() {
            return;
        }
        let Some(chain) = self.topology.feedback(prepared, &atoms, count) else {
            return;
        };
        for slot in &mut self.frontier {
            if slot
                .as_ref()
                .is_some_and(|state| state.atoms.intersects(&chain))
            {
                *slot = None;
            }
        }
    }
}

/// The `(neighbour, bond)` entries of `atom` in stored order. An atom outside the graph has none.
#[must_use]
fn neighbours(prepared: &Prepared, atom: usize) -> &[(usize, usize)] {
    prepared.incident.get(atom).map_or(&[], Vec::as_slice)
}

/// The union of two bond sets.
#[must_use]
fn union_of(left: &IndexSet, right: &IndexSet) -> IndexSet {
    let mut union = left.clone();
    union.union_with(right);
    union
}
