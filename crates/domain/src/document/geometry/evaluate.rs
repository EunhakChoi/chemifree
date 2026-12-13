//! Live evaluation of geometry objects (P37 S2a1). Values are derived from the current content on
//! every call and never stored: 2D values are scene positions in points, and 3D values are stored
//! coordinates in angstrom in the stored frame.

use std::collections::{BTreeMap, BTreeSet};

use crate::document::{Content, ObjectId, PositionKey};
use crate::scene::geometry::math::{self, Vec3};
use crate::scene::{
    ANGSTROM_PER_BOND_LENGTH, GEOMETRY_TOLERANCE, Geometry, GeometryBasis, GeometryEvaluation,
    GeometryKind, GeometryState, GeometryValue, SceneObject, SpaceEvaluation,
};

/// The two spaces that a geometry object is evaluated in.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Space {
    /// Scene positions in points.
    TwoD,
    /// Stored coordinates in angstrom, in the stored frame.
    ThreeD,
}

/// Evaluates the geometry objects in `ids` in the given order, in 2D and in 3D. Values are derived
/// now and never stored. An id that does not name a geometry object has no evaluation and is
/// skipped; the caller validates its ids before it asks.
///
/// `content` must be validated (bases name existing objects, depth at most 8, no cycles), so the
/// recursion over bases ends.
pub(super) fn evaluate(content: &Content, ids: &[ObjectId]) -> Vec<GeometryEvaluation> {
    let mut evaluator = Evaluator {
        content,
        evaluations: BTreeMap::new(),
    };
    let mut evaluations = Vec::with_capacity(ids.len());
    for &object in ids {
        let Some(geometry) = geometry_of(content, object) else {
            continue;
        };
        evaluations.push(GeometryEvaluation {
            object,
            geometry: geometry.geometry,
            d2: evaluator.evaluation(object, Space::TwoD),
            d3: evaluator.evaluation(object, Space::ThreeD),
        });
    }
    evaluations
}

/// Memoized evaluation of one content snapshot: each object is computed once per space.
struct Evaluator<'content> {
    content: &'content Content,
    evaluations: BTreeMap<(ObjectId, Space), SpaceEvaluation>,
}

