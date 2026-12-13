//! Live evaluation of measurement objects (P37 S3a): the distance, angle and dihedral of atom
//! placements and geometry objects, in 2D and in 3D. Like geometry, a measurement is derived from
//! the current content on every call and never stored.

use std::collections::{BTreeMap, BTreeSet};

use super::{Evaluator, Space, atom_point, evaluate, geometry_of};
use crate::document::geometry::measurement::Role;
use crate::document::{Content, Document, EditError, ObjectId};
use crate::scene::geometry::math::{self, Vec3};
use crate::scene::{
    ANGSTROM_PER_BOND_LENGTH, GEOMETRY_TOLERANCE, GeometryBasis, GeometryEvaluation, GeometryState,
    GeometryValue, Measurement, MeasurementEvaluation, MeasurementKind, MeasurementSpace,
    ObjectKind, SceneObject,
};

impl Document {
    /// Live 2D and 3D evaluation of geometry objects and measurements, each list in drawing order;
    /// nothing is stored. `objects` limits both lists to the named objects, each of which must be a
    /// geometry object or a measurement.
    ///
    /// # Errors
    /// Returns `UnknownObject` for a named object that does not exist, and `ObjectKindMismatch`
    /// (expected `ObjectKind::Geometry`) for a named object that is neither.
    pub fn geometry_and_measurement_evaluations(
        &self,
        objects: Option<&BTreeSet<ObjectId>>,
    ) -> Result<(Vec<GeometryEvaluation>, Vec<MeasurementEvaluation>), EditError> {
        if let Some(named) = objects {
            for id in named {
                match self.content.scene.get(*id)? {
                    SceneObject::Geometry(_) | SceneObject::Measurement(_) => {}
                    _ => {
                        return Err(EditError::ObjectKindMismatch {
                            object: *id,
                            expected: ObjectKind::Geometry,
                        });
                    }
                }
            }
        }
        let mut geometry_ids = Vec::new();
        let mut measurement_ids = Vec::new();
        for (id, _) in self.content.scene.depth_first() {
            if objects.is_some_and(|named| !named.contains(&id)) {
                continue;
            }
            match self.content.scene.objects.get(&id) {
                Some(SceneObject::Geometry(_)) => geometry_ids.push(id),
                Some(SceneObject::Measurement(_)) => measurement_ids.push(id),
                _ => {}
            }
        }
        Ok((
            evaluate(&self.content, &geometry_ids),
            evaluate_measurements(&self.content, &measurement_ids),
        ))
    }
}

/// Evaluates the measurements in `ids` in the given order, in 2D and in 3D. An id that does not
/// name a measurement has no evaluation and is skipped.
fn evaluate_measurements(content: &Content, ids: &[ObjectId]) -> Vec<MeasurementEvaluation> {
    let mut evaluator = Evaluator {
        content,
        evaluations: BTreeMap::new(),
    };
    let mut evaluations = Vec::with_capacity(ids.len());
    for &object in ids {
        let Some(SceneObject::Measurement(measurement)) = content.scene.objects.get(&object) else {
            continue;
        };
        evaluations.push(MeasurementEvaluation {
            object,
            measurement: measurement.measurement,
            d2: measure(&mut evaluator, measurement, Space::TwoD),
            d3: measure(&mut evaluator, measurement, Space::ThreeD),
        });
    }
    evaluations
}

/// The value of `measurement` in `space`, decided in this order: not applicable, the 3D placement,
/// the basis inputs, and then the rule of the kind.
fn measure(
    evaluator: &mut Evaluator<'_>,
    measurement: &Measurement,
    space: Space,
) -> MeasurementSpace {
    if space == Space::TwoD
        && (measurement.measurement == MeasurementKind::Dihedral
            || measurement
                .basis
                .iter()
                .any(|entry| is_plane(evaluator.content, *entry)))
    {
        return unvalued(GeometryState::NotApplicable);
    }
    if space == Space::ThreeD {
        let state = evaluator.content.placement_state(&measurement.basis);
        if let Some(state) = state.unwrap_or(Some(GeometryState::Needs3d)) {
            return unvalued(state);
        }
    }
    let Some(inputs) = resolve_inputs(evaluator, &measurement.basis, space) else {
        return unvalued(GeometryState::BasisDegenerate);
    };
    apply_rule(measurement.measurement, &inputs, space, evaluator.content)
}

