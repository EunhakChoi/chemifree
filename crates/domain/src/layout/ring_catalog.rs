//! A bounded ring catalog for layout. Per connected component it holds a selected cycle basis
//! (profile 0), the initial catalog with retained equal-length alternatives (profile 1) and
//! derived symmetric-difference combinations (profile 4). It is a producer's output: it is not a
//! smallest set of smallest rings, not every simple cycle and not a complete cycle enumeration.
//!
//! A ring's ID is its catalog position. Initial rings are ordered by atom count, then by their
//! ascending bond identifiers (the first differing member decides; a proper prefix sorts first).
//! Ties follow this catalog order, so renumbering atoms or bonds can change ring IDs and, where a
//! producer breaks a tie by identifier, which of two equal-length rings is selected. This is an
//! identifier-tie exception to the layout's renumbering invariance. The same input always gives
//! the same catalog. Work is bounded by explicit counts in [`CatalogOptions`], never by a clock.

mod assemble;
mod bits;
mod classifier;
mod derived;
mod high_rank;
mod low_rank;
mod prepare;
pub(super) mod shared;
mod sort;
mod topology;

use std::fmt;

use super::MAX_LAYOUT_ATOMS;
use crate::document::{AtomId, BondId, MAX_BONDS};
use crate::graph::MoleculeGraph;

/// A component of at most this cycle rank uses the low-rank producer. A larger component uses the
/// high-rank producer.
pub const LOW_RANK_MAX_RANK: usize = 9;
/// A selected basis ring of at least this many atoms is eligible for the large-ring refinement.
pub const LARGE_RING_MIN_ATOMS: usize = 12;
/// The count of neighbouring basis rings at which the large-ring refinement also removes the
/// same-bond-count alternatives of the system that intersect the candidate.
pub const LARGE_RING_NEIGHBOURS: usize = 6;
/// The number of seed rings a derived entry may combine. The pair stage combines two seeds at a
/// time, and this depth bounds the levels after it. Seeds come from a pool: the selected basis
/// rings of a shared-bond system, plus, when that system has more selected basis rings than this
/// depth, every retained alternative of the catalog, each counting as one seed. It bounds members,
/// not ring size, path distance or the number of returned rings.
pub const DERIVED_DEPTH: usize = 3;
/// The most subsets the low-rank refinement examines per component, one comparison per examined
/// subset. When the refinement would examine a subset beyond this count, it stops, keeps the
/// current basis and reports [`Refinement::Tripped`]. This is Chemifree policy: REA states no
/// trip outcome.
pub const MAX_REFINEMENT_COMPARISONS: usize = 100_000;
/// Path states the high-rank producer may create per component. Past it the catalog is refused
/// with [`CatalogError::WorkLimit`].
pub const MAX_HIGH_RANK_PATHS: usize = 100_000;
/// Symmetric differences the derived generation may form. Past it no derived entry is kept and
/// [`RingCatalog::derived`] reports [`Derived::WorkLimit`].
pub const MAX_DERIVED_CANDIDATES: usize = 100_000;

/// The current catalog position of a ring. It is not an atom ID, a chemical locant or a persistent
/// identifier; the module documentation states the identifier-tie exception.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RingId(usize);

impl RingId {
    /// The catalog position, the index of the ring in [`RingCatalog::rings`].
    pub const fn index(self) -> usize {
        self.0
    }

    /// The ID of the ring at catalog position `index`.
    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }
}

/// The ID of a shared-bond ring system. Systems are numbered in the order of their lowest ring ID.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RingSystemId(usize);

impl RingSystemId {
    /// The position of the system in the catalog's system order.
    pub const fn index(self) -> usize {
        self.0
    }

    /// The ID of the system at position `index`.
    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }
}

/// How a ring entered the catalog.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RingKind {
    /// A member of the selected cycle basis.
    Basis,
    /// An equal-length ring retained beside its basis representation.
    Alternative,
    /// A symmetric-difference combination of seed rings, materialized after the initial catalog.
    /// Its seeds come from the basis rings of the shared-bond system that generated it, and also
    /// from the retained alternatives when that system has more selected basis rings than
    /// [`DERIVED_DEPTH`].
    Derived,
}