impl Evaluator<'_> {
    /// The evaluation of `object` in `space`.
    fn evaluation(&mut self, object: ObjectId, space: Space) -> SpaceEvaluation {
        if let Some(known) = self.evaluations.get(&(object, space)) {
            return *known;
        }
        let evaluation = self.compute(object, space);
        self.evaluations.insert((object, space), evaluation);
        evaluation
    }

    /// The evaluation of `object` in `space`, decided in this order: not applicable, the 3D
    /// placement, the basis inputs, and then the rule of the kind.
    fn compute(&mut self, object: ObjectId, space: Space) -> SpaceEvaluation {
        let Some(geometry) = geometry_of(self.content, object) else {
            return without_value(GeometryState::BasisDegenerate);
        };
        if space == Space::TwoD
            && matches!(
                geometry.geometry,
                GeometryKind::Plane | GeometryKind::Normal
            )
        {
            return without_value(GeometryState::NotApplicable);
        }
        if space == Space::ThreeD {
            let mut keys = BTreeSet::new();
            let reached = self.content.transitive_placements(
                &geometry.basis,
                &mut keys,
                &mut BTreeSet::new(),
            );
            if reached.is_err()
                || keys
                    .iter()
                    .any(|key| !self.content.coordinates_3d.contains_key(key))
            {
                return without_value(GeometryState::Needs3d);
            }
            let instances: BTreeSet<ObjectId> = keys.iter().map(|key| key.instance).collect();
            if instances.len() > 1 {
                return without_value(GeometryState::MixedInstances);
            }
        }
        let Some(points) = self.points(geometry, space) else {
            return without_value(GeometryState::BasisDegenerate);
        };
        match geometry.geometry {
            GeometryKind::Centroid => centroid(&points),
            GeometryKind::PointAtFraction => point_at_fraction(&points, geometry.value),
            GeometryKind::PointAtDistance => {
                self.point_at_distance(object, geometry, space, &points)
            }
            GeometryKind::Line => line(&points),
            GeometryKind::Plane => plane(&points),
            GeometryKind::Normal => self.normal(geometry, &points),
        }
    }

    /// The point inputs of `geometry` in `space`, in basis order. A normal's plane, its second
    /// entry, is not a point input. `None` when an input has no point value in `space`.
    fn points(&mut self, geometry: &Geometry, space: Space) -> Option<Vec<Vec3>> {
        let count = if geometry.geometry == GeometryKind::Normal {
            1
        } else {
            geometry.basis.len()
        };
        let mut points = Vec::with_capacity(count);
        for entry in geometry.basis.iter().take(count) {
            points.push(self.input_point(*entry, space)?);
        }
        Some(points)
    }

    /// The point value of one point input in `space`, or `None` when it has none: an atom without
    /// a position or stored coordinates, or a basis object that is not `Ok` with a point value.
    fn input_point(&mut self, entry: GeometryBasis, space: Space) -> Option<Vec3> {
        match entry {
            GeometryBasis::Atom(key) => atom_point(self.content, key, space),
            GeometryBasis::Object(object) => match self.evaluation(object, space) {
                SpaceEvaluation {
                    state: GeometryState::Ok,
                    value: Some(GeometryValue::Point(point)),
                } => Some(point),
                _ => None,
            },
        }
    }

    /// The origin and unit normal, in 3D, of the plane that a normal names as its second entry.
    /// `None` unless that entry is a plane object with a value.
    fn plane_of(&mut self, entry: GeometryBasis) -> Option<(Vec3, Vec3)> {
        let GeometryBasis::Object(object) = entry else {
            return None;
        };
        match self.evaluation(object, Space::ThreeD) {
            SpaceEvaluation {
                state: GeometryState::Ok,
                value: Some(GeometryValue::Plane { origin, normal }),
            } => Some((origin, normal)),
            _ => None,
        }
    }

    /// The foot of the perpendicular from a normal's point onto its plane, with the plane's unit
    /// normal. A point on the plane is its own foot.
    fn normal(&mut self, geometry: &Geometry, points: &[Vec3]) -> SpaceEvaluation {
        let (Some(&point), Some(&plane_entry)) = (points.first(), geometry.basis.get(1)) else {
            return without_value(GeometryState::BasisDegenerate);
        };
        let Some((origin, direction)) = self.plane_of(plane_entry) else {
            return without_value(GeometryState::BasisDegenerate);
        };
        let offset = math::dot(math::sub(point, origin), direction);
        finished(GeometryValue::Normal {
            origin: math::sub(point, math::scale(direction, offset)),
            direction,
        })
    }

    /// The point `value` angstrom from the first point toward the second. In 2D, the fraction of
    /// the 3D evaluation is reused when that evaluation is ok or coincident; otherwise the distance
    /// is scaled by the document's bond length in points per 1.523 angstrom.
    fn point_at_distance(
        &mut self,
        object: ObjectId,
        geometry: &Geometry,
        space: Space,
        points: &[Vec3],
    ) -> SpaceEvaluation {
        // Validated content always gives a point_at_distance object its distance.
        let Some(distance) = geometry.value else {
            return without_value(GeometryState::BasisDegenerate);
        };
        let [start, end] = points else {
            return without_value(GeometryState::BasisDegenerate);
        };
        match space {
            Space::ThreeD => point_at_distance_3d(*start, *end, distance),
            Space::TwoD => self.point_at_distance_2d(object, geometry, distance, *start, *end),
        }
    }

    /// The 2D point of `point_at_distance`: the 3D fraction when the 3D evaluation is ok or
    /// coincident, otherwise the bond-length scale.
    fn point_at_distance_2d(
        &mut self,
        object: ObjectId,
        geometry: &Geometry,
        distance: f64,
        start: Vec3,
        end: Vec3,
    ) -> SpaceEvaluation {
        let fraction = match self.evaluation(object, Space::ThreeD).state {
            GeometryState::CoincidentPoints => {
                return without_value(GeometryState::CoincidentPoints);
            }
            GeometryState::Ok => {
                let Some(points) = self.points(geometry, Space::ThreeD) else {
                    return without_value(GeometryState::BasisDegenerate);
                };
                let [start_3d, end_3d] = points.as_slice() else {
                    return without_value(GeometryState::BasisDegenerate);
                };
                distance / math::norm(math::sub(*end_3d, *start_3d))
            }
            GeometryState::Needs3d
            | GeometryState::MixedInstances
            | GeometryState::NotApplicable
            | GeometryState::CollinearPoints
            | GeometryState::BasisDegenerate => {
                let length = math::norm(math::sub(end, start));
                if length <= GEOMETRY_TOLERANCE {
                    return without_value(GeometryState::CoincidentPoints);
                }
                distance / ANGSTROM_PER_BOND_LENGTH * self.content.settings.bond_length_pt / length
            }
        };
        finished(GeometryValue::Point(along(start, end, fraction)))
    }
}

