//! The layout of a drawing's graphics, images, symbols, orbitals, geometry objects and
//! measurements, in unrounded pt, except that a geometry object's marks, and a measurement's marks
//! and label anchor, are rounded to the hundredth as laid out.
//! Each function mirrors one rule of the web editor in `apps/web/src/editor/`
//! (`structure-canvas.tsx`, `graphic-line-width.ts`, `scene-image.tsx`), named in its doc comment.
//! A symbol's, an orbital's, a geometry object's and a measurement's marks come from `symbol.rs`,
//! `orbital.rs`, `geometry_marks.rs` and `measurement_marks.rs`, which have no canvas rule. The
//! writer rounds these numbers and writes markup.

use serde::Serialize;

use super::geometry::{self, LabelBox, Point};
use crate::contract::{GeometryKindDto, GraphicStyleDto, ImageCropView, MeasurementKindDto};
use crate::{
    ArrowHeadDto, ArrowStyleDto, ArrowVariantDto, GraphicShapeDto, ImageOrientationView,
    PositionView,
};

/// One primitive of a graphic, in the order it is painted (`SceneGraphic`,
/// `scene-graphic.tsx`, which paints this layout). A head is filled as well as stroked
/// (`structure-canvas.tsx:1204`); a rectangle, an ellipse or a polygon is filled only when its
/// graphic stores a fill, and a line, an open head and a cubic are stroked only.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum GraphicMark {
    /// A straight segment: a line, or an arrow's shaft from its first point to its tip.
    Line { x1: f64, y1: f64, x2: f64, y2: f64 },
    /// A filled head: a full head is the tip and its two base corners (right, left); a half head is
    /// the tip, the base corner on its side and the axis point tip - 6u.
    Head { points: Vec<Point> },
    /// An unfilled chevron stroked corner-tip-corner: the right base corner, the tip, the left base
    /// corner.
    OpenHead { points: Vec<Point> },
    /// An axis-aligned rectangle: its top-left corner and its size.
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
    /// An axis-aligned ellipse: its centre and its half extents.
    Ellipse { cx: f64, cy: f64, rx: f64, ry: f64 },
    /// A closed outline through its vertices in stored order. No vertex is added to close it.
    Polygon { points: Vec<Point> },
    /// A cubic Bézier through its start, its two controls and its end, in stored order.
    Cubic { points: Vec<Point> },
}

/// Which value a measurement label shows (P37 S3b, lead decision D2): the 3D value when the 3D
/// state is ok, else the 2D value marked " (2D)" when the 2D state is ok, else "n/a".
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum MeasurementShown {
    /// The 3D value.
    #[serde(rename = "3d")]
    ThreeD,
    /// The 2D value, marked " (2D)".
    #[serde(rename = "2d")]
    TwoD,
    /// No value: the label reads "n/a".
    #[serde(rename = "none")]
    NotShown,
}

/// One object of a drawing, in paint order (`structure-canvas.tsx:1056-1088`). A group draws
/// nothing, and a caption outside the drawn character set has no entry. A geometry object without
/// marks has no entry either, and so has a measurement with no computable 2D point.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ObjectLayout {
    /// An instance: the drawing of the `InstanceLayout` with this id.
    Instance { id: String },
    /// A graphic, with its stroke width in pt, its marks and its stored style.
    Graphic {
        id: String,
        width: f64,
        marks: Vec<GraphicMark>,
        /// The stored style, null for the default: the canvas then paints the theme foreground, the
        /// drawing #000000. Dash and fill change no geometry.
        style: Option<GraphicStyleDto>,
    },
    /// An image's displayed rectangle in pt, the orientation its stored PNG is drawn with in it and
    /// its crop: the canvas draws only the crop region in the box (`scene-image.tsx`). Its bytes
    /// are not laid out.
    Image {
        id: String,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        orientation: ImageOrientationView,
        /// The part of the stored PNG drawn in the box, in its pixels before orientation; null
        /// draws the whole PNG (chemifree-scene-11).
        crop: Option<ImageCropView>,
    },
    /// A caption in the drawn character set: its runs and the box it reserves (`caption.rs`).
    Caption(super::caption::CaptionLayout),
    /// A scientific symbol: its marks in page coordinates and its stored colour, null for the
    /// default (the canvas then paints the theme foreground, the drawing #000000).
    Symbol {
        id: String,
        marks: Vec<super::symbol::SymbolMark>,
        color: Option<String>,
    },
    /// An orbital (P36 S4a): its closed paths in page coordinates, in paint order, and its stored
    /// colour, null for the default (the canvas paints the theme foreground, the drawing #000000).
    Orbital {
        id: String,
        marks: Vec<super::orbital::OrbitalMark>,
        color: Option<String>,
        /// The box of the ink (`orbital_marks`); a layout detail that the wire does not carry.
        #[serde(skip)]
        ink: Option<super::orbital::InkBox>,
    },
    /// A geometry object (P37 S2a2): its kind, the evaluation state its marks follow (the 2D state
    /// of a centroid, point_at_distance, point_at_fraction or line, the 3D state of a plane or
    /// normal, as `GeometryState::code` names it), its marks in page coordinates rounded to the
    /// hundredth (lines, and one closed polygon for a plane), each stroked `GEOMETRY_STROKE_PT`
    /// wide, and its stored colour, null for the default (the canvas paints the theme foreground,
    /// the drawing #000000). A geometry object with no marks has no entry.
    Geometry {
        id: String,
        geometry: GeometryKindDto,
        state: &'static str,
        marks: Vec<GraphicMark>,
        color: Option<String>,
    },
    /// A measurement (P37 S3b): its kind, the value its label shows and the label text, the label
    /// anchor (the centre of the label box, `label_offset` included, rounded to the hundredth), the
    /// reserved label box, the dashed connector as line marks in basis order rounded to the
    /// hundredth (each mark starts where the one before ends, so they draw as one polyline), and
    /// its stored colour, null for the default (the canvas paints the theme foreground, the drawing
    /// #000000).
    Measurement {
        id: String,
        measurement: MeasurementKindDto,
        shown: MeasurementShown,
        text: String,
        anchor: Point,
        /// The reserved label box, written as `box`. It is a reservation, not ink.
        #[serde(rename = "box")]
        bounds: LabelBox,
        marks: Vec<GraphicMark>,
        color: Option<String>,
    },
}