/// One ring of the catalog.
///
/// A derived entry may hold a non-simple bond set, such as a bypass of two basis rings (REA), so
/// its bonds need not form one simple cycle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ring {
    /// The atoms of the ring in ascending ID order.
    pub atoms: Vec<AtomId>,
    /// The bonds of the ring in ascending ID order.
    pub bonds: Vec<BondId>,
    pub kind: RingKind,
    /// The ascending IDs of the rings that represent this ring. A basis ring represents itself,
    /// and an alternative is represented by the basis rings whose bond sets XOR to its bond set.
    /// A derived entry is represented by the seed rings it combines, drawn from the pool of the
    /// shared-bond system that generated it: that system's selected basis rings and, when it has
    /// more selected basis rings than [`DERIVED_DEPTH`], every retained alternative of the catalog.
    /// An alternative among them is named as itself, not as its basis rings.
    pub representation: Vec<RingId>,
    /// The shared-bond system of the ring. A derived entry takes the system of its lowest
    /// representation ID.
    pub system: RingSystemId,
}

/// A query profile: the rings of the catalog that a query considers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Profile {
    /// Profile 0: the selected cycle basis.
    Basis,
    /// Profile 1: the initial catalog, which holds the basis and the retained alternatives.
    Initial,
    /// Profile 2: the retained equal-length alternatives.
    Alternatives,
    /// Profile 3: the materialized derived entries.
    Derived,
    /// Profile 4: the initial catalog together with the derived entries.
    WithDerived,
}

impl Profile {
    /// The profile with this REA profile number. Any number other than 1 to 4 selects the basis,
    /// including 0 and any unrecognized number.
    pub const fn from_number(number: u32) -> Self {
        match number {
            1 => Self::Initial,
            2 => Self::Alternatives,
            3 => Self::Derived,
            4 => Self::WithDerived,
            _ => Self::Basis,
        }
    }

    /// The REA profile number of this profile.
    pub const fn number(self) -> u32 {
        match self {
            Self::Basis => 0,
            Self::Initial => 1,
            Self::Alternatives => 2,
            Self::Derived => 3,
            Self::WithDerived => 4,
        }
    }
}

/// The producer that built a component.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Strategy {
    /// The low-rank producer: a fundamental cycle basis, refined by ordered subset combination.
    LowRank,
    /// The high-rank path-frontier producer.
    HighRank,
}

/// What the low-rank refinement did for a component.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refinement {
    /// No refinement ran: the component holds one cycle, or the high-rank producer built it.
    NotRun,
    /// The refinement examined `comparisons` subsets and finished.
    Complete { comparisons: usize },
    /// The comparison guard tripped after `comparisons` subsets. The component keeps its current
    /// basis, and its alternatives are not materialized.
    Tripped { comparisons: usize },
}

/// A connected component of the graph that holds at least one cycle. Components are listed in
/// ascending order of their lowest atom ID.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Component {
    /// The atoms of the component in ascending ID order, including atoms of dangling chains.
    pub atoms: Vec<AtomId>,
    /// The cycle rank of the component: its bond count minus its atom count plus one.
    pub rank: usize,
    pub strategy: Strategy,
    pub refinement: Refinement,
    /// The high-rank path states the component created. It is zero for the low-rank producer.
    pub paths: usize,
}

/// The auxiliary relation of the large-ring refinement for one eligible basis ring, recorded as
/// data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LargeRingRelation {
    /// The eligible basis ring that the relation belongs to.
    pub ring: RingId,
    /// The other basis rings that share at least two bonds with it, in ascending ID order.
    pub neighbours: Vec<RingId>,
    /// The bonds of the ring that no neighbour's bond set covers, in ascending ID order.
    pub remainder: Vec<BondId>,
}

