//! Measurements (P37 S3a): distance, angle and dihedral annotations on atom placements and
//! geometry objects. A measurement stores only its kind, its ordered basis, its label offset and
//! its colour; its value is evaluated live and never stored. It is an annotation, not a
//! constraint, has no chemical meaning and is not drawn until P37 S3b.

use std::collections::BTreeSet;

use super::{GeometryBasis, GeometryState, valid_canonical_color};
use crate::document::{EditError, ObjectId};

/// The largest absolute label offset, in points, on either axis.
pub const MAX_LABEL_OFFSET: f64 = 1000.0;

/// What a measurement computes. The kind is fixed at creation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasurementKind {
    /// The distance between two points, or from a point to a line or a plane.
    Distance,
    /// The angle at a vertex, or between two lines, a line and a plane, or two planes.
    Angle,
    /// The signed angle about the middle bond of four points. Its 3D value only.
    Dihedral,
}

impl MeasurementKind {
    /// The kind's name in the contract.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Distance => "distance",
            Self::Angle => "angle",
            Self::Dihedral => "dihedral",
        }
    }

    /// The unit of the kind's values: angstrom for a distance, degrees for an angle or a
    /// dihedral.
    pub const fn unit(self) -> MeasurementUnit {
        match self {
            Self::Distance => MeasurementUnit::Angstrom,
            Self::Angle | Self::Dihedral => MeasurementUnit::Degree,
        }
    }
}

/// The unit of a measurement's value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasurementUnit {
    /// Angstrom.
    Angstrom,
    /// Degrees.
    Degree,
}

impl MeasurementUnit {
    /// The unit's code in the contract.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Angstrom => "angstrom",
            Self::Degree => "degree",
        }
    }
}

/// A measurement label's offset from its default place, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LabelOffset {
    /// The horizontal offset in points.
    pub dx: f64,
    /// The vertical offset in points.
    pub dy: f64,
}

impl LabelOffset {
    /// Whether both components are finite and lie within [`MAX_LABEL_OFFSET`] of zero.
    pub fn is_valid(self) -> bool {
        self.dx.is_finite()
            && self.dy.is_finite()
            && self.dx.abs() <= MAX_LABEL_OFFSET
            && self.dy.abs() <= MAX_LABEL_OFFSET
    }
}

/// A measurement's stored state. Its value is derived live and never stored.
#[derive(Clone, Debug, PartialEq)]
pub struct Measurement {
    /// The kind. Fixed at creation.
    pub measurement: MeasurementKind,
    /// The ordered basis. Fixed at creation.
    pub basis: Vec<GeometryBasis>,
    /// The offset of the label from its default place.
    pub label_offset: LabelOffset,
    /// Canonical opaque `#RRGGBB` with uppercase hex digits, or `None` for the default colour.
    pub color: Option<String>,
}

impl Measurement {
    /// Checks the arity, the distinct basis entries, the label offset and the colour of a
    /// measurement as it is stored or as a command proposes it. The scene checks that each basis
    /// entry exists and has the role its kind requires (`Content::check_measurement_bases`).
    ///
    /// # Errors
    /// Returns `MeasurementInvalid` when one of those checks fails.
    pub fn validate(&self) -> Result<(), EditError> {
        let count = self.basis.len();
        let arity_ok = match self.measurement {
            MeasurementKind::Distance => count == 2,
            MeasurementKind::Angle => count == 2 || count == 3,
            MeasurementKind::Dihedral => count == 4,
        };
        if !arity_ok {
            return Err(EditError::MeasurementInvalid);
        }
        let distinct: BTreeSet<GeometryBasis> = self.basis.iter().copied().collect();
        if distinct.len() != count {
            return Err(EditError::MeasurementInvalid);
        }
        if !self.label_offset.is_valid() {
            return Err(EditError::MeasurementInvalid);
        }
        if self
            .color
            .as_deref()
            .is_some_and(|color| !valid_canonical_color(color))
        {
            return Err(EditError::MeasurementInvalid);
        }
        Ok(())
    }
}

/// One space's evaluation of a measurement. Only `Ok` carries a value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasurementSpace {
    /// The state of the evaluation, with the codes that geometry objects use.
    pub state: GeometryState,
    /// The value in the kind's unit, present exactly when `state` is `Ok`.
    pub value: Option<f64>,
}

/// A measurement's live evaluation in both spaces.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasurementEvaluation {
    /// The measurement object that was evaluated.
    pub object: ObjectId,
    /// The measurement's kind.
    pub measurement: MeasurementKind,
    /// The evaluation in 2D scene positions. A distance is in angstrom, converted from points at
    /// 1.523 angstrom per document bond length, and an angle is in degrees. A dihedral, and any
    /// measurement with a plane basis, has no 2D value.
    pub d2: MeasurementSpace,
    /// The evaluation in stored 3D coordinates: a distance in angstrom, an angle or a dihedral in
    /// degrees.
    pub d3: MeasurementSpace,
}