/// The length of a graphic arrow's head, measured back along the shaft from the tip, in pt. It is
/// not scaled by the line width (`structure-canvas.tsx:1184`).
const GRAPHIC_ARROW_LENGTH: f64 = 6.0;
/// Half the width of a graphic arrow's head, in pt (`structure-canvas.tsx:1184`).
const GRAPHIC_ARROW_HALF_WIDTH: f64 = 3.0;
/// How far each shaft of an equilibrium arrow lies on either side of the arrow's line, in pt. This
/// is Chemifree's policy, not a canvas rule, and it is not scaled by the line width.
const EQUILIBRIUM_OFFSET: f64 = 1.5;
/// How far each shaft of a retrosynthetic arrow lies on either side of the arrow's line, in pt
/// (Chemifree policy).
const RETROSYNTHETIC_OFFSET: f64 = 2.0;
/// How far back from its tip each shaft of a retrosynthetic arrow stops, in pt, along the arrow's
/// direction (Chemifree policy).
const RETROSYNTHETIC_SHAFT_INSET: f64 = 2.4;
/// Half the width of a retrosynthetic arrow's open chevron, in pt (Chemifree policy).
const RETROSYNTHETIC_HALF_WIDTH: f64 = 5.0;
/// The stroke width of every geometry-object mark, in pt (P37 S2a2). It is fixed: neither the
/// document's line width nor its bond length scales it.
pub(super) const GEOMETRY_STROKE_PT: f64 = 0.8;
/// The stroke width of a measurement connector, in pt (P37 S3b, lead decision D1). It is fixed.
pub(super) const MEASUREMENT_STROKE_PT: f64 = 0.8;