/// Whether derived generation finished.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Derived {
    /// Generation finished after forming `candidates` symmetric differences.
    Complete { candidates: usize },
    /// Generation stopped at the candidate limit `limit`. No derived entry is kept, and profiles 0
    /// and 1 stay valid.
    WorkLimit { limit: usize },
}

/// The work limits and producer choice of one catalog build. [`CatalogOptions::default`] uses the
/// `MAX_` constants of this module.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CatalogOptions {
    /// The most subsets the low-rank refinement examines per component.
    pub refinement_comparisons: usize,
    /// The most path states the high-rank producer creates per component.
    pub high_rank_paths: usize,
    /// The most symmetric differences the derived generation forms.
    pub derived_candidates: usize,
    /// Forces the high-rank producer on every component, whatever its rank. Forcing it on a
    /// smaller component tests that producer; automatic selection is by rank. The low-rank
    /// producer cannot be forced, because its subset mask needs a rank of at most
    /// [`LOW_RANK_MAX_RANK`].
    pub force_high_rank: bool,
}

impl Default for CatalogOptions {
    fn default() -> Self {
        Self {
            refinement_comparisons: MAX_REFINEMENT_COMPARISONS,
            high_rank_paths: MAX_HIGH_RANK_PATHS,
            derived_candidates: MAX_DERIVED_CANDIDATES,
            force_high_rank: false,
        }
    }
}

/// Why a catalog is refused. Each variant has a stable [`CatalogError::code`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CatalogError {
    /// A bond names an atom the graph does not hold, an identifier repeats, a bond joins an atom
    /// to itself, or two bonds join the same atoms.
    InvalidGraph,
    /// The graph holds `atoms` atoms and `bonds` bonds, more than the layout limits allow.
    TooLarge { atoms: usize, bonds: usize },
    /// The high-rank producer met a region it does not support, or ended below the component rank.
    Unsupported,
    /// The high-rank producer used its `limit` path states.
    WorkLimit { limit: usize },
}

impl CatalogError {
    /// The stable code of this refusal: `resource_limit` for size, `search_limit` for work.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::InvalidGraph => "invalid_graph",
            Self::TooLarge { .. } => "resource_limit",
            Self::Unsupported => "unsupported",
            Self::WorkLimit { .. } => "search_limit",
        }
    }
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: ", self.code())?;
        match self {
            Self::InvalidGraph => formatter.write_str(
                "a bond names an atom the graph does not hold, an identifier repeats, a bond joins \
                 an atom to itself or two bonds join the same atoms",
            ),
            Self::TooLarge { atoms, bonds } => write!(
                formatter,
                "{atoms} atoms and {bonds} bonds exceed the catalog limits of {MAX_LAYOUT_ATOMS} \
                 atoms and {MAX_BONDS} bonds"
            ),
            Self::Unsupported => formatter.write_str(
                "the high-rank producer met a region it does not support or ended below the \
                 component rank",
            ),
            Self::WorkLimit { limit } => write!(
                formatter,
                "the high-rank producer used its {limit} path states"
            ),
        }
    }
}

impl std::error::Error for CatalogError {}

/// A bounded ring catalog. A producer builds it from a graph, and the queries read it.
///
/// The fields are private, so a catalog holds only what a producer built: profile 1 is the first
/// `initial` records, and every representation refers to records of the same catalog.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RingCatalog {
    rings: Vec<Ring>,
    initial: usize,
    components: Vec<Component>,
    large_ring_relations: Vec<LargeRingRelation>,
    derived: Derived,
    attempted_depth: usize,
}

impl RingCatalog {
    /// Builds a catalog from a producer's records. The first `initial` records form the initial
    /// catalog; a larger count is clamped to the number of records.
    pub(crate) fn new(
        rings: Vec<Ring>,
        initial: usize,
        components: Vec<Component>,
        large_ring_relations: Vec<LargeRingRelation>,
        derived: Derived,
    ) -> Self {
        let initial = initial.min(rings.len());
        Self {
            rings,
            initial,
            components,
            large_ring_relations,
            derived,
            attempted_depth: DERIVED_DEPTH,
        }
    }