/// Whether `entry` names a geometry object of the plane kind.
fn is_plane(content: &Content, entry: GeometryBasis) -> bool {
    let GeometryBasis::Object(object) = entry else {
        return false;
    };
    geometry_of(content, object)
        .is_some_and(|geometry| Role::of(geometry.geometry) == Some(Role::Plane))
}

/// One resolved basis input of a measurement in one space.
enum Input {
    /// A point: an atom placement, or a point object's value.
    Point(Vec3),
    /// A line object's value: a line through `origin` along the unit `direction`.
    Line { origin: Vec3, direction: Vec3 },
    /// A plane object's value: a plane through `origin` with the unit `normal`.
    Plane { origin: Vec3, normal: Vec3 },
}

/// The inputs of `basis` in `space`, in basis order. `None` when one of them has no input value.
fn resolve_inputs(
    evaluator: &mut Evaluator<'_>,
    basis: &[GeometryBasis],
    space: Space,
) -> Option<Vec<Input>> {
    let mut inputs = Vec::with_capacity(basis.len());
    for &entry in basis {
        inputs.push(resolve_input(evaluator, entry, space)?);
    }
    Some(inputs)
}

/// The input of one basis entry in `space`. `None` when it has no value there: an atom without a
/// position, or a basis object that is not `Ok` with a point, line or plane value. A normal has no
/// such value.
fn resolve_input(
    evaluator: &mut Evaluator<'_>,
    entry: GeometryBasis,
    space: Space,
) -> Option<Input> {
    match entry {
        GeometryBasis::Atom(key) => atom_point(evaluator.content, key, space).map(Input::Point),
        GeometryBasis::Object(object) => {
            let evaluation = evaluator.evaluation(object, space);
            if evaluation.state != GeometryState::Ok {
                return None;
            }
            match evaluation.value? {
                GeometryValue::Point(point) => Some(Input::Point(point)),
                GeometryValue::Line { origin, direction } => {
                    Some(Input::Line { origin, direction })
                }
                GeometryValue::Plane { origin, normal } => Some(Input::Plane { origin, normal }),
                _ => None,
            }
        }
    }
}

/// The value of `kind` over the resolved `inputs` in `space`, or the state that stops it. A
/// distance is in angstrom in both spaces; an angle or a dihedral is in degrees.
fn apply_rule(
    kind: MeasurementKind,
    inputs: &[Input],
    space: Space,
    content: &Content,
) -> MeasurementSpace {
    match (kind, inputs) {
        (MeasurementKind::Distance, [Input::Point(start), Input::Point(end)]) => {
            reported_distance(math::norm(math::sub(*end, *start)), space, content)
        }
        (MeasurementKind::Distance, [Input::Point(point), Input::Line { origin, direction }]) => {
            reported_distance(
                math::norm(math::cross(math::sub(*point, *origin), *direction)),
                space,
                content,
            )
        }
        (MeasurementKind::Distance, [Input::Point(point), Input::Plane { origin, normal }]) => {
            reported_distance(
                math::dot(math::sub(*point, *origin), *normal).abs(),
                space,
                content,
            )
        }
        (
            MeasurementKind::Angle,
            [Input::Point(start), Input::Point(vertex), Input::Point(end)],
        ) => vertex_angle(*start, *vertex, *end),
        (
            MeasurementKind::Angle,
            [
                Input::Line {
                    direction: first, ..
                },
                Input::Line {
                    direction: second, ..
                },
            ],
        ) => acute_angle(*first, *second),
        (
            MeasurementKind::Angle,
            [
                Input::Plane { normal: first, .. },
                Input::Plane { normal: second, .. },
            ],
        ) => acute_angle(*first, *second),
        (MeasurementKind::Angle, [Input::Line { direction, .. }, Input::Plane { normal, .. }]) => {
            line_plane_angle(*direction, *normal)
        }
        (
            MeasurementKind::Dihedral,
            [
                Input::Point(a),
                Input::Point(b),
                Input::Point(c),
                Input::Point(d),
            ],
        ) => dihedral(*a, *b, *c, *d),
        _ => unvalued(GeometryState::BasisDegenerate),
    }
}