/// The marks of a graphic of `shape` through `points`, in paint order, as `SceneGraphic` draws
/// them (`scene-graphic.tsx`, which paints this layout):
///
/// - A line is one `Line` from its first point to its second (`structure-canvas.tsx:1200-1202`).
/// - An arrow is a `Line` as its shaft from its first point to its tip, then the heads that its
///   style asks for (`arrow_marks`). Without a style it has a full `Head` at the tip, as the canvas
///   draws it (`structure-canvas.tsx:1180-1184, 1204`).
/// - A rectangle is one `Rect` from the smaller corner and the absolute size of the corners
///   (`structure-canvas.tsx:1185`).
/// - An ellipse is one `Ellipse` centred between its corners, with half their absolute differences
///   as its radii (`structure-canvas.tsx:1187-1188`).
/// - A polygon is one `Polygon` through its vertices in stored order
///   (`structure-canvas.tsx:1171-1177`, `polygon.ts:21-25`).
/// - A spline is one `Cubic` through its four points in stored order, with no evaluation
///   (`structure-canvas.tsx:1161-1169`, `spline.ts:13-17`), then the heads that its style asks for
///   at its two ends (`spline_heads`).
///
/// The open and half heads and the arrow variants are Chemifree's policy, not canvas rules, and
/// `arrow` is ignored by every other shape.
///
/// A point count that `shape` does not admit draws nothing, so the result is empty: two points for
/// a line, arrow, rectangle or ellipse, four for a spline, and at least three for a polygon. The
/// domain rejects such a graphic (`Graphic::validate`, crates/domain/src/scene.rs:92-100), so an
/// empty list is unreachable from a document; it only keeps the renderer total for a hand-made
/// view.
#[must_use]
pub(super) fn graphic_marks(
    shape: GraphicShapeDto,
    points: &[PositionView],
    arrow: Option<ArrowStyleDto>,
) -> Vec<GraphicMark> {
    let stored: Vec<Point> = points.iter().map(to_point).collect();
    match (shape, stored.as_slice()) {
        (GraphicShapeDto::Line, &[from, to]) => vec![segment(from, to)],
        (GraphicShapeDto::Arrow, &[from, tip]) => arrow_marks(from, tip, arrow),
        (GraphicShapeDto::Rectangle, &[first, second]) => vec![GraphicMark::Rect {
            x: first.x.min(second.x),
            y: first.y.min(second.y),
            width: (first.x - second.x).abs(),
            height: (first.y - second.y).abs(),
        }],
        (GraphicShapeDto::Ellipse, &[first, second]) => vec![GraphicMark::Ellipse {
            cx: (first.x + second.x) / 2.0,
            cy: (first.y + second.y) / 2.0,
            rx: (first.x - second.x).abs() / 2.0,
            ry: (first.y - second.y).abs() / 2.0,
        }],
        (GraphicShapeDto::Polygon, [_, _, _, ..]) => vec![GraphicMark::Polygon { points: stored }],
        (GraphicShapeDto::Spline, &[start, first, second, end]) => {
            let mut marks = vec![GraphicMark::Cubic { points: stored }];
            marks.extend(spline_heads([start, first, second, end], arrow));
            marks
        }
        // Every shape is listed, so that a new shape must decide its point count here.
        (
            GraphicShapeDto::Line
            | GraphicShapeDto::Arrow
            | GraphicShapeDto::Rectangle
            | GraphicShapeDto::Ellipse
            | GraphicShapeDto::Polygon
            | GraphicShapeDto::Spline,
            _,
        ) => Vec::new(),
    }
}

/// The marks as the writer writes them: each number of each mark rounded to the hundredth by
/// `geometry::round2`, one number at a time, as `svg/writer.rs` writes it. A rectangle's corner and
/// size are rounded apart, not its far corner, because the browser adds them.
#[must_use]
pub(super) fn rounded(marks: &[GraphicMark]) -> Vec<GraphicMark> {
    marks
        .iter()
        .map(|mark| match mark {
            GraphicMark::Line { x1, y1, x2, y2 } => GraphicMark::Line {
                x1: geometry::round2(*x1),
                y1: geometry::round2(*y1),
                x2: geometry::round2(*x2),
                y2: geometry::round2(*y2),
            },
            GraphicMark::Head { points } => GraphicMark::Head {
                points: rounded_points(points),
            },
            GraphicMark::OpenHead { points } => GraphicMark::OpenHead {
                points: rounded_points(points),
            },
            GraphicMark::Rect {
                x,
                y,
                width,
                height,
            } => GraphicMark::Rect {
                x: geometry::round2(*x),
                y: geometry::round2(*y),
                width: geometry::round2(*width),
                height: geometry::round2(*height),
            },
            GraphicMark::Ellipse { cx, cy, rx, ry } => GraphicMark::Ellipse {
                cx: geometry::round2(*cx),
                cy: geometry::round2(*cy),
                rx: geometry::round2(*rx),
                ry: geometry::round2(*ry),
            },
            GraphicMark::Polygon { points } => GraphicMark::Polygon {
                points: rounded_points(points),
            },
            GraphicMark::Cubic { points } => GraphicMark::Cubic {
                points: rounded_points(points),
            },
        })
        .collect()
}

/// Each point with both coordinates rounded by `geometry::rounded`.
fn rounded_points(points: &[Point]) -> Vec<Point> {
    points.iter().copied().map(geometry::rounded).collect()
}

/// The box that the ink of `marks` covers, as `(min x, min y, max x, max y)` in pt, or `None` when
/// there are no marks. A line contributes its two ends, a head, an open head or a polygon its
/// vertices, a rectangle its two corners, an ellipse the corners of its bounding box, and a cubic
/// its four points. A cubic's control hull is covered, as the canvas's Fit covers it
/// (`structure-canvas.tsx:418`). The box then grows by `width / 2` on every side, which is the
/// stroke's exact reach for every mark but a cubic; for a cubic it only contains the stroke.
#[must_use]
pub(super) fn ink(marks: &[GraphicMark], width: f64) -> Option<(f64, f64, f64, f64)> {
    let mut edges: Option<(f64, f64, f64, f64)> = None;
    let mut include = |point: Point| {
        edges = Some(match edges {
            None => (point.x, point.y, point.x, point.y),
            Some((left, top, right, bottom)) => (
                left.min(point.x),
                top.min(point.y),
                right.max(point.x),
                bottom.max(point.y),
            ),
        });
    };
    for mark in marks {
        match mark {
            GraphicMark::Line { x1, y1, x2, y2 } => {
                include(Point { x: *x1, y: *y1 });
                include(Point { x: *x2, y: *y2 });
            }
            GraphicMark::Head { points }
            | GraphicMark::OpenHead { points }
            | GraphicMark::Polygon { points }
            | GraphicMark::Cubic { points } => {
                for point in points {
                    include(*point);
                }
            }
            GraphicMark::Rect {
                x,
                y,
                width: rect_width,
                height: rect_height,
            } => {
                include(Point { x: *x, y: *y });
                include(Point {
                    x: *x + *rect_width,
                    y: *y + *rect_height,
                });
            }
            GraphicMark::Ellipse { cx, cy, rx, ry } => {
                include(Point {
                    x: *cx - *rx,
                    y: *cy - *ry,
                });
                include(Point {
                    x: *cx + *rx,
                    y: *cy + *ry,
                });
            }
        }
    }
    let (left, top, right, bottom) = edges?;
    let half = width / 2.0;
    Some((left - half, top - half, right + half, bottom + half))
}

