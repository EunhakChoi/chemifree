//! The marks of geometry objects (P37 S2a2), and the 2D basis points that measurement connectors
//! join (P37 S3b). Both follow the live evaluation (`Document::geometry_evaluations`, model
//! chemifree-geometry-2) taken with the same snapshot; nothing here evaluates geometry. Every size
//! is fixed in pt (lead decision D1).

use std::collections::{BTreeMap, BTreeSet};

use chemifree_domain::scene::{GeometryEvaluation, GeometryState, GeometryValue, SpaceEvaluation};

use super::geometry::{self, Point};
use super::scene::{self, GraphicMark, ObjectLayout};
use crate::contract::{AtomBasisDto, GeometryBasisDto, GeometryKindDto, ObjectBasisDto};
use crate::{DocumentView, SceneObjectView};

/// The half length of each stroke of a point mark, in pt (D1).
const ASTERISK_HALF_PT: f64 = 4.0;
/// The directions of the three strokes of a point mark, in degrees, in drawing order (D1).
const ASTERISK_ANGLES_DEG: [f64; 3] = [90.0, 30.0, 150.0];
/// The part of a line mark's span that it extends past each extreme projection (D1).
const LINE_EXTENSION: f64 = 0.1;
/// The width of a plane mark's outline, in pt (D1).
const PLANE_WIDTH_PT: f64 = 12.0;
/// The height of a plane mark's outline, in pt (D1).
const PLANE_HEIGHT_PT: f64 = 8.0;
/// The horizontal offset between a plane mark's top edge and its bottom edge, in pt (D1).
const PLANE_SHEAR_PT: f64 = 3.0;
/// The length of a normal mark's horizontal base, in pt (D1).
const NORMAL_BASE_PT: f64 = 10.0;
/// The length of a normal mark's vertical stroke, which rises from the midpoint of its base (D1).
const NORMAL_RISE_PT: f64 = 10.0;

/// The paint-list entry of each geometry object of `view` that has marks, by object id. An object
/// without marks has no entry. `evaluations` must come from the same snapshot as `view`.
#[must_use]
pub(super) fn geometry_layouts(
    view: &DocumentView,
    evaluations: &[GeometryEvaluation],
) -> BTreeMap<String, ObjectLayout> {
    let positions = atom_positions(view);
    let bases: BTreeMap<&str, &[GeometryBasisDto]> = view
        .scene
        .objects
        .iter()
        .filter_map(|object| match object {
            SceneObjectView::Geometry { id, basis, .. } => Some((id.as_str(), basis.as_slice())),
            _ => None,
        })
        .collect();
    let by_id: BTreeMap<String, &GeometryEvaluation> = evaluations
        .iter()
        .map(|evaluation| (evaluation.object.to_string(), evaluation))
        .collect();
    let mut layouts = BTreeMap::new();
    for object in &view.scene.objects {
        let SceneObjectView::Geometry {
            id,
            geometry,
            basis,
            color,
            ..
        } = object
        else {
            continue;
        };
        let Some(evaluation) = by_id.get(id.as_str()) else {
            continue;
        };
        let marks = match geometry {
            GeometryKindDto::Centroid
            | GeometryKindDto::PointAtDistance
            | GeometryKindDto::PointAtFraction => point_marks(evaluation),
            GeometryKindDto::Line => line_object_marks(evaluation, basis, &positions, &by_id),
            GeometryKindDto::Plane => plane_object_marks(basis, &positions, &bases),
            GeometryKindDto::Normal => normal_object_marks(basis, &positions, &by_id),
        };
        let marks = scene::rounded(&marks);
        if marks.is_empty() {
            continue;
        }
        layouts.insert(
            id.clone(),
            ObjectLayout::Geometry {
                id: id.clone(),
                geometry: *geometry,
                state: match geometry {
                    GeometryKindDto::Plane | GeometryKindDto::Normal => evaluation.d3.state,
                    _ => evaluation.d2.state,
                }
                .code(),
                marks,
                color: color.clone(),
            },
        );
    }
    layouts
}

