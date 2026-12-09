//! The layout of a scientific symbol (P36 S3a), in unrounded pt: strokes and dots in page
//! coordinates, at a fixed size that the document line width does not scale. render.scene returns
//! it and the web paints it (`scene-symbol.tsx`); the writer rounds it.

use serde::Serialize;

use super::geometry::{self, Point};
use super::label::{DOT_PAIR_OFFSET, DOT_RADIUS};
use crate::PositionView;
use crate::contract::SymbolKindDto;

/// One primitive of a symbol, in paint order.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum SymbolMark {
    /// A stroked segment with butt caps.
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        width: f64,
    },
    /// An unfilled stroked circle.
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        width: f64,
    },
    /// A filled dot with no stroke.
    Dot { cx: f64, cy: f64, r: f64 },
}

/// The stroke of a plus, a minus and a dagger, in pt. It is Chemifree's policy, not scaled by the
/// document line width.
const STROKE: f64 = 1.0;
/// The stroke of a circled plus or minus, in pt (Chemifree policy).
const CIRCLED_STROKE: f64 = 0.8;
/// The half length of a plus or minus arm, in pt (Chemifree policy).
const ARM: f64 = 3.0;
/// The half length of the inner sign of a circled plus or minus, in pt (Chemifree policy).
const CIRCLED_ARM: f64 = 2.5;
/// The radius of the circle of a circled plus or minus, in pt (Chemifree policy).
const CIRCLE_RADIUS: f64 = 4.5;
/// The half length of a dagger's stem, in pt (Chemifree policy).
const DAGGER_HALF: f64 = 5.0;
/// The y of a dagger's crossbar, in pt, above the centre (Chemifree policy).
const DAGGER_BAR_Y: f64 = -2.0;
/// The half length of a dagger's crossbar, in pt (Chemifree policy).
const DAGGER_BAR_HALF: f64 = 2.5;

/// The marks of `symbol` centred on `position` and turned `angle_deg` clockwise on screen, in paint
/// order. A plus draws its horizontal arm first, a circled sign draws its circle before its inner
/// sign, a lone pair draws its left dot first, and a dagger draws its stem before its crossbar.
#[must_use]
pub(super) fn symbol_marks(
    symbol: SymbolKindDto,
    position: PositionView,
    angle_deg: f64,
) -> Vec<SymbolMark> {
    let (sin, cos) = turn(angle_deg);
    // A local point, with +y down and the origin at the position, in page coordinates.
    let at = |local_x: f64, local_y: f64| Point {
        x: position.x + local_x * cos - local_y * sin,
        y: position.y + local_x * sin + local_y * cos,
    };
    let segment = |from: Point, to: Point, width: f64| SymbolMark::Line {
        x1: from.x,
        y1: from.y,
        x2: to.x,
        y2: to.y,
        width,
    };
    let ring = |centre: Point, r: f64, width: f64| SymbolMark::Circle {
        cx: centre.x,
        cy: centre.y,
        r,
        width,
    };
    let dot = |centre: Point| SymbolMark::Dot {
        cx: centre.x,
        cy: centre.y,
        r: DOT_RADIUS,
    };
    match symbol {
        SymbolKindDto::Plus => vec![
            segment(at(-ARM, 0.0), at(ARM, 0.0), STROKE),
            segment(at(0.0, -ARM), at(0.0, ARM), STROKE),
        ],
        SymbolKindDto::Minus => vec![segment(at(-ARM, 0.0), at(ARM, 0.0), STROKE)],
        SymbolKindDto::CircledPlus => vec![
            ring(at(0.0, 0.0), CIRCLE_RADIUS, CIRCLED_STROKE),
            segment(at(-CIRCLED_ARM, 0.0), at(CIRCLED_ARM, 0.0), CIRCLED_STROKE),
            segment(at(0.0, -CIRCLED_ARM), at(0.0, CIRCLED_ARM), CIRCLED_STROKE),
        ],
        SymbolKindDto::CircledMinus => vec![
            ring(at(0.0, 0.0), CIRCLE_RADIUS, CIRCLED_STROKE),
            segment(at(-CIRCLED_ARM, 0.0), at(CIRCLED_ARM, 0.0), CIRCLED_STROKE),
        ],
        SymbolKindDto::Radical => vec![dot(at(0.0, 0.0))],
        SymbolKindDto::LonePair => vec![
            dot(at(-DOT_PAIR_OFFSET, 0.0)),
            dot(at(DOT_PAIR_OFFSET, 0.0)),
        ],
        SymbolKindDto::Dagger => vec![
            segment(at(0.0, -DAGGER_HALF), at(0.0, DAGGER_HALF), STROKE),
            segment(
                at(-DAGGER_BAR_HALF, DAGGER_BAR_Y),
                at(DAGGER_BAR_HALF, DAGGER_BAR_Y),
                STROKE,
            ),
        ],
    }
}

/// The sine and cosine of a clockwise turn of `angle_deg` on screen. The quarter turns are exact, so
/// a symbol turned by one has no rounding noise in its coordinates.
pub(super) fn turn(angle_deg: f64) -> (f64, f64) {
    match angle_deg {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        _ => angle_deg.to_radians().sin_cos(),
    }
}

/// The box that the ink of `marks` covers, as `(min x, min y, max x, max y)` in pt, or `None` when
/// there are no marks. Each mark's box is taken from its numbers rounded as the writer writes them
/// (`mark_box`), so the view box holds what is drawn.
#[must_use]
pub(super) fn symbol_ink(marks: &[SymbolMark]) -> Option<(f64, f64, f64, f64)> {
    let mut edges: Option<(f64, f64, f64, f64)> = None;
    for mark in marks {
        let (left, top, right, bottom) = mark_box(mark);
        edges = Some(match edges {
            None => (left, top, right, bottom),
            Some((min_x, min_y, max_x, max_y)) => (
                min_x.min(left),
                min_y.min(top),
                max_x.max(right),
                max_y.max(bottom),
            ),
        });
    }
    edges
}

/// The box of one mark, as `(min x, min y, max x, max y)`. Every coordinate, radius and width is
/// rounded to the hundredth first. A line's box is its two ends grown by half its width on every
/// side, which holds its butt-capped ink at any turn; a circle's is its centre grown by its radius
/// and half its width; a dot's is its centre grown by its radius.
fn mark_box(mark: &SymbolMark) -> (f64, f64, f64, f64) {
    match mark {
        SymbolMark::Line {
            x1,
            y1,
            x2,
            y2,
            width,
        } => {
            let half = geometry::round2(*width) / 2.0;
            let (x1, y1) = (geometry::round2(*x1), geometry::round2(*y1));
            let (x2, y2) = (geometry::round2(*x2), geometry::round2(*y2));
            (
                x1.min(x2) - half,
                y1.min(y2) - half,
                x1.max(x2) + half,
                y1.max(y2) + half,
            )
        }
        SymbolMark::Circle { cx, cy, r, width } => {
            let reach = geometry::round2(*r) + geometry::round2(*width) / 2.0;
            let (cx, cy) = (geometry::round2(*cx), geometry::round2(*cy));
            (cx - reach, cy - reach, cx + reach, cy + reach)
        }
        SymbolMark::Dot { cx, cy, r } => {
            let reach = geometry::round2(*r);
            let (cx, cy) = (geometry::round2(*cx), geometry::round2(*cy));
            (cx - reach, cy - reach, cx + reach, cy + reach)
        }
    }
}