/// The geometry object stored under `object`, or `None` when there is none.
fn geometry_of(content: &Content, object: ObjectId) -> Option<&Geometry> {
    match content.scene.objects.get(&object) {
        Some(SceneObject::Geometry(geometry)) => Some(geometry),
        _ => None,
    }
}

/// The point of one atom in `space`: its scene position in points with z 0, or its stored
/// coordinates in angstrom.
fn atom_point(content: &Content, key: PositionKey, space: Space) -> Option<Vec3> {
    match space {
        Space::TwoD => content
            .positions
            .get(&key)
            .map(|point| [point.x(), point.y(), 0.0]),
        Space::ThreeD => content
            .coordinates_3d
            .get(&key)
            .map(|xyz| [xyz.x(), xyz.y(), xyz.z()]),
    }
}

/// Whether every pair of `points` lies within the tolerance of each other.
fn coincident(points: &[Vec3]) -> bool {
    points.iter().enumerate().all(|(index, first)| {
        points
            .iter()
            .skip(index + 1)
            .all(|second| math::norm(math::sub(*second, *first)) <= GEOMETRY_TOLERANCE)
    })
}

/// The point `t` of the way from `start` to `end`: `start + t (end - start)`.
fn along(start: Vec3, end: Vec3, t: f64) -> Vec3 {
    math::add(start, math::scale(math::sub(end, start), t))
}

/// The mean of the points, unless they coincide.
fn centroid(points: &[Vec3]) -> SpaceEvaluation {
    if coincident(points) {
        return without_value(GeometryState::CoincidentPoints);
    }
    finished(GeometryValue::Point(math::mean(points)))
}

/// The point a fraction `fraction` of the way from the first point to the second. The fraction may
/// lie beyond either end.
fn point_at_fraction(points: &[Vec3], fraction: Option<f64>) -> SpaceEvaluation {
    // Validated content always gives a point_at_fraction object its fraction.
    let Some(fraction) = fraction else {
        return without_value(GeometryState::BasisDegenerate);
    };
    let [start, end] = points else {
        return without_value(GeometryState::BasisDegenerate);
    };
    if math::norm(math::sub(*end, *start)) <= GEOMETRY_TOLERANCE {
        return without_value(GeometryState::CoincidentPoints);
    }
    finished(GeometryValue::Point(along(*start, *end, fraction)))
}

/// The 3D point `distance` angstrom from `start` toward `end`.
fn point_at_distance_3d(start: Vec3, end: Vec3, distance: f64) -> SpaceEvaluation {
    let length = math::norm(math::sub(end, start));
    if length <= GEOMETRY_TOLERANCE {
        return without_value(GeometryState::CoincidentPoints);
    }
    finished(GeometryValue::Point(along(start, end, distance / length)))
}

