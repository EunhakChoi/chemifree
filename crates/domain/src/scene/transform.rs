//! Checked geometry transforms. Stored chemical stereo is never transformed or re-derived.

use super::arrangement::ExactSum;
use super::{Graphic, Orbital, SelectionScope, Symbol};
use crate::document::{EditError, ObjectId, Point, PositionKey};
use crate::image::{Image, ImageOrientation};

/// Geometry transform about an explicit pivot in page coordinates (x right, y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectionTransform {
    /// Positive degrees rotate clockwise visually. Finite values normalize modulo 360.
    Rotate { degrees: f64 },
    /// Mirror across the horizontal line y=pivot.y: x'=x, y'=2*pivot.y-y.
    ReflectHorizontal,
    /// Mirror across the vertical line x=pivot.x: x'=2*pivot.x-x, y'=y.
    ReflectVertical,
}

impl SelectionTransform {
    /// The orientation an image drawn with `before` has after this transform; `None` when the
    /// angle is not a multiple of 90 degrees, which an image cannot follow.
    ///
    /// # Errors
    /// `TransformInvalidAngle` for a non-finite rotation.
    pub fn image_orientation(
        self,
        before: ImageOrientation,
    ) -> Result<Option<ImageOrientation>, EditError> {
        Ok(PreparedTransform::new(self)?.orientation(before))
    }
}

/// A checked atom position, including unchanged positions in the resolved scope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransformedPosition {
    pub key: PositionKey,
    pub before: Point,
    pub after: Point,
}

/// A checked graphic, preserving shape and endpoint/corner identity.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformedGraphic {
    pub object: ObjectId,
    pub before: Graphic,
    pub after: Graphic,
}

/// A checked image: the same asset with its displayed box and orientation before and after.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformedImage {
    pub object: ObjectId,
    pub before: Image,
    pub after: Image,
}

/// A checked symbol: its position maps like a point and its angle turns with the page (P36 S3a).
#[derive(Clone, Debug, PartialEq)]
pub struct TransformedSymbol {
    pub object: ObjectId,
    pub before: Symbol,
    pub after: Symbol,
}

/// A checked orbital: its position maps like a point and its angle turns with the page (P36 S4a).
#[derive(Clone, Debug, PartialEq)]
pub struct TransformedOrbital {
    pub object: ObjectId,
    pub before: Orbital,
    pub after: Orbital,
}

/// The exact resolved scope and checked geometry before/after a transform.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformPlan {
    pub scope: SelectionScope,
    pub positions: Vec<TransformedPosition>,
    pub graphics: Vec<TransformedGraphic>,
    /// Images by ID: box corners map like a rectangle's and the drawn PNG turns with the page.
    pub images: Vec<TransformedImage>,
    /// Symbols by ID, any angle; stationary targets included.
    pub symbols: Vec<TransformedSymbol>,
    /// Orbitals by ID, any angle; stationary targets included.
    pub orbitals: Vec<TransformedOrbital>,
    /// Advisory only: at least one graph position changes. This is not a stereo comparison
    /// or a transaction loss; stored configurations, marks and groups remain unchanged.
    /// The existing stereo inspector can assess agreement with the resulting drawing.
    pub drawing_stereo_may_change: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum PreparedTransform {
    Identity,
    QuarterTurn(u8),
    Rotation { sine: f64, cosine: f64 },
    Horizontal,
    Vertical,
}

fn affine(terms: &[f64]) -> f64 {
    let mut sum = ExactSum::default();
    for value in terms {
        sum.add(*value);
    }
    sum.nearest()
}

impl PreparedTransform {
    pub(crate) fn new(transform: SelectionTransform) -> Result<Self, EditError> {
        Ok(match transform {
            SelectionTransform::Rotate { degrees } => {
                if !degrees.is_finite() {
                    return Err(EditError::TransformInvalidAngle);
                }
                let angle = degrees.rem_euclid(360.0);
                if angle == 0.0 || angle == 360.0 {
                    Self::Identity
                } else if angle == 90.0 {
                    Self::QuarterTurn(1)
                } else if angle == 180.0 {
                    Self::QuarterTurn(2)
                } else if angle == 270.0 {
                    Self::QuarterTurn(3)
                } else {
                    let (sine, cosine) = angle.to_radians().sin_cos();
                    Self::Rotation { sine, cosine }
                }
            }
            SelectionTransform::ReflectHorizontal => Self::Horizontal,
            SelectionTransform::ReflectVertical => Self::Vertical,
        })
    }

    pub(crate) fn supports_axis_aligned(self) -> bool {
        !matches!(self, Self::Rotation { .. })
    }

    pub(crate) fn point(self, point: Point, pivot: Point) -> Result<Point, EditError> {
        if matches!(self, Self::Identity) || point == pivot {
            return Ok(point);
        }
        let (x, y) = (point.x(), point.y());
        let (px, py) = (pivot.x(), pivot.y());
        // Quarter turns and axis reflections use exact endpoint sums, rounded once.
        // No sine/cosine approximation or multiply-by-near-zero term is introduced.
        let (x, y) = match self {
            Self::Identity => (x, y),
            Self::QuarterTurn(1) => (affine(&[px, py, -y]), affine(&[py, -px, x])),
            Self::QuarterTurn(2) => (affine(&[px, px, -x]), affine(&[py, py, -y])),
            Self::QuarterTurn(_) => (affine(&[px, -py, y]), affine(&[py, px, -x])),
            Self::Horizontal => (x, affine(&[py, py, -y])),
            Self::Vertical => (affine(&[px, px, -x]), y),
            Self::Rotation { sine, cosine } => {
                let dx = x - px;
                let dy = y - py;
                (
                    dx.mul_add(cosine, -dy * sine) + px,
                    dx.mul_add(sine, dy * cosine) + py,
                )
            }
        };
        Point::new(x, y)
    }

    /// The orientation of an image drawn with `before` after this transform, so that the drawn
    /// pixels move exactly as the page does. An orientation is M = R^q F^r (mirror left-right,
    /// then q clockwise quarter turns, x right, y down). With F R F = R^-1, a quarter turn R^k
    /// gives R^(q+k) F^r, the vertical-axis mirror F gives R^-q F^(r+1), and the horizontal-axis
    /// mirror R^2 F gives R^(2-q) F^(r+1). `None` for a rotation that is not a quarter turn.
    pub(crate) fn orientation(self, before: ImageOrientation) -> Option<ImageOrientation> {
        let q = before.quarter_turns % 4;
        let r = before.reflected;
        let (quarter_turns, reflected) = match self {
            Self::Identity => return Some(before),
            Self::QuarterTurn(k) => ((q + k) % 4, r),
            Self::Vertical => ((4 - q) % 4, !r),
            Self::Horizontal => ((6 - q) % 4, !r),
            Self::Rotation { .. } => return None,
        };
        Some(ImageOrientation {
            quarter_turns,
            reflected,
        })
    }
}
