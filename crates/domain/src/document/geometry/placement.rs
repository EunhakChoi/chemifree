//! One-shot orbital placement (P37 S4a): the 2D position and angle that `place_orbital` gives a
//! new orbital, from an atom placement or a point geometry object and an optional direction. The
//! basis is read once with the S2a1 2D evaluation, and no link to it is stored.

use super::evaluate;
use crate::document::{Content, EditError, ObjectId, Point, PositionKey};
use crate::scene::{
    GEOMETRY_TOLERANCE, GeometryBasis, GeometryKind, GeometryState, GeometryValue, normalized_angle,
};

/// A checked point entry: an atom placement or a point geometry object.
#[derive(Clone, Copy)]
enum Nucleus {
    Atom(PositionKey),
    Point(ObjectId),
}

/// A checked direction entry: a point entry to turn toward, or a line object.
#[derive(Clone, Copy)]
enum Heading {
    Toward(Nucleus),
    Line(ObjectId),
}

impl Content {
    /// The position in pt and the angle in degrees, normalised into [0, 360), of an orbital placed
    /// at `at` and turned toward `direction`, then clockwise by `offset_deg`. Angle 0 points up
    /// (-y on the +y-down page) and grows clockwise: up 0, right 90, down 180, left 270. Without a
    /// direction the angle is `offset_deg` alone. Entries must already be resolved from `$N`.
    ///
    /// Checks run in this order: targets and roles, a direction equal to `at`, a finite offset,
    /// then the 2D evaluation states, then the coordinate bound of the position.
    ///
    /// # Errors
    /// `OrbitalPlacementInvalid` for an unknown entry, a wrong kind for the role, a direction equal
    /// to `at`, or a non-finite offset; `OrbitalPlacementUnavailable(state)` for an entry whose 2D
    /// state is not ok, or a direction shorter than 1e-6 pt (`CoincidentPoints`);
    /// `CoordinateOutOfRange` for a position beyond the coordinate bound.
    pub(in crate::document) fn orbital_placement(
        &self,
        at: GeometryBasis,
        direction: Option<GeometryBasis>,
        offset_deg: f64,
    ) -> Result<(Point, f64), EditError> {
        let nucleus = self.check_nucleus(at)?;
        let heading = direction
            .map(|entry| self.check_heading(entry))
            .transpose()?;
        if direction == Some(at) {
            return Err(EditError::OrbitalPlacementInvalid);
        }
        if !offset_deg.is_finite() {
            return Err(EditError::OrbitalPlacementInvalid);
        }
        let origin = self.nucleus_point(nucleus)?;
        let turn = match heading {
            None => 0.0,
            Some(heading) => {
                let [dx, dy] = match heading {
                    Heading::Toward(target) => {
                        let target = self.nucleus_point(target)?;
                        [target[0] - origin[0], target[1] - origin[1]]
                    }
                    Heading::Line(id) => self.line_direction(id)?,
                };
                if dx.hypot(dy) < GEOMETRY_TOLERANCE {
                    return Err(EditError::OrbitalPlacementUnavailable(
                        GeometryState::CoincidentPoints,
                    ));
                }
                dx.atan2(-dy).to_degrees()
            }
        };
        let position = Point::new(origin[0], origin[1])?;
        // `ok_or` guards an overflowing sum of the two angles.
        let angle_deg =
            normalized_angle(turn + offset_deg).ok_or(EditError::OrbitalPlacementInvalid)?;
        Ok((position, angle_deg))
    }

    /// Checks an entry that must be a point: a resolved atom placement or a point geometry object.
    fn check_nucleus(&self, entry: GeometryBasis) -> Result<Nucleus, EditError> {
        if self.dangling_basis_target(entry).is_some() {
            return Err(EditError::OrbitalPlacementInvalid);
        }
        match entry {
            GeometryBasis::Atom(key) => Ok(Nucleus::Atom(key)),
            GeometryBasis::Object(id) if self.placement_kind(id)?.is_point() => {
                Ok(Nucleus::Point(id))
            }
            GeometryBasis::Object(_) => Err(EditError::OrbitalPlacementInvalid),
        }
    }

    /// Checks a direction entry: a point entry, or a line geometry object.
    fn check_heading(&self, entry: GeometryBasis) -> Result<Heading, EditError> {
        if let GeometryBasis::Object(id) = entry
            && self.dangling_basis_target(entry).is_none()
            && self.placement_kind(id)? == GeometryKind::Line
        {
            return Ok(Heading::Line(id));
        }
        self.check_nucleus(entry).map(Heading::Toward)
    }

    fn placement_kind(&self, id: ObjectId) -> Result<GeometryKind, EditError> {
        self.geometry_at(id)
            .map(|geometry| geometry.geometry)
            .map_err(|_| EditError::OrbitalPlacementInvalid)
    }

    /// The 2D position in pt of a checked point entry: an atom's scene position, or the S2a1 2D
    /// evaluation of a point object, which must be ok.
    fn nucleus_point(&self, nucleus: Nucleus) -> Result<[f64; 2], EditError> {
        match nucleus {
            Nucleus::Atom(key) => self
                .positions
                .get(&key)
                .map(|point| [point.x(), point.y()])
                .ok_or(EditError::OrbitalPlacementInvalid),
            Nucleus::Point(id) => match self.evaluate_2d(id)? {
                GeometryValue::Point([x, y, _]) => Ok([x, y]),
                _ => Err(EditError::OrbitalPlacementInvalid),
            },
        }
    }

    /// The 2D unit direction of a checked line object, whose 2D state must be ok.
    fn line_direction(&self, id: ObjectId) -> Result<[f64; 2], EditError> {
        match self.evaluate_2d(id)? {
            GeometryValue::Line {
                direction: [dx, dy, _],
                ..
            } => Ok([dx, dy]),
            _ => Err(EditError::OrbitalPlacementInvalid),
        }
    }

    /// The ok 2D value of a geometry object; any other 2D state is reported unavailable.
    fn evaluate_2d(&self, id: ObjectId) -> Result<GeometryValue, EditError> {
        let evaluation = evaluate::evaluate(self, &[id])
            .into_iter()
            .next()
            .ok_or(EditError::OrbitalPlacementInvalid)?;
        match (evaluation.d2.state, evaluation.d2.value) {
            (GeometryState::Ok, Some(value)) => Ok(value),
            (GeometryState::Ok, None) => Err(EditError::OrbitalPlacementInvalid),
            (state, _) => Err(EditError::OrbitalPlacementUnavailable(state)),
        }
    }
}
