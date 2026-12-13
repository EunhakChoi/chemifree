//! Basis rules of measurement scene objects (P37 S3a): the role that each basis entry fills for
//! the measurement's kind, and the add-time 3D rules that a dihedral, or a measurement with a
//! plane basis, must meet. A measurement is never a basis of anything, so each of its entries
//! resolves only to an atom placement or a geometry object.

use crate::document::{Content, EditError};
use crate::scene::{GeometryBasis, GeometryKind, GeometryState, Measurement, MeasurementKind};

/// The role that a measurement basis entry fills: a point, a line or a plane.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Role {
    Point,
    Line,
    Plane,
}

impl Role {
    /// The role that a geometry object of `kind` fills, or `None` for a normal, which fills none.
    pub(super) fn of(kind: GeometryKind) -> Option<Self> {
        if kind.is_point() {
            Some(Self::Point)
        } else if kind == GeometryKind::Line {
            Some(Self::Line)
        } else if kind == GeometryKind::Plane {
            Some(Self::Plane)
        } else {
            None
        }
    }
}

impl Content {
    /// Checks a new measurement's basis against the scene: every entry must resolve, the roles
    /// must be those its kind allows, and a dihedral or a measurement with a plane basis must rest
    /// on atoms with stored 3D coordinates in one instance. The checks run in that order.
    ///
    /// # Errors
    /// Returns `MeasurementInvalid` for an entry that does not resolve (a measurement named as a
    /// basis does not resolve either), or for a role that the kind does not allow. Returns
    /// `GeometryNeeds3d` for a transitive atom without stored coordinates, and
    /// `GeometryMixedInstances` for atoms in more than one instance; both apply only to a
    /// measurement that needs 3D.
    pub(in crate::document) fn check_measurement_bases(
        &self,
        measurement: &Measurement,
    ) -> Result<(), EditError> {
        if measurement
            .basis
            .iter()
            .any(|entry| self.dangling_basis_target(*entry).is_some())
        {
            return Err(EditError::MeasurementInvalid);
        }
        let roles = self.check_measurement_roles(measurement)?;
        let needs_3d =
            measurement.measurement == MeasurementKind::Dihedral || roles.contains(&Role::Plane);
        if !needs_3d {
            return Ok(());
        }
        match self
            .placement_state(&measurement.basis)
            .map_err(|_| EditError::MeasurementInvalid)?
        {
            Some(GeometryState::Needs3d) => Err(EditError::GeometryNeeds3d),
            Some(_) => Err(EditError::GeometryMixedInstances),
            None => Ok(()),
        }
    }

    /// Checks that the roles of a measurement's basis, in basis order, are those its kind allows:
    /// a distance takes two points, a point and a line, or a point and a plane; an angle takes
    /// three points with the vertex second, two lines, a line and a plane, or two planes; a
    /// dihedral takes four points. Any other sequence, such as a line before a point, is refused.
    ///
    /// # Errors
    /// Returns `MeasurementInvalid` when the sequence of roles is not allowed, or when a basis
    /// entry has no role because it does not resolve. Otherwise returns the roles.
    pub(super) fn check_measurement_roles(
        &self,
        measurement: &Measurement,
    ) -> Result<Vec<Role>, EditError> {
        let roles = self.measurement_roles(measurement)?;
        match (measurement.measurement, roles.as_slice()) {
            (MeasurementKind::Distance, [Role::Point, Role::Point | Role::Line | Role::Plane])
            | (
                MeasurementKind::Angle,
                [Role::Point, Role::Point, Role::Point]
                | [Role::Line, Role::Line]
                | [Role::Line, Role::Plane]
                | [Role::Plane, Role::Plane],
            )
            | (MeasurementKind::Dihedral, [Role::Point, Role::Point, Role::Point, Role::Point]) => {
                Ok(roles)
            }
            _ => Err(EditError::MeasurementInvalid),
        }
    }

    /// The role of each basis entry, in basis order: an atom is a point, and a geometry object
    /// fills the role of its kind. A normal fills no role.
    ///
    /// # Errors
    /// Returns `MeasurementInvalid` for a basis object that is missing or is not a geometry
    /// object, and for a normal.
    fn measurement_roles(&self, measurement: &Measurement) -> Result<Vec<Role>, EditError> {
        let mut roles = Vec::with_capacity(measurement.basis.len());
        for entry in &measurement.basis {
            let role = match *entry {
                GeometryBasis::Atom(_) => Role::Point,
                GeometryBasis::Object(id) => {
                    let kind = self
                        .geometry_at(id)
                        .map_err(|_| EditError::MeasurementInvalid)?
                        .geometry;
                    // A normal fills no measurement role, so it is refused.
                    Role::of(kind).ok_or(EditError::MeasurementInvalid)?
                }
            };
            roles.push(role);
        }
        Ok(roles)
    }
}