/// The box `object` covers in the view box, as `(min x, min y, max x, max y)` in pt, or `None`
/// when it covers no ink of its own. A graphic's and an image's numbers are the rounded ones the
/// writer writes, so the view box holds what is drawn, not the layout's unrounded numbers. A
/// caption's box is a reservation the writer does not write, so the layout's numbers are used.
#[must_use]
pub(super) fn object_ink(object: &ObjectLayout) -> Option<(f64, f64, f64, f64)> {
    match object {
        // An instance's atoms and labels are counted in `view_box_of`, from `layout.instances`.
        ObjectLayout::Instance { .. } => None,
        // `graphic_block` and `mark_element` write each number rounded to the hundredth, so the
        // view box must hold the ink of the rounded marks, at the rounded width.
        ObjectLayout::Graphic { width, marks, .. } => {
            ink(&rounded(marks), geometry::round2(*width))
        }
        // `image_element` writes each of these rounded to the hundredth, so the view box must
        // hold the rounded rectangle, not the unrounded one.
        ObjectLayout::Image {
            x,
            y,
            width,
            height,
            ..
        } => {
            let left = geometry::round2(*x);
            let top = geometry::round2(*y);
            Some((
                left,
                top,
                left + geometry::round2(*width),
                top + geometry::round2(*height),
            ))
        }
        // The reserved box is not written, so it is not rounded. `view_box_of` moves the union's
        // edges outward to the hundredth, so the view box holds the box as the layout gives it.
        ObjectLayout::Caption(caption) => {
            let bounds = caption.bounds;
            Some((
                bounds.x,
                bounds.y,
                bounds.x + bounds.width,
                bounds.y + bounds.height,
            ))
        }
        // `symbol_block` writes each number rounded to the hundredth, so `symbol_ink` takes the box
        // of the rounded marks.
        ObjectLayout::Symbol { marks, .. } => super::symbol::symbol_ink(marks),
        // `orbital_marks` took the box of the numbers as drawn, rounded to the hundredth.
        ObjectLayout::Orbital { ink, .. } => *ink,
        // `geometry_block` writes each number rounded to the hundredth at the fixed width, so the
        // view box holds the ink of the rounded marks grown by half that width.
        ObjectLayout::Geometry { marks, .. } => ink(marks, geometry::round2(GEOMETRY_STROKE_PT)),
        // `measurement_block` writes the rounded connector at the fixed width. The label box is a
        // reservation the writer does not write, so its layout numbers are used, as a caption's
        // are.
        ObjectLayout::Measurement { marks, bounds, .. } => {
            let (left, top, right, bottom) = (
                bounds.x,
                bounds.y,
                bounds.x + bounds.width,
                bounds.y + bounds.height,
            );
            Some(match ink(marks, geometry::round2(MEASUREMENT_STROKE_PT)) {
                Some((l, t, r, b)) => (l.min(left), t.min(top), r.max(right), b.max(bottom)),
                None => (left, top, right, bottom),
            })
        }
    }
}

/// The stroke width of a graphic: its own override, or else the document's line width. A missing or
/// null override inherits the document setting (`graphicLineWidth`, `graphic-line-width.ts:5-7`,
/// given `settingsOf(document).line_width_pt` at `structure-canvas.tsx:1079`).
#[must_use]
pub(super) fn effective_width(line_width_pt: Option<f64>, document: f64) -> f64 {
    line_width_pt.unwrap_or(document)
}