/// A distance in angstrom. A 2D length is in points, so it is scaled by the document bond length,
/// which is [`ANGSTROM_PER_BOND_LENGTH`] angstrom.
fn reported_distance(length: f64, space: Space, content: &Content) -> MeasurementSpace {
    match space {
        Space::ThreeD => finish(length),
        Space::TwoD => {
            finish(length * (ANGSTROM_PER_BOND_LENGTH / content.settings.bond_length_pt))
        }
    }
}

/// The unsigned angle at `vertex` between the arms to `start` and to `end`, in degrees in
/// [0, 180]. An arm of zero length, where a point coincides with the vertex, has no angle.
fn vertex_angle(start: Vec3, vertex: Vec3, end: Vec3) -> MeasurementSpace {
    let first = math::sub(start, vertex);
    let second = math::sub(end, vertex);
    if math::norm(first) <= GEOMETRY_TOLERANCE || math::norm(second) <= GEOMETRY_TOLERANCE {
        return unvalued(GeometryState::CoincidentPoints);
    }
    degrees(
        math::norm(math::cross(first, second)),
        math::dot(first, second),
    )
}

/// The acute angle between two unit directions, in degrees in [0, 90]. The directions are two line
/// directions or two plane normals.
fn acute_angle(first: Vec3, second: Vec3) -> MeasurementSpace {
    degrees(
        math::norm(math::cross(first, second)),
        math::dot(first, second).abs(),
    )
}

/// The angle between a line's unit direction and a plane's unit normal, in degrees in [0, 90]: 90
/// degrees less the angle between the direction and the normal.
fn line_plane_angle(direction: Vec3, normal: Vec3) -> MeasurementSpace {
    degrees(
        math::dot(direction, normal).abs(),
        math::norm(math::cross(direction, normal)),
    )
}

/// The angle whose sine is proportional to `sine` and whose cosine to `cosine`, in degrees.
fn degrees(sine: f64, cosine: f64) -> MeasurementSpace {
    finish(sine.atan2(cosine).to_degrees())
}

/// The IUPAC signed dihedral angle of the chain `a`, `b`, `c`, `d`, in degrees in (-180, 180].
/// It is positive when the bond `ab`, seen along `bc`, turns clockwise by less than 180 degrees to
/// eclipse `cd`. An arm of zero length has no dihedral, and neither has an end that lies on the
/// line of the middle bond.
fn dihedral(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> MeasurementSpace {
    let arm_first = math::sub(b, a);
    let middle = math::sub(c, b);
    let arm_last = math::sub(d, c);
    if [arm_first, middle, arm_last]
        .into_iter()
        .any(|arm| math::norm(arm) <= GEOMETRY_TOLERANCE)
    {
        return unvalued(GeometryState::CoincidentPoints);
    }
    let length = math::norm(middle);
    let normal_first = math::cross(arm_first, middle);
    let normal_last = math::cross(middle, arm_last);
    // Each normal divided by the middle length is the distance of `a`, or of `d`, from the line bc.
    if math::norm(normal_first) / length <= GEOMETRY_TOLERANCE
        || math::norm(normal_last) / length <= GEOMETRY_TOLERANCE
    {
        return unvalued(GeometryState::CollinearPoints);
    }
    let degrees = (length * math::dot(arm_first, normal_last))
        .atan2(math::dot(normal_first, normal_last))
        .to_degrees();
    // atan2 gives [-180, 180]. -180 names the same direction as 180, and the range (-180, 180]
    // reports that direction as 180.
    finish(if degrees <= -180.0 {
        degrees + 360.0
    } else {
        degrees
    })
}

/// A state with no value. Only `Ok` carries a value.
fn unvalued(state: GeometryState) -> MeasurementSpace {
    MeasurementSpace { state, value: None }
}

/// The `Ok` evaluation of `value`. A value that is not finite is reported as coincident points with
/// no value, so no NaN or infinity reaches a result.
fn finish(value: f64) -> MeasurementSpace {
    if value.is_finite() {
        MeasurementSpace {
            state: GeometryState::Ok,
            value: Some(value),
        }
    } else {
        unvalued(GeometryState::CoincidentPoints)
    }
}
