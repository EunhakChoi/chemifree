//! The layout of an orbital (P36 S4a): closed cubic paths in page coordinates. The numbers of each
//! path's `d` are rounded to the hundredth here, as the writer writes them, so render.scene and the
//! SVG carry the same text. render.scene returns the layout, and the web paints it
//! (`scene-orbital.tsx`).

use std::ops::Range;

use serde::Serialize;

use super::geometry;
use super::symbol;
use super::writer;
use crate::PositionView;
use crate::contract::{OrbitalFillDto, OrbitalKindDto};

/// How a path is filled: not at all, with the stroke colour, or with the tint of that colour.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PathFill {
    /// Not filled: the stroke alone, as an open orbital and an unpainted part are drawn.
    None,
    /// Filled with the stroke colour.
    Solid,
    /// Filled with the tint of the stroke colour (`tint`).
    Tint,
}

/// One closed part of an orbital, in paint order.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum OrbitalMark {
    /// One closed part: absolute M, C and Z commands in page pt, its fill, and its stroke width.
    Path {
        d: String,
        fill: PathFill,
        width: f64,
    },
}

/// The stroke of every part of an orbital, in pt. It is Chemifree's policy, not scaled by the
/// document line width.
const STROKE: f64 = 1.0;
/// The control-point factor of a cubic arc that approximates a quarter circle: 4 (sqrt 2 - 1) / 3.
const ARC: f64 = 0.5522847498;
/// The length of a hybrid's small lobe, as a share of the length L (Chemifree policy).
const SMALL_LOBE: f64 = 0.35;
/// The x semi-axis of a dz2 collar, as a share of L (Chemifree policy).
const COLLAR_RX: f64 = 0.45;
/// The y semi-axis of a dz2 collar, as a share of L (Chemifree policy).
const COLLAR_RY: f64 = 0.15;

/// A closed part before it is placed. Its points are local: +y down, with the origin at the
/// nucleus. `curves` holds the cubic curves in order, each as two control points and an end point,
/// and `painted` says whether the fill paints the part (`mark_fill`).
struct Part {
    start: (f64, f64),
    curves: Vec<[(f64, f64); 3]>,
    painted: bool,
}

/// The way a lobe's tip points on screen.
#[derive(Clone, Copy)]
enum Dir {
    Up,
    Right,
    Down,
    Left,
}

impl Dir {
    /// The point `(x, y)` of an up lobe, turned clockwise on screen to this direction.
    fn turned(self, x: f64, y: f64) -> (f64, f64) {
        match self {
            Dir::Up => (x, y),
            Dir::Right => (-y, x),
            Dir::Down => (-x, -y),
            Dir::Left => (y, -x),
        }
    }
}

/// A lobe of `length` along `dir`: the up primitive, which leaves the nucleus, bulges to both sides
/// of its axis and returns to the nucleus, turned to `dir`.
fn lobe(length: f64, dir: Dir, painted: bool) -> Part {
    Part {
        start: (0.0, 0.0),
        curves: vec![
            [
                dir.turned(-0.55 * length, -0.3 * length),
                dir.turned(-0.4 * length, -length),
                dir.turned(0.0, -length),
            ],
            [
                dir.turned(0.4 * length, -length),
                dir.turned(0.55 * length, -0.3 * length),
                dir.turned(0.0, 0.0),
            ],
        ],
        painted,
    }
}

/// An ellipse centred on the nucleus, with semi-axis `rx` along x and `ry` along y. It is four
/// cubic arcs, from its top point clockwise on screen.
fn ellipse(rx: f64, ry: f64, painted: bool) -> Part {
    Part {
        start: (0.0, -ry),
        curves: vec![
            [(ARC * rx, -ry), (rx, -ARC * ry), (rx, 0.0)],
            [(rx, ARC * ry), (ARC * rx, ry), (0.0, ry)],
            [(-ARC * rx, ry), (-rx, ARC * ry), (-rx, 0.0)],
            [(-rx, -ARC * ry), (-ARC * rx, -ry), (0.0, -ry)],
        ],
        painted,
    }
}

/// The parts of an orbital of `kind` at length `length`, in paint order. Each `painted` flag is the
/// part that a filled orbital of that kind paints, which is Chemifree's fill policy.
fn parts(kind: OrbitalKindDto, length: f64) -> Vec<Part> {
    match kind {
        OrbitalKindDto::S => vec![ellipse(length / 2.0, length / 2.0, true)],
        OrbitalKindDto::Oval => vec![ellipse(length / 3.0, length / 2.0, true)],
        OrbitalKindDto::Lobe => vec![lobe(length, Dir::Up, true)],
        OrbitalKindDto::P => vec![lobe(length, Dir::Up, true), lobe(length, Dir::Down, false)],
        OrbitalKindDto::HybridPlus => vec![
            lobe(length, Dir::Up, true),
            lobe(SMALL_LOBE * length, Dir::Down, false),
        ],
        OrbitalKindDto::HybridMinus => vec![
            lobe(length, Dir::Up, false),
            lobe(SMALL_LOBE * length, Dir::Down, true),
        ],
        OrbitalKindDto::Dz2Plus => vec![
            lobe(length, Dir::Up, true),
            lobe(length, Dir::Down, true),
            ellipse(COLLAR_RX * length, COLLAR_RY * length, false),
        ],
        OrbitalKindDto::Dz2Minus => vec![
            lobe(length, Dir::Up, false),
            lobe(length, Dir::Down, false),
            ellipse(COLLAR_RX * length, COLLAR_RY * length, true),
        ],
        OrbitalKindDto::Dxy => vec![
            lobe(length, Dir::Up, true),
            lobe(length, Dir::Right, false),
            lobe(length, Dir::Down, true),
            lobe(length, Dir::Left, false),
        ],
    }
}

