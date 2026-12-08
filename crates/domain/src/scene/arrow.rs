//! Arrow appearance of an arrow or spline graphic (P36 S1a). Appearance only: an arrow carries no
//! reaction or electron role.

use super::GraphicShape;
use crate::document::EditError;

/// One end's head. The LEFT side is the base side at tip - L*u + W*(uy, -ux), u the unit direction
/// toward the tip, page y down.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Head {
    /// No head at this end.
    None,
    /// A filled head on both sides.
    Full,
    /// A filled head on the left side only.
    HalfLeft,
    /// A filled head on the right side only.
    HalfRight,
    /// An unfilled chevron stroke.
    Open,
}

/// A straight arrow's variant. A non-single variant fixes its own heads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Variant {
    /// One shaft with the heads that the style names.
    Single,
    /// Two offset shafts with opposed half heads.
    Equilibrium,
    /// Two offset shafts and an open chevron at the tip.
    Retrosynthetic,
    /// One shaft with full heads at both ends.
    Resonance,
}

/// The appearance of one arrow or spline graphic: each end's head and the straight-arrow variant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArrowStyle {
    pub start: Head,
    pub end: Head,
    pub variant: Variant,
}

impl ArrowStyle {
    /// Checks this appearance against the shape that would hold it. Only arrows and splines may
    /// hold one, a spline's variant must be single, and a non-single variant fixes its own heads,
    /// so both ends must be `Head::None`.
    pub(crate) fn validate_for(self, shape: GraphicShape) -> Result<(), EditError> {
        let allowed_shape = match shape {
            GraphicShape::Arrow => true,
            GraphicShape::Spline => self.variant == Variant::Single,
            GraphicShape::Line
            | GraphicShape::Rectangle
            | GraphicShape::Ellipse
            | GraphicShape::Polygon => false,
        };
        let heads_fixed =
            self.variant != Variant::Single && (self.start != Head::None || self.end != Head::None);
        if !allowed_shape || heads_fixed {
            return Err(EditError::GraphicArrowInvalid);
        }
        Ok(())
    }
}
