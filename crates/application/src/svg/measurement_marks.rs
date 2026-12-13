//! The layout of measurements (P37 S3b): the dashed connector, the label anchor, the label text and
//! its reserved box. They follow the live evaluations taken with the same snapshot
//! (`Document::geometry_and_measurement_evaluations`); nothing here evaluates a value. Labels are
//! formatted here only: the web receives the text.

use std::collections::BTreeMap;

use chemifree_domain::scene::{
    GEOMETRY_TOLERANCE, GeometryEvaluation, GeometryState, MeasurementEvaluation, MeasurementSpace,
};

use super::caption;
use super::geometry::{self, Point};
use super::geometry_marks::BasisPoints;
use super::scene::{self, GraphicMark, MeasurementShown, ObjectLayout};
use crate::contract::MeasurementKindDto;
use crate::{DocumentView, SceneObjectView};

/// How far an angle label sits from its vertex along the bisector, in pt (D2).
const ANGLE_LABEL_DISTANCE_PT: f64 = 12.0;

/// The layout of each measurement of `view` that has a connector and a label anchor, by object id:
/// its connector, label anchor, label text and reserved label box. A measurement with no
/// evaluation, with a basis entry that has no 2D point, or with no finite anchor has no entry, so
/// it is not drawn. The connector never depends on the value state (D1). `geometry` and
/// `measurements` must come from the same snapshot as `view`.
#[must_use]
pub(super) fn measurement_layouts(
    view: &DocumentView,
    geometry: &[GeometryEvaluation],
    measurements: &[MeasurementEvaluation],
) -> BTreeMap<String, ObjectLayout> {
    let basis_points = BasisPoints::new(view, geometry);
    let by_id: BTreeMap<String, &MeasurementEvaluation> = measurements
        .iter()
        .map(|evaluation| (evaluation.object.to_string(), evaluation))
        .collect();
    let mut layouts = BTreeMap::new();
    for object in &view.scene.objects {
        let SceneObjectView::Measurement {
            id,
            measurement,
            basis,
            label_offset,
            color,
            ..
        } = object
        else {
            continue;
        };
        let Some(evaluation) = by_id.get(id.as_str()) else {
            continue;
        };
        let points: Option<Vec<Point>> = basis
            .iter()
            .map(|entry| basis_points.point(entry))
            .collect();
        let Some(connector) = points else {
            continue;
        };
        let Some(before_offset) = label_anchor(*measurement, &connector) else {
            continue;
        };
        let anchor = geometry::rounded(Point {
            x: before_offset.x + label_offset.dx,
            y: before_offset.y + label_offset.dy,
        });
        if !anchor.x.is_finite() || !anchor.y.is_finite() {
            continue;
        }
        let (shown, text) = label_text(*measurement, &evaluation.d2, &evaluation.d3);
        let Some(bounds) = caption::centred_reservation(
            anchor,
            &text,
            view.settings.label_size_pt,
            view.settings.label_font,
        ) else {
            continue;
        };
        layouts.insert(
            id.clone(),
            ObjectLayout::Measurement {
                id: id.clone(),
                measurement: *measurement,
                shown,
                text,
                anchor,
                bounds,
                marks: scene::rounded(&connector_marks(&connector)),
                color: color.clone(),
            },
        );
    }
    layouts
}

/// The connector through `points` in basis order: one segment between each two consecutive points.
fn connector_marks(points: &[Point]) -> Vec<GraphicMark> {
    points
        .iter()
        .zip(points.iter().skip(1))
        .map(|(from, to)| scene::segment(*from, *to))
        .collect()
}

