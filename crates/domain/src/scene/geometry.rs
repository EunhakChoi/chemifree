//! Geometry objects (P37 S2a1): points, lines, planes and normals derived live from atom
//! placements and other geometry objects. A geometry object stores only its kind, its ordered
//! basis, its value and its colour; its positions are never stored. Geometry has no chemical
//! meaning and is drawn since P37 S2a2.

pub(crate) mod math;

use std::collections::BTreeSet;

use super::{ObjectRef, ReferenceTarget, valid_canonical_color};
use crate::document::{AtomRef, EditError, ObjectId, PositionKey};

/// The most basis entries a centroid, line or plane may name.
pub const MAX_GEOMETRY_BASIS: usize = 64;
/// The deepest chain of geometry objects built on one another. An object that rests only on
/// atoms has depth 1.
pub const MAX_GEOMETRY_DEPTH: usize = 8;
/// The largest absolute distance, in angstrom, that a point_at_distance object may name.
pub const MAX_GEOMETRY_DISTANCE: f64 = 10_000.0;
/// The largest absolute fraction that a point_at_fraction object may name. Points beyond B are
/// allowed.
pub const MAX_GEOMETRY_FRACTION: f64 = 100.0;
/// Points closer than this (pt in 2D, angstrom in 3D) coincide.
pub const GEOMETRY_TOLERANCE: f64 = 1e-6;
/// One document bond length is this many angstrom (2D point_at_distance without 3D ends).
pub const ANGSTROM_PER_BOND_LENGTH: f64 = 1.523;
/// The model identifier of geometry and measurement evaluations (chemifree-geometry-2 adds
/// measurements, P37 S3a).
pub const GEOMETRY_MODEL_ID: &str = "chemifree-geometry-2";

/// What a geometry object computes. The kind is fixed at creation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GeometryKind {
    /// The mean of its point bases.
    Centroid,
    /// The point `value` angstrom from its first point basis, in the direction of its second.
    PointAtDistance,
    /// The point a fraction `value` of the way from its first point basis to its second.
    PointAtFraction,
    /// The total least-squares line through its point bases.
    Line,
    /// The least-squares plane through its point bases.
    Plane,
    /// The foot of the perpendicular from its point basis onto its plane, with the plane's unit
    /// normal.
    Normal,
}

impl GeometryKind {
    /// The kind's name in the contract.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Centroid => "centroid",
            Self::PointAtDistance => "point_at_distance",
            Self::PointAtFraction => "point_at_fraction",
            Self::Line => "line",
            Self::Plane => "plane",
            Self::Normal => "normal",
        }
    }

    /// Whether the kind is a point: a centroid, or a point at a distance or a fraction.
    pub const fn is_point(self) -> bool {
        matches!(
            self,
            Self::Centroid | Self::PointAtDistance | Self::PointAtFraction
        )
    }

    /// The fewest basis entries the kind accepts.
    pub const fn min_basis(self) -> usize {
        match self {
            Self::Plane => 3,
            Self::Centroid
            | Self::PointAtDistance
            | Self::PointAtFraction
            | Self::Line
            | Self::Normal => 2,
        }
    }

    /// The most basis entries the kind accepts.
    pub const fn max_basis(self) -> usize {
        match self {
            Self::Centroid | Self::Line | Self::Plane => MAX_GEOMETRY_BASIS,
            Self::PointAtDistance | Self::PointAtFraction | Self::Normal => 2,
        }
    }
}

/// One stored entry of a geometry object's basis: an atom placement or an existing geometry
/// object. Entries are immutable and keep their order.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum GeometryBasis {
    /// One atom in one molecule scene instance.
    Atom(PositionKey),
    /// A geometry object: a point as a point basis, or the plane of a normal. Lines are not a
    /// basis.
    Object(ObjectId),
}

impl GeometryBasis {
    /// The reference target that this entry names.
    pub const fn target(self) -> ReferenceTarget {
        match self {
            Self::Atom(key) => ReferenceTarget::Atom(key.atom),
            Self::Object(id) => ReferenceTarget::Object(id),
        }
    }
}

/// A basis entry as a command names it. The instance is an id; the atom or the object may be a
/// `$N` reference to an atom or an object created earlier in the same transaction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GeometryBasisRef {
    /// One atom in the molecule scene instance `instance`.
    Atom { instance: ObjectId, atom: AtomRef },
    /// A geometry object, or the plane of a normal.
    Object(ObjectRef),
}