/// The marks of an arrow whose shaft runs from `from` to `tip`, in the style `arrow` gives, or in
/// the default style (a full head at the tip) when it is `None`. A shaft with no length draws only
/// itself, whatever the style, because a head has no direction there (`structure-canvas.tsx:1181`).
/// A non-single variant ignores `start` and `end`, which the domain requires to be `none`.
///
/// The variants are Chemifree's policy, with no canvas rule to mirror: a resonance arrow has a full
/// head at each end; an equilibrium arrow has two shafts, each with a half head that points
/// outward; a retrosynthetic arrow has two shafts that stop short of the tip and an open chevron at
/// the tip.
fn arrow_marks(from: Point, tip: Point, arrow: Option<ArrowStyleDto>) -> Vec<GraphicMark> {
    let style = arrow.unwrap_or(ArrowStyleDto {
        start: ArrowHeadDto::None,
        end: ArrowHeadDto::Full,
        variant: ArrowVariantDto::Single,
    });
    let Some(u) = unit(from, tip) else {
        return vec![segment(from, tip)];
    };
    match style.variant {
        ArrowVariantDto::Single => {
            let mut marks = vec![segment(from, tip)];
            marks.extend(head_mark(style.start, from, reversed(u)));
            marks.extend(head_mark(style.end, tip, u));
            marks
        }
        ArrowVariantDto::Resonance => {
            let mut marks = vec![segment(from, tip)];
            marks.extend(head_mark(ArrowHeadDto::Full, from, reversed(u)));
            marks.extend(head_mark(ArrowHeadDto::Full, tip, u));
            marks
        }
        ArrowVariantDto::Equilibrium => {
            // Each shaft lies on one side of the line, and each head points away from the line.
            let left_from = offset(from, EQUILIBRIUM_OFFSET, u);
            let left_tip = offset(tip, EQUILIBRIUM_OFFSET, u);
            let right_from = offset(from, -EQUILIBRIUM_OFFSET, u);
            let right_tip = offset(tip, -EQUILIBRIUM_OFFSET, u);
            let mut marks = vec![segment(left_from, left_tip)];
            marks.extend(head_mark(ArrowHeadDto::HalfLeft, left_tip, u));
            marks.push(segment(right_from, right_tip));
            marks.extend(head_mark(ArrowHeadDto::HalfLeft, right_from, reversed(u)));
            marks
        }
        ArrowVariantDto::Retrosynthetic => {
            let shaft_end = Point {
                x: tip.x - RETROSYNTHETIC_SHAFT_INSET * u.0,
                y: tip.y - RETROSYNTHETIC_SHAFT_INSET * u.1,
            };
            let (right, left, _) =
                head_corners(tip, u, GRAPHIC_ARROW_LENGTH, RETROSYNTHETIC_HALF_WIDTH);
            let left_from = offset(from, RETROSYNTHETIC_OFFSET, u);
            let left_end = offset(shaft_end, RETROSYNTHETIC_OFFSET, u);
            let right_from = offset(from, -RETROSYNTHETIC_OFFSET, u);
            let right_end = offset(shaft_end, -RETROSYNTHETIC_OFFSET, u);
            vec![
                segment(left_from, left_end),
                segment(right_from, right_end),
                GraphicMark::OpenHead {
                    points: vec![right, tip, left],
                },
            ]
        }
    }
}

/// The marks of the heads at the two ends of a spline through `controls` (its first point, its two
/// controls and its last point), in the style `arrow` gives, or none when there is no arrow. Each
/// head sits on its end and points along the spline's tangent there: the start head from the first
/// control toward the first point, and the end head from the second control toward the last point.
/// When that control coincides with its end, the direction falls back to the next point along the
/// spline (the second control, then the far end), and an end with no direction at all draws no
/// head. A spline draws its variant as single, the only variant the domain admits for it.
fn spline_heads(controls: [Point; 4], arrow: Option<ArrowStyleDto>) -> Vec<GraphicMark> {
    let Some(style) = arrow else {
        return Vec::new();
    };
    let [start, first, second, end] = controls;
    let start_direction = unit(first, start)
        .or_else(|| unit(second, start))
        .or_else(|| unit(end, start));
    let end_direction = unit(second, end)
        .or_else(|| unit(first, end))
        .or_else(|| unit(start, end));
    let mut marks = Vec::new();
    marks.extend(start_direction.and_then(|direction| head_mark(style.start, start, direction)));
    marks.extend(end_direction.and_then(|direction| head_mark(style.end, end, direction)));
    marks
}

/// The head of kind `head` whose tip is `tip` and whose direction is `u`, or `None` when the end
/// has no head. A full head is filled and has its two base corners; a half head is filled with one
/// base corner and the axis point; an open head is an unfilled chevron. Every head is
/// `GRAPHIC_ARROW_LENGTH` long and `GRAPHIC_ARROW_HALF_WIDTH` wide, and none is scaled by the line
/// width.
fn head_mark(head: ArrowHeadDto, tip: Point, u: (f64, f64)) -> Option<GraphicMark> {
    if head == ArrowHeadDto::None {
        return None;
    }
    let (right, left, axis) = head_corners(tip, u, GRAPHIC_ARROW_LENGTH, GRAPHIC_ARROW_HALF_WIDTH);
    match head {
        ArrowHeadDto::None => None,
        ArrowHeadDto::Full => Some(GraphicMark::Head {
            points: vec![tip, right, left],
        }),
        ArrowHeadDto::HalfLeft => Some(GraphicMark::Head {
            points: vec![tip, left, axis],
        }),
        ArrowHeadDto::HalfRight => Some(GraphicMark::Head {
            points: vec![tip, right, axis],
        }),
        ArrowHeadDto::Open => Some(GraphicMark::OpenHead {
            points: vec![right, tip, left],
        }),
    }
}