/// The label anchor before `label_offset` (D2). A distance is at the midpoint of its two points. An
/// angle with a basis [A, V, B] is at V plus `ANGLE_LABEL_DISTANCE_PT` along the bisector of VA and
/// VB, and an angle with two points (a line or a plane pair) is at their midpoint. A dihedral is at
/// the midpoint of B and C. None for any other shape, which `Measurement::validate` rules out.
fn label_anchor(kind: MeasurementKindDto, points: &[Point]) -> Option<Point> {
    match (kind, points) {
        (MeasurementKindDto::Angle, [a, v, b]) => Some(vertex_anchor(*a, *v, *b)),
        (MeasurementKindDto::Dihedral, [_, b, c, _]) => Some(geometry::midpoint(*b, *c)),
        (MeasurementKindDto::Distance | MeasurementKindDto::Angle, [a, b]) => {
            Some(geometry::midpoint(*a, *b))
        }
        _ => None,
    }
}

/// V plus `ANGLE_LABEL_DISTANCE_PT` along the unit bisector of VA and VB. If an arm or the sum of
/// the two unit arms is no longer than `GEOMETRY_TOLERANCE` (a zero arm, or a straight angle), the
/// bisector is undefined and the anchor is `ANGLE_LABEL_DISTANCE_PT` above V, at a smaller page y,
/// since page y grows downwards.
fn vertex_anchor(a: Point, v: Point, b: Point) -> Point {
    let to_a = geometry::normalise(a.x - v.x, a.y - v.y, GEOMETRY_TOLERANCE);
    let to_b = geometry::normalise(b.x - v.x, b.y - v.y, GEOMETRY_TOLERANCE);
    let bisector = match (to_a, to_b) {
        (Some((ax, ay)), Some((bx, by))) => {
            geometry::normalise(ax + bx, ay + by, GEOMETRY_TOLERANCE)
        }
        _ => None,
    };
    match bisector {
        Some((x, y)) => Point {
            x: v.x + x * ANGLE_LABEL_DISTANCE_PT,
            y: v.y + y * ANGLE_LABEL_DISTANCE_PT,
        },
        None => Point {
            x: v.x,
            y: v.y - ANGLE_LABEL_DISTANCE_PT,
        },
    }
}

/// The label text (D2): the 3D value when the 3D state is ok, else the 2D value followed by " (2D)"
/// when the 2D state is ok, else "n/a".
fn label_text(
    kind: MeasurementKindDto,
    d2: &MeasurementSpace,
    d3: &MeasurementSpace,
) -> (MeasurementShown, String) {
    if let Some(value) = ok_value(d3) {
        return (MeasurementShown::ThreeD, formatted(kind, value));
    }
    if let Some(value) = ok_value(d2) {
        return (
            MeasurementShown::TwoD,
            format!("{} (2D)", formatted(kind, value)),
        );
    }
    (MeasurementShown::NotShown, "n/a".to_owned())
}

/// A space's value when its state is ok and the value is finite.
fn ok_value(space: &MeasurementSpace) -> Option<f64> {
    match (space.state, space.value) {
        (GeometryState::Ok, Some(value)) if value.is_finite() => Some(value),
        _ => None,
    }
}

/// The value as its label reads (D2): a distance with 2 decimals then a space and the angstrom sign
/// (U+00C5), an angle or a dihedral with 1 decimal then the degree sign (U+00B0). Rust's fixed
/// precision rounds the exact binary value, ties to even. A negative zero result is written
/// without its sign, and any other negative value keeps the ASCII hyphen-minus.
fn formatted(kind: MeasurementKindDto, value: f64) -> String {
    let (number, suffix) = match kind {
        MeasurementKindDto::Distance => (format!("{value:.2}"), " \u{00C5}"),
        MeasurementKindDto::Angle | MeasurementKindDto::Dihedral => {
            (format!("{value:.1}"), "\u{00B0}")
        }
    };
    format!("{}{suffix}", unsigned_zero(number))
}

/// `number` without its sign when it is a negative zero ("-0.00", "-0.0"); any other number is
/// returned unchanged.
fn unsigned_zero(number: String) -> String {
    match number.strip_prefix('-') {
        Some(digits) if digits.chars().all(|c| c == '0' || c == '.') => digits.to_owned(),
        _ => number,
    }
}