/// A geometry object's stored state. Its positions are derived live and never stored.
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    /// The kind. Fixed at creation.
    pub geometry: GeometryKind,
    /// The ordered basis. Fixed at creation.
    pub basis: Vec<GeometryBasis>,
    /// The angstrom distance of a point_at_distance object, or the fraction of a
    /// point_at_fraction object. Absent for every other kind.
    pub value: Option<f64>,
    /// Canonical opaque `#RRGGBB` with uppercase hex digits, or `None` for the default colour.
    pub color: Option<String>,
}

impl Geometry {
    /// Checks the arity, the distinct basis entries, the value and the colour of a geometry
    /// object as it is stored or as a command proposes it. The scene checks that each basis
    /// entry exists with the right role, and the depth.
    ///
    /// # Errors
    /// Returns `GeometryInvalid` when one of those checks fails.
    pub fn validate(&self) -> Result<(), EditError> {
        let count = self.basis.len();
        if count < self.geometry.min_basis() || count > self.geometry.max_basis() {
            return Err(EditError::GeometryInvalid);
        }
        let distinct: BTreeSet<GeometryBasis> = self.basis.iter().copied().collect();
        if distinct.len() != count {
            return Err(EditError::GeometryInvalid);
        }
        if self.geometry == GeometryKind::Normal
            && !matches!(self.basis.get(1), Some(GeometryBasis::Object(_)))
        {
            return Err(EditError::GeometryInvalid);
        }
        let value_ok = match (self.geometry, self.value) {
            (GeometryKind::PointAtDistance, Some(distance)) => {
                distance.is_finite() && distance.abs() <= MAX_GEOMETRY_DISTANCE
            }
            (GeometryKind::PointAtFraction, Some(fraction)) => {
                fraction.is_finite() && fraction.abs() <= MAX_GEOMETRY_FRACTION
            }
            (GeometryKind::PointAtDistance | GeometryKind::PointAtFraction, None) => false,
            (
                GeometryKind::Centroid
                | GeometryKind::Line
                | GeometryKind::Plane
                | GeometryKind::Normal,
                value,
            ) => value.is_none(),
        };
        if !value_ok {
            return Err(EditError::GeometryInvalid);
        }
        if self
            .color
            .as_deref()
            .is_some_and(|color| !valid_canonical_color(color))
        {
            return Err(EditError::GeometryInvalid);
        }
        Ok(())
    }
}

/// The state of a geometry object's evaluation in one space. Only `Ok` carries a value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GeometryState {
    /// The object has a value in this space.
    Ok,
    /// The points that define the object coincide within [`GEOMETRY_TOLERANCE`], so it has no
    /// value in this space.
    CoincidentPoints,
    /// The points of a plane are collinear, so no plane is defined.
    CollinearPoints,
    /// A 3D evaluation needs stored coordinates for every atom in the basis.
    Needs3d,
    /// The atoms in the basis lie in more than one molecule scene instance.
    MixedInstances,
    /// The space does not apply to the kind: a plane and a normal have no 2D value.
    NotApplicable,
    /// A basis object has no value in this space.
    BasisDegenerate,
}

impl GeometryState {
    /// The stable machine-readable code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::CoincidentPoints => "coincident_points",
            Self::CollinearPoints => "collinear_points",
            Self::Needs3d => "needs_3d",
            Self::MixedInstances => "mixed_instances",
            Self::NotApplicable => "not_applicable",
            Self::BasisDegenerate => "basis_degenerate",
        }
    }
}

/// A derived value. 2D values are in points with `z` 0; 3D values are in angstrom in the stored
/// frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GeometryValue {
    /// A point.
    Point([f64; 3]),
    /// A line through `origin` along the unit `direction`.
    Line {
        origin: [f64; 3],
        direction: [f64; 3],
    },
    /// A plane through `origin` with the unit `normal`.
    Plane { origin: [f64; 3], normal: [f64; 3] },
    /// The foot `origin` of the perpendicular from a point onto a plane, with the plane's unit
    /// normal as `direction`.
    Normal {
        origin: [f64; 3],
        direction: [f64; 3],
    },
}

/// One space's evaluation of a geometry object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpaceEvaluation {
    /// The state of the evaluation.
    pub state: GeometryState,
    /// The derived value, present exactly when `state` is `Ok`.
    pub value: Option<GeometryValue>,
}

/// A geometry object's live evaluation in both spaces.
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryEvaluation {
    /// The geometry object that was evaluated.
    pub object: ObjectId,
    /// The object's kind.
    pub geometry: GeometryKind,
    /// The evaluation in 2D scene positions, in points.
    pub d2: SpaceEvaluation,
    /// The evaluation in stored 3D coordinates, in angstrom.
    pub d3: SpaceEvaluation,
}