/// The right base corner, the left base corner and the axis point of a head whose tip is `tip` and
/// whose direction is `u`. The axis point is `length` back from the tip along `u`, and the corners
/// lie `half_width` to either side of it. The left side is the one toward the normal `(uy, -ux)`,
/// so a head pointing right on the page has its left corner above its tip.
fn head_corners(tip: Point, u: (f64, f64), length: f64, half_width: f64) -> (Point, Point, Point) {
    let (ux, uy) = u;
    let right = Point {
        x: tip.x - ux * length - uy * half_width,
        y: tip.y - uy * length + ux * half_width,
    };
    let left = Point {
        x: tip.x - ux * length + uy * half_width,
        y: tip.y - uy * length - ux * half_width,
    };
    let axis = Point {
        x: tip.x - ux * length,
        y: tip.y - uy * length,
    };
    (right, left, axis)
}

/// The unit direction from `from` toward `to`, or `None` when the two points coincide, because a
/// zero-length direction has none. The length may differ from the canvas's `Math.hypot` by one ULP.
fn unit(from: Point, to: Point) -> Option<(f64, f64)> {
    geometry::normalise(to.x - from.x, to.y - from.y, 0.0)
}

/// The polyline through contiguous line marks: the first line's start, then every line's end. A
/// non-line mark contributes nothing.
pub(super) fn connector_points(marks: &[GraphicMark]) -> Vec<Point> {
    let mut points: Vec<Point> = Vec::new();
    for mark in marks {
        if let &GraphicMark::Line { x1, y1, x2, y2 } = mark {
            if points.is_empty() {
                points.push(Point { x: x1, y: y1 });
            }
            points.push(Point { x: x2, y: y2 });
        }
    }
    points
}

/// The point `amount` pt from `point` along the left normal `(uy, -ux)` of the unit direction `u`.
/// A negative amount is on the other side of the line.
fn offset(point: Point, amount: f64, u: (f64, f64)) -> Point {
    Point {
        x: point.x + amount * u.1,
        y: point.y - amount * u.0,
    }
}

/// The unit direction `u` turned round, so that it points from the tip back along the shaft.
fn reversed(u: (f64, f64)) -> (f64, f64) {
    (-u.0, -u.1)
}

/// The straight segment from `from` to `to`.
pub(super) fn segment(from: Point, to: Point) -> GraphicMark {
    GraphicMark::Line {
        x1: from.x,
        y1: from.y,
        x2: to.x,
        y2: to.y,
    }
}