/// The 2D scene position of each atom placement, by instance id and atom id.
fn atom_positions(view: &DocumentView) -> BTreeMap<(&str, &str), Point> {
    view.scene
        .instances
        .iter()
        .flat_map(|instance| {
            instance.positions.iter().map(move |position| {
                (
                    (instance.id.as_str(), position.atom.as_str()),
                    Point {
                        x: position.x,
                        y: position.y,
                    },
                )
            })
        })
        .collect()
}

/// The value of an evaluation in its space, or None unless the space's state is ok.
fn ok_value(space: &SpaceEvaluation) -> Option<GeometryValue> {
    match (space.state, space.value) {
        (GeometryState::Ok, Some(value)) => Some(value),
        _ => None,
    }
}

/// The 2D position of a basis entry: an atom's scene position, or the 2D value of a point object.
/// None when the entry has no 2D position: an atom without one, or an object whose 2D value is
/// absent or is not a point.
fn basis_point(
    entry: &GeometryBasisDto,
    positions: &BTreeMap<(&str, &str), Point>,
    by_id: &BTreeMap<String, &GeometryEvaluation>,
) -> Option<Point> {
    match entry {
        GeometryBasisDto::Atom(AtomBasisDto { instance, atom }) => {
            positions.get(&(instance.as_str(), atom.as_str())).copied()
        }
        GeometryBasisDto::Object(ObjectBasisDto { object }) => {
            let evaluation = by_id.get(object.as_str())?;
            match ok_value(&evaluation.d2) {
                Some(GeometryValue::Point([x, y, _])) => Some(Point { x, y }),
                _ => None,
            }
        }
    }
}

/// Each distinct atom placement that `basis` rests on, directly or through the geometry objects
/// it names. Each object is walked once: `seen` holds the objects walked so far.
fn collect_placements<'v>(
    basis: &'v [GeometryBasisDto],
    bases: &BTreeMap<&'v str, &'v [GeometryBasisDto]>,
    seen: &mut BTreeSet<&'v str>,
    placements: &mut BTreeSet<(&'v str, &'v str)>,
) {
    for entry in basis {
        match entry {
            GeometryBasisDto::Atom(AtomBasisDto { instance, atom }) => {
                placements.insert((instance.as_str(), atom.as_str()));
            }
            GeometryBasisDto::Object(ObjectBasisDto { object }) => {
                if !seen.insert(object.as_str()) {
                    continue;
                }
                if let Some(&inner) = bases.get(object.as_str()) {
                    collect_placements(inner, bases, seen, placements);
                }
            }
        }
    }
}

/// The mean 2D position of the distinct atom placements, or None when there are none or when one
/// of them has no 2D position. It is the anchor of a plane mark (D1).
fn plane_anchor(
    placements: &BTreeSet<(&str, &str)>,
    positions: &BTreeMap<(&str, &str), Point>,
) -> Option<Point> {
    if placements.is_empty() {
        return None;
    }
    let points = placements
        .iter()
        .map(|key| positions.get(key).copied())
        .collect::<Option<Vec<Point>>>()?;
    let (sum_x, sum_y, count) = points
        .iter()
        .fold((0.0, 0.0, 0.0), |(sum_x, sum_y, count), point| {
            (sum_x + point.x, sum_y + point.y, count + 1.0)
        });
    Some(Point {
        x: sum_x / count,
        y: sum_y / count,
    })
}

/// The outline of a plane object (D1): centred on the anchor of its transitive atom placements,
/// in any 3D state.
fn plane_object_marks(
    basis: &[GeometryBasisDto],
    positions: &BTreeMap<(&str, &str), Point>,
    bases: &BTreeMap<&str, &[GeometryBasisDto]>,
) -> Vec<GraphicMark> {
    let mut seen = BTreeSet::new();
    let mut placements = BTreeSet::new();
    collect_placements(basis, bases, &mut seen, &mut placements);
    plane_anchor(&placements, positions).map_or_else(Vec::new, plane_marks)
}