/// The total least-squares line through the points, passing through their centroid. Its direction
/// is the principal axis, signed so that the last point projects positively from the first.
fn line(points: &[Vec3]) -> SpaceEvaluation {
    if coincident(points) {
        return without_value(GeometryState::CoincidentPoints);
    }
    let origin = math::mean(points);
    let axis = match points {
        [first, second] => math::normalized(math::sub(*second, *first)),
        _ => {
            let [_, _, (_, principal)] = math::symmetric_eigen(math::scatter(points, origin));
            math::normalized(principal)
        }
    };
    let Some(mut direction) = axis else {
        return without_value(GeometryState::CoincidentPoints);
    };
    let Some((first, rest)) = points.split_first() else {
        return without_value(GeometryState::CoincidentPoints);
    };
    // Scanning from the last point back, the first projection beyond the tolerance sets the sign.
    let Some(projection) = rest
        .iter()
        .rev()
        .map(|point| math::dot(direction, math::sub(*point, *first)))
        .find(|projection| projection.abs() > GEOMETRY_TOLERANCE)
    else {
        return without_value(GeometryState::CoincidentPoints);
    };
    if projection < 0.0 {
        direction = math::scale(direction, -1.0);
    }
    finished(GeometryValue::Line { origin, direction })
}

/// The least-squares plane through the points, with their centroid as origin. Three points give
/// the plane by their own cross product; more give the smallest-eigenvalue direction of their
/// scatter. The unit normal points the same way as `(B - A) x (C - A)`, where A is the first point,
/// B the first point farther than the tolerance from A, and C the first point farther than the
/// tolerance from the line AB.
fn plane(points: &[Vec3]) -> SpaceEvaluation {
    if coincident(points) {
        return without_value(GeometryState::CoincidentPoints);
    }
    let origin = math::mean(points);
    let [first, rest @ ..] = points else {
        return without_value(GeometryState::CoincidentPoints);
    };
    let Some(&second) = rest
        .iter()
        .find(|point| math::norm(math::sub(**point, *first)) > GEOMETRY_TOLERANCE)
    else {
        // No point lies farther than the tolerance from the first, so the points coincide.
        return without_value(GeometryState::CoincidentPoints);
    };
    let edge = math::sub(second, *first);
    let edge_length = math::norm(edge);
    let Some(&third) = rest.iter().find(|point| {
        math::norm(math::cross(math::sub(**point, *first), edge)) / edge_length > GEOMETRY_TOLERANCE
    }) else {
        return without_value(GeometryState::CollinearPoints);
    };
    let reference = math::cross(edge, math::sub(third, *first));
    let normal = match points {
        [a, b, c] => math::normalized(math::cross(math::sub(*b, *a), math::sub(*c, *a))),
        _ => {
            let [(_, smallest), _, _] = math::symmetric_eigen(math::scatter(points, origin));
            math::normalized(smallest)
        }
    };
    let Some(mut normal) = normal else {
        return without_value(GeometryState::CoincidentPoints);
    };
    if math::dot(normal, reference) < 0.0 {
        normal = math::scale(normal, -1.0);
    }
    finished(GeometryValue::Plane { origin, normal })
}

/// An evaluation with no value.
fn without_value(state: GeometryState) -> SpaceEvaluation {
    SpaceEvaluation { state, value: None }
}

/// The `Ok` evaluation of `value`. A value with a component that is not finite is reported as
/// coincident points with no value, so no NaN or infinity reaches a result.
fn finished(value: GeometryValue) -> SpaceEvaluation {
    if is_finite(value) {
        SpaceEvaluation {
            state: GeometryState::Ok,
            value: Some(value),
        }
    } else {
        without_value(GeometryState::CoincidentPoints)
    }
}

/// Whether every component of `value` is finite.
fn is_finite(value: GeometryValue) -> bool {
    match value {
        GeometryValue::Point(point) => finite(point),
        GeometryValue::Line { origin, direction } | GeometryValue::Normal { origin, direction } => {
            finite(origin) && finite(direction)
        }
        GeometryValue::Plane { origin, normal } => finite(origin) && finite(normal),
    }
}

/// Whether every component of `vector` is finite.
fn finite(vector: Vec3) -> bool {
    vector.iter().all(|component| component.is_finite())
}