/// A stored position as a layout point.
fn to_point(position: &PositionView) -> Point {
    Point {
        x: position.x,
        y: position.y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(x: f64, y: f64) -> PositionView {
        PositionView { x, y }
    }

    fn point(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    #[test]
    fn an_arrow_head_is_six_long_and_three_wide_at_the_tip() {
        // The head starts 6 pt back from the tip, with its base corners 3 pt either side of
        // the shaft. The horizontal shaft checks the perpendicular's y-component and the
        // vertical one its x-component, so a sign error in either fails one of the directions.
        let cases = [
            (
                [position(0.0, 0.0), position(10.0, 0.0)],
                [point(10.0, 0.0), point(4.0, 3.0), point(4.0, -3.0)],
            ),
            (
                // A longer shaft than the horizontal case, so a head that grows with the shaft
                // cannot match both.
                [position(0.0, 0.0), position(0.0, 20.0)],
                [point(0.0, 20.0), point(-3.0, 14.0), point(3.0, 14.0)],
            ),
        ];
        for (stored, head) in cases {
            let shaft = GraphicMark::Line {
                x1: stored[0].x,
                y1: stored[0].y,
                x2: stored[1].x,
                y2: stored[1].y,
            };
            assert_eq!(
                graphic_marks(GraphicShapeDto::Arrow, &stored, None),
                vec![
                    shaft,
                    GraphicMark::Head {
                        points: head.to_vec(),
                    },
                ],
                "arrow from ({}, {}) to ({}, {})",
                stored[0].x,
                stored[0].y,
                stored[1].x,
                stored[1].y,
            );
        }
    }

    #[test]
    fn a_zero_length_arrow_has_a_shaft_and_no_head() {
        // With both ends equal there is no direction, so an unguarded head would hold NaN.
        // NaN never equals a finite value, so matching the finite expected shaft also shows
        // that every value is finite.
        let stored = [position(5.0, 5.0), position(5.0, 5.0)];
        assert_eq!(
            graphic_marks(GraphicShapeDto::Arrow, &stored, None),
            vec![GraphicMark::Line {
                x1: 5.0,
                y1: 5.0,
                x2: 5.0,
                y2: 5.0,
            }],
            "a zero-length arrow draws its shaft and no head",
        );
    }

    #[test]
    fn a_rectangle_and_ellipse_come_from_either_corner_order() {
        // Every pair spans x 2..8 and y 3..7. The second pair runs backwards on both axes,
        // and the third on x only.
        let corner_pairs = [
            [position(2.0, 3.0), position(8.0, 7.0)],
            [position(8.0, 7.0), position(2.0, 3.0)],
            [position(8.0, 3.0), position(2.0, 7.0)],
        ];
        for corners in corner_pairs {
            assert_eq!(
                graphic_marks(GraphicShapeDto::Rectangle, &corners, None),
                vec![GraphicMark::Rect {
                    x: 2.0,
                    y: 3.0,
                    width: 6.0,
                    height: 4.0,
                }],
                "rectangle with corners ({}, {}) and ({}, {})",
                corners[0].x,
                corners[0].y,
                corners[1].x,
                corners[1].y,
            );
            assert_eq!(
                graphic_marks(GraphicShapeDto::Ellipse, &corners, None),
                vec![GraphicMark::Ellipse {
                    cx: 5.0,
                    cy: 5.0,
                    rx: 3.0,
                    ry: 2.0,
                }],
                "ellipse with corners ({}, {}) and ({}, {})",
                corners[0].x,
                corners[0].y,
                corners[1].x,
                corners[1].y,
            );
        }
    }

    #[test]
    fn a_spline_keeps_its_four_stored_points_in_order() {
        let stored = [
            position(0.0, 0.0),
            position(2.0, 6.0),
            position(5.0, -3.0),
            position(8.0, 1.0),
        ];
        assert_eq!(
            graphic_marks(GraphicShapeDto::Spline, &stored, None),
            vec![GraphicMark::Cubic {
                points: vec![
                    point(0.0, 0.0),
                    point(2.0, 6.0),
                    point(5.0, -3.0),
                    point(8.0, 1.0),
                ],
            }],
            "a spline is one cubic through its four stored points, in stored order",
        );
    }

    #[test]
    fn a_polygon_keeps_its_vertices_in_order_without_a_closing_vertex() {
        let stored = [position(0.0, 0.0), position(10.0, 0.0), position(5.0, 8.0)];
        assert_eq!(
            graphic_marks(GraphicShapeDto::Polygon, &stored, None),
            vec![GraphicMark::Polygon {
                points: vec![point(0.0, 0.0), point(10.0, 0.0), point(5.0, 8.0)],
            }],
            "a polygon keeps its three vertices and adds no closing vertex",
        );
    }

    #[test]
    fn a_graphic_with_the_wrong_point_count_draws_nothing() {
        // Each count below is one that its shape does not admit: two points for a line, arrow,
        // rectangle or ellipse, four for a spline and at least three for a polygon. Such a graphic
        // must draw no marks rather than panic, so it has no ink box either.
        let one = [position(0.0, 0.0)];
        let two = [position(0.0, 0.0), position(10.0, 0.0)];
        let three = [position(0.0, 0.0), position(4.0, 0.0), position(4.0, 3.0)];
        let five = [
            position(0.0, 0.0),
            position(4.0, 0.0),
            position(4.0, 3.0),
            position(8.0, 3.0),
            position(8.0, 6.0),
        ];
        let cases: [(&str, GraphicShapeDto, &[PositionView]); 11] = [
            ("line, 1 point", GraphicShapeDto::Line, &one),
            ("line, 3 points", GraphicShapeDto::Line, &three),
            ("arrow, 1 point", GraphicShapeDto::Arrow, &one),
            ("arrow, 3 points", GraphicShapeDto::Arrow, &three),
            ("rectangle, 1 point", GraphicShapeDto::Rectangle, &one),
            ("rectangle, 3 points", GraphicShapeDto::Rectangle, &three),
            ("ellipse, 1 point", GraphicShapeDto::Ellipse, &one),
            ("ellipse, 3 points", GraphicShapeDto::Ellipse, &three),
            ("spline, 3 points", GraphicShapeDto::Spline, &three),
            ("spline, 5 points", GraphicShapeDto::Spline, &five),
            ("polygon, 2 points", GraphicShapeDto::Polygon, &two),
        ];
        for (name, shape, stored) in cases {
            let marks = graphic_marks(shape, stored, None);
            assert!(marks.is_empty(), "{name} draws nothing, got {marks:?}");
            assert_eq!(ink(&marks, 2.0), None, "{name} has no ink box");
        }
    }

    #[test]
    fn ink_grows_each_mark_by_half_the_line_width() {
        // Boxes are (min x, min y, max x, max y) of each shape's ink, grown by half the width
        // on every side: by 1 at width 2.0 and by 0.25 at width 0.5. The arrow's head reaches
        // y = -3 and y = 3, past the shaft. The spline's controls, not its ends, set the top
        // and the bottom.
        let cases = [
            (
                "a line",
                graphic_marks(
                    GraphicShapeDto::Line,
                    &[position(1.0, 2.0), position(5.0, 6.0)],
                    None,
                ),
                (0.0, 1.0, 6.0, 7.0),
                (0.75, 1.75, 5.25, 6.25),
            ),
            (
                "an arrow",
                graphic_marks(
                    GraphicShapeDto::Arrow,
                    &[position(0.0, 0.0), position(10.0, 0.0)],
                    None,
                ),
                (-1.0, -4.0, 11.0, 4.0),
                (-0.25, -3.25, 10.25, 3.25),
            ),
            (
                "an ellipse",
                graphic_marks(
                    GraphicShapeDto::Ellipse,
                    &[position(2.0, 3.0), position(8.0, 7.0)],
                    None,
                ),
                (1.0, 2.0, 9.0, 8.0),
                (1.75, 2.75, 8.25, 7.25),
            ),
            (
                "a cubic",
                graphic_marks(
                    GraphicShapeDto::Spline,
                    &[
                        position(0.0, 0.0),
                        position(2.0, 6.0),
                        position(5.0, -3.0),
                        position(8.0, 1.0),
                    ],
                    None,
                ),
                (-1.0, -4.0, 9.0, 7.0),
                (-0.25, -3.25, 8.25, 6.25),
            ),
        ];
        for (name, marks, wide, thin) in cases {
            assert_eq!(ink(&marks, 2.0), Some(wide), "{name} at width 2.0");
            assert_eq!(ink(&marks, 0.5), Some(thin), "{name} at width 0.5");
        }
    }

    #[test]
    fn an_explicit_width_overrides_the_document_width_and_none_inherits_it() {
        assert_eq!(
            effective_width(Some(2.0), 0.5),
            2.0,
            "an explicit width wins over a thinner document width",
        );
        assert_eq!(
            effective_width(Some(0.5), 2.0),
            0.5,
            "an explicit width wins over a thicker document width",
        );
        assert_eq!(
            effective_width(None, 2.0),
            2.0,
            "a missing width inherits the document width",
        );
    }

    #[test]
    fn rounded_marks_round_each_number_to_the_hundredth() {
        // Each number is rounded on its own, as the writer writes it. A rectangle's corner and size
        // are rounded apart: x 0.005 and width 0.005 become 0.01 and 0.01, so the browser draws the
        // far edge at 0.02.
        let marks = [
            GraphicMark::Rect {
                x: 0.004,
                y: 1.006,
                width: 10.006,
                height: 2.994,
            },
            GraphicMark::Rect {
                x: 0.005,
                y: 0.0,
                width: 0.005,
                height: 1.0,
            },
            GraphicMark::Ellipse {
                cx: 0.004,
                cy: 1.006,
                rx: 5.006,
                ry: 2.004,
            },
            GraphicMark::Line {
                x1: 0.004,
                y1: -0.004,
                x2: 1.006,
                y2: 1.994,
            },
            GraphicMark::Head {
                points: vec![point(1.006, 0.004), point(-2.994, 3.006)],
            },
            GraphicMark::Polygon {
                points: vec![point(0.004, 0.006), point(4.994, 0.0), point(2.5, 8.004)],
            },
            GraphicMark::Cubic {
                points: vec![
                    point(0.004, 0.0),
                    point(2.0, 6.006),
                    point(5.0, -3.0),
                    point(8.0, 1.004),
                ],
            },
        ];
        let expected = [
            GraphicMark::Rect {
                x: 0.0,
                y: 1.01,
                width: 10.01,
                height: 2.99,
            },
            GraphicMark::Rect {
                x: 0.01,
                y: 0.0,
                width: 0.01,
                height: 1.0,
            },
            GraphicMark::Ellipse {
                cx: 0.0,
                cy: 1.01,
                rx: 5.01,
                ry: 2.0,
            },
            GraphicMark::Line {
                x1: 0.0,
                y1: 0.0,
                x2: 1.01,
                y2: 1.99,
            },
            GraphicMark::Head {
                points: vec![point(1.01, 0.0), point(-2.99, 3.01)],
            },
            GraphicMark::Polygon {
                points: vec![point(0.0, 0.01), point(4.99, 0.0), point(2.5, 8.0)],
            },
            GraphicMark::Cubic {
                points: vec![
                    point(0.0, 0.0),
                    point(2.0, 6.01),
                    point(5.0, -3.0),
                    point(8.0, 1.0),
                ],
            },
        ];
        assert_eq!(
            rounded(&marks),
            expected,
            "each number rounds to the hundredth"
        );
    }
}