    /// Every ring of the catalog, in ascending ring ID order.
    pub fn rings(&self) -> &[Ring] {
        &self.rings
    }

    /// The ring with this ID, or `None` when the ID is not a catalog position.
    pub fn ring(&self, id: RingId) -> Option<&Ring> {
        self.rings.get(id.index())
    }

    /// The number of rings in the initial catalog. Profile 1 holds the IDs `0..initial_len()`.
    pub const fn initial_len(&self) -> usize {
        self.initial
    }

    /// The IDs of the rings that a profile selects, in ascending order.
    pub fn profile(&self, profile: Profile) -> Vec<RingId> {
        self.selected(profile).map(|(id, _)| id).collect()
    }

    /// The IDs of the rings that a profile selects and whose atoms include `atom`, in ascending
    /// order.
    pub fn rings_with_atom(&self, profile: Profile, atom: AtomId) -> Vec<RingId> {
        self.selected(profile)
            .filter(|(_, ring)| ring.atoms.binary_search(&atom).is_ok())
            .map(|(id, _)| id)
            .collect()
    }

    /// The IDs of the rings that a profile selects and whose bonds include `bond`, in ascending
    /// order.
    pub fn rings_with_bond(&self, profile: Profile, bond: BondId) -> Vec<RingId> {
        self.selected(profile)
            .filter(|(_, ring)| ring.bonds.binary_search(&bond).is_ok())
            .map(|(id, _)| id)
            .collect()
    }

    /// The connected components that hold a cycle, in ascending order of their lowest atom ID.
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// The large-ring refinement relations that the producer recorded.
    pub fn large_ring_relations(&self) -> &[LargeRingRelation] {
        &self.large_ring_relations
    }

    /// Whether derived generation finished or stopped at its candidate limit.
    pub const fn derived(&self) -> Derived {
        self.derived
    }

    /// The derived depth that the build attempted. It is recorded even when derived generation
    /// stopped at its candidate limit.
    pub const fn attempted_depth(&self) -> usize {
        self.attempted_depth
    }

    /// The rings that a profile selects, with their IDs, in ascending ring ID order.
    fn selected(&self, profile: Profile) -> impl Iterator<Item = (RingId, &Ring)> + '_ {
        self.rings
            .iter()
            .enumerate()
            .filter_map(move |(index, ring)| {
                let included = match profile {
                    Profile::Basis => index < self.initial && ring.kind == RingKind::Basis,
                    Profile::Initial => index < self.initial,
                    Profile::Alternatives => {
                        index < self.initial && ring.kind == RingKind::Alternative
                    }
                    Profile::Derived => index >= self.initial,
                    Profile::WithDerived => true,
                };
                included.then_some((RingId::new(index), ring))
            })
    }
}

/// The ring catalog of `graph` with the default limits. See [`ring_catalog_with`].
///
/// # Errors
///
/// Returns a [`CatalogError`] whose [`CatalogError::code`] is `invalid_graph`, `resource_limit`,
/// `unsupported` or `search_limit`.
pub fn ring_catalog(graph: &MoleculeGraph) -> Result<RingCatalog, CatalogError> {
    ring_catalog_with(graph, &CatalogOptions::default())
}

/// The ring catalog of `graph` under `options`.
///
/// # Errors
///
/// Returns a [`CatalogError`] whose [`CatalogError::code`] is `invalid_graph` for a graph the
/// catalog cannot read, `resource_limit` for a graph beyond the layout limits, `unsupported` for a
/// high-rank region the producer does not support, and `search_limit` when the high-rank producer
/// exceeds `options.high_rank_paths`.
pub fn ring_catalog_with(
    graph: &MoleculeGraph,
    options: &CatalogOptions,
) -> Result<RingCatalog, CatalogError> {
    assemble::build(graph, options)
}