/// The 2D point of each basis entry of a measurement (P37 S3b, lead decision D1). It is taken from
/// the same positions and evaluations as the marks, so a connector meets the marks it joins:
/// - an atom: its scene position;
/// - a centroid or point_at_* object: its 2D value when its 2D state is ok, which is the centre of
///   its asterisk;
/// - a line object: the midpoint of its drawn segment, so it has none when the line draws none;
/// - a plane object: its marker centre (`plane_anchor`), in any 3D state.
///
/// A normal is never a measurement basis, so it has no point.
pub(super) struct BasisPoints<'v> {
    positions: BTreeMap<(&'v str, &'v str), Point>,
    objects: BTreeMap<&'v str, (GeometryKindDto, &'v [GeometryBasisDto])>,
    bases: BTreeMap<&'v str, &'v [GeometryBasisDto]>,
    by_id: BTreeMap<String, &'v GeometryEvaluation>,
}

impl<'v> BasisPoints<'v> {
    /// The points of `view`'s bases, with `evaluations` taken from the same snapshot as `view`.
    #[must_use]
    pub(super) fn new(view: &'v DocumentView, evaluations: &'v [GeometryEvaluation]) -> Self {
        let mut objects = BTreeMap::new();
        let mut bases = BTreeMap::new();
        for object in &view.scene.objects {
            if let SceneObjectView::Geometry {
                id,
                geometry,
                basis,
                ..
            } = object
            {
                objects.insert(id.as_str(), (*geometry, basis.as_slice()));
                bases.insert(id.as_str(), basis.as_slice());
            }
        }
        Self {
            positions: atom_positions(view),
            objects,
            bases,
            by_id: evaluations
                .iter()
                .map(|evaluation| (evaluation.object.to_string(), evaluation))
                .collect(),
        }
    }

    /// The 2D point of `entry`, or None when it has none (see the type's rules).
    #[must_use]
    pub(super) fn point(&self, entry: &GeometryBasisDto) -> Option<Point> {
        match entry {
            GeometryBasisDto::Atom(_) => basis_point(entry, &self.positions, &self.by_id),
            GeometryBasisDto::Object(ObjectBasisDto { object }) => {
                let &(kind, basis) = self.objects.get(object.as_str())?;
                match kind {
                    GeometryKindDto::Centroid
                    | GeometryKindDto::PointAtDistance
                    | GeometryKindDto::PointAtFraction => {
                        basis_point(entry, &self.positions, &self.by_id)
                    }
                    GeometryKindDto::Line => {
                        let evaluation = self.by_id.get(object.as_str())?;
                        let marks =
                            line_object_marks(evaluation, basis, &self.positions, &self.by_id);
                        match marks.first() {
                            Some(&GraphicMark::Line { x1, y1, x2, y2 }) => Some(
                                geometry::midpoint(Point { x: x1, y: y1 }, Point { x: x2, y: y2 }),
                            ),
                            _ => None,
                        }
                    }
                    GeometryKindDto::Plane => {
                        let mut seen = BTreeSet::new();
                        let mut placements = BTreeSet::new();
                        collect_placements(basis, &self.bases, &mut seen, &mut placements);
                        plane_anchor(&placements, &self.positions)
                    }
                    GeometryKindDto::Normal => None,
                }
            }
        }
    }
}

/// The mark of a normal object (D1): centred on the 2D position of its point basis, its first
/// entry, in any 3D state. None when that entry has no 2D position.
fn normal_object_marks(
    basis: &[GeometryBasisDto],
    positions: &BTreeMap<(&str, &str), Point>,
    by_id: &BTreeMap<String, &GeometryEvaluation>,
) -> Vec<GraphicMark> {
    basis
        .first()
        .and_then(|entry| basis_point(entry, positions, by_id))
        .map_or_else(Vec::new, normal_marks)
}

/// The segment of a line object (D1). It is drawn when its 2D state is ok and every basis entry
/// has a 2D position.
fn line_object_marks(
    evaluation: &GeometryEvaluation,
    basis: &[GeometryBasisDto],
    positions: &BTreeMap<(&str, &str), Point>,
    by_id: &BTreeMap<String, &GeometryEvaluation>,
) -> Vec<GraphicMark> {
    let Some(GeometryValue::Line {
        origin: [origin_x, origin_y, _],
        direction: [direction_x, direction_y, _],
    }) = ok_value(&evaluation.d2)
    else {
        return Vec::new();
    };
    let points: Option<Vec<Point>> = basis
        .iter()
        .map(|entry| basis_point(entry, positions, by_id))
        .collect();
    match points {
        Some(points) => line_marks(
            Point {
                x: origin_x,
                y: origin_y,
            },
            Point {
                x: direction_x,
                y: direction_y,
            },
            &points,
        ),
        None => Vec::new(),
    }
}