/// The fill of one part. An open orbital and an unpainted part have no fill, a filled part is
/// solid, and a shaded part takes the tint.
fn mark_fill(painted: bool, fill: OrbitalFillDto) -> PathFill {
    if !painted {
        return PathFill::None;
    }
    match fill {
        OrbitalFillDto::Open => PathFill::None,
        OrbitalFillDto::Filled => PathFill::Solid,
        OrbitalFillDto::Shaded => PathFill::Tint,
    }
}

/// Two numbers of a path's `d`, as the writer writes them: each is rounded to the hundredth.
fn pair(x: f64, y: f64) -> String {
    format!("{} {}", writer::number(x), writer::number(y))
}

/// The `d` of `part` in page coordinates: an `M` to its start, a `C` for each curve, and a `Z`,
/// with single spaces. `page` maps a local point to the page.
fn path_data(part: &Part, page: &impl Fn(f64, f64) -> (f64, f64)) -> String {
    let point = |(local_x, local_y): (f64, f64)| {
        let (x, y) = page(local_x, local_y);
        pair(x, y)
    };
    let curves: Vec<String> = part
        .curves
        .iter()
        .map(|&[first, second, end]| format!("C {} {} {}", point(first), point(second), point(end)))
        .collect();
    format!("M {} {} Z", point(part.start), curves.join(" "))
}

/// The box that the ink covers, as `(min x, min y, max x, max y)` in pt.
pub type InkBox = (f64, f64, f64, f64);

/// The marks of an orbital of `orbital` and `fill`, of length `size`, centred on `position` and
/// turned `angle_deg` clockwise on screen, in paint order. The turn is `symbol::turn`, the one that
/// symbols use.
///
/// It also returns the box that the ink covers, or `None` when there are no marks. The box holds
/// every control point of every path, rounded as the writer rounds it (the numbers of each `d`),
/// grown by half the stroke. A cubic curve lies within the box of its control points, so this is a
/// safe hull of the ink, and the view box holds what is drawn.
#[must_use]
pub(super) fn orbital_marks(
    orbital: OrbitalKindDto,
    fill: OrbitalFillDto,
    position: PositionView,
    size: f64,
    angle_deg: f64,
) -> (Vec<OrbitalMark>, Option<InkBox>) {
    let (sin, cos) = symbol::turn(angle_deg);
    // A local point, with +y down and the origin at the nucleus, in page coordinates.
    let page = |local_x: f64, local_y: f64| {
        (
            position.x + local_x * cos - local_y * sin,
            position.y + local_x * sin + local_y * cos,
        )
    };
    let half = STROKE / 2.0;
    let mut ink: Option<InkBox> = None;
    let mut grow = |(x, y): (f64, f64)| {
        // The rounding of `writer::number`, which the `d` text carries.
        let (x, y) = (geometry::round2(x), geometry::round2(y));
        let (left, top, right, bottom) = (x - half, y - half, x + half, y + half);
        ink = Some(match ink {
            None => (left, top, right, bottom),
            Some((min_x, min_y, max_x, max_y)) => (
                min_x.min(left),
                min_y.min(top),
                max_x.max(right),
                max_y.max(bottom),
            ),
        });
    };
    let marks = parts(orbital, size)
        .into_iter()
        .map(|part| {
            for point in std::iter::once(part.start).chain(part.curves.iter().flatten().copied()) {
                grow(page(point.0, point.1));
            }
            OrbitalMark::Path {
                d: path_data(&part, &page),
                fill: mark_fill(part.painted, fill),
                width: STROKE,
            }
        })
        .collect();
    (marks, ink)
}

/// The tint of `color` for a shaded part: each channel blended 30% over white, as `#RRGGBB`. Text
/// that is not `#RRGGBB` is returned unchanged, since the domain admits only canonical colours.
#[must_use]
pub(super) fn tint(color: &str) -> String {
    if color.len() != 7 || !color.starts_with('#') {
        return color.to_owned();
    }
    let channel = |range: Range<usize>| {
        color
            .get(range)
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
    };
    match (channel(1..3), channel(3..5), channel(5..7)) {
        (Some(red), Some(green), Some(blue)) => format!(
            "#{:02X}{:02X}{:02X}",
            lighten(red),
            lighten(green),
            lighten(blue)
        ),
        _ => color.to_owned(),
    }
}

/// One channel of a tint: `round(255 - 0.3 * (255 - channel))`, halves up. In exact integers that
/// is `(2550 - 3 * (255 - channel) + 5) / 10`, which simplifies to `(1790 + 3 * channel) / 10`.
/// Black gives 179, so the tint of the null colour is `#B3B3B3`.
fn lighten(channel: u32) -> u32 {
    (1790 + 3 * channel) / 10
}