/// The asterisk of a point object (D1): drawn when its 2D state is ok.
fn point_marks(evaluation: &GeometryEvaluation) -> Vec<GraphicMark> {
    match ok_value(&evaluation.d2) {
        Some(GeometryValue::Point([x, y, _])) => asterisk_marks(Point { x, y }),
        _ => Vec::new(),
    }
}

/// The three strokes of a point mark through `at` (D1), in drawing order: each stroke is
/// `ASTERISK_HALF_PT` long on either side of `at`, at one of `ASTERISK_ANGLES_DEG`.
#[must_use]
fn asterisk_marks(at: Point) -> Vec<GraphicMark> {
    ASTERISK_ANGLES_DEG
        .iter()
        .map(|&angle| {
            let (sin, cos) = angle.to_radians().sin_cos();
            scene::segment(
                Point {
                    x: at.x - ASTERISK_HALF_PT * cos,
                    y: at.y - ASTERISK_HALF_PT * sin,
                },
                Point {
                    x: at.x + ASTERISK_HALF_PT * cos,
                    y: at.y + ASTERISK_HALF_PT * sin,
                },
            )
        })
        .collect()
}

/// The segment of a line (D1) through `points`, along its unit `direction` from `origin`. It spans
/// the extreme projections of the points on that direction, extended by `LINE_EXTENSION` of their
/// span at each end. No point means no segment.
#[must_use]
fn line_marks(origin: Point, direction: Point, points: &[Point]) -> Vec<GraphicMark> {
    let mut projections = points
        .iter()
        .map(|point| (point.x - origin.x) * direction.x + (point.y - origin.y) * direction.y);
    let Some(first) = projections.next() else {
        return Vec::new();
    };
    let (low, high) = projections.fold((first, first), |(low, high), projection| {
        (low.min(projection), high.max(projection))
    });
    let extension = LINE_EXTENSION * (high - low);
    let start = low - extension;
    let end = high + extension;
    vec![scene::segment(
        Point {
            x: origin.x + start * direction.x,
            y: origin.y + start * direction.y,
        },
        Point {
            x: origin.x + end * direction.x,
            y: origin.y + end * direction.y,
        },
    )]
}

/// The outline of a plane mark centred on `centre` (D1): a parallelogram `PLANE_WIDTH_PT` wide and
/// `PLANE_HEIGHT_PT` tall. Its top edge is shifted right and its bottom edge left by half the
/// shear, so its vertices average to `centre`, as its box does.
#[must_use]
fn plane_marks(centre: Point) -> Vec<GraphicMark> {
    let half_width = PLANE_WIDTH_PT / 2.0;
    let half_height = PLANE_HEIGHT_PT / 2.0;
    let half_shear = PLANE_SHEAR_PT / 2.0;
    vec![GraphicMark::Polygon {
        points: vec![
            Point {
                x: centre.x - half_width + half_shear,
                y: centre.y - half_height,
            },
            Point {
                x: centre.x + half_width + half_shear,
                y: centre.y - half_height,
            },
            Point {
                x: centre.x + half_width - half_shear,
                y: centre.y + half_height,
            },
            Point {
                x: centre.x - half_width - half_shear,
                y: centre.y + half_height,
            },
        ],
    }]
}

/// The mark of a normal at its foot `foot` (D1): a horizontal base centred on the foot, and a
/// vertical stroke rising from the midpoint of the base toward smaller page y.
#[must_use]
fn normal_marks(foot: Point) -> Vec<GraphicMark> {
    let half_base = NORMAL_BASE_PT / 2.0;
    vec![
        scene::segment(
            Point {
                x: foot.x - half_base,
                y: foot.y,
            },
            Point {
                x: foot.x + half_base,
                y: foot.y,
            },
        ),
        scene::segment(
            foot,
            Point {
                x: foot.x,
                y: foot.y - NORMAL_RISE_PT,
            },
        ),
    ]
}
