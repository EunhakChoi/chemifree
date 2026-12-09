//! Scientific symbols (P36 S3a): free-floating drawn glyphs with no chemical meaning. A symbol
//! is never anchored to an atom, and nothing in chemistry, layout or the codecs reads it.

use super::{PreparedTransform, SelectionTransform, valid_canonical_color};
use crate::document::{EditError, Point, Vector};

/// A symbol's glyph. It is fixed at creation: no command changes it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SymbolKind {
    /// Two strokes crossing at the centre.
    Plus,
    /// One horizontal stroke through the centre.
    Minus,
    /// A plus inside an unfilled circle.
    CircledPlus,
    /// A minus inside an unfilled circle.
    CircledMinus,
    /// One filled dot at the centre.
    Radical,
    /// Two filled dots, one on each side of the centre.
    LonePair,
    /// A stem with a short crossbar near its top.
    Dagger,
}

/// One symbol: its glyph, its centre, its clockwise angle and its colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    /// The glyph. Fixed at creation.
    pub symbol: SymbolKind,
    /// The centre, in page points.
    pub position: Point,
    /// The clockwise angle, stored in `[0, 360)` with no negative zero.
    pub angle_deg: f64,
    /// Canonical opaque `#RRGGBB` with uppercase hex digits, or `None` for the default colour.
    pub color: Option<String>,
}

/// `angle_deg` modulo 360 in `[0, 360)`. `rem_euclid` can return -0.0, and it can round a tiny
/// negative input up to 360.0; both results become 0.
pub(crate) fn normalized_angle(angle_deg: f64) -> Result<f64, EditError> {
    if !angle_deg.is_finite() {
        return Err(EditError::SymbolInvalid);
    }
    let angle = angle_deg.rem_euclid(360.0);
    Ok(if angle == 0.0 || angle >= 360.0 {
        0.0
    } else {
        angle
    })
}

impl Symbol {
    /// A symbol whose angle is normalized into `[0, 360)`. Stored and pasted states are checked
    /// with [`Symbol::validate`] instead, which never normalizes.
    ///
    /// # Errors
    /// Returns `SymbolInvalid` for a non-finite angle or a noncanonical colour.
    pub fn new(
        symbol: SymbolKind,
        position: Point,
        angle_deg: f64,
        color: Option<String>,
    ) -> Result<Self, EditError> {
        let symbol = Self {
            symbol,
            position,
            angle_deg: normalized_angle(angle_deg)?,
            color,
        };
        symbol.validate()?;
        Ok(symbol)
    }

    /// Checks a symbol as it is stored. The angle is validated, never normalized.
    ///
    /// # Errors
    /// Returns `SymbolInvalid` for an angle that is not finite, lies outside `[0, 360)`, or is
    /// negative zero, and for a colour that is not canonical.
    pub fn validate(&self) -> Result<(), EditError> {
        let angle_valid = (0.0..360.0).contains(&self.angle_deg)
            && !(self.angle_deg == 0.0 && self.angle_deg.is_sign_negative());
        let color_valid = self.color.as_deref().is_none_or(valid_canonical_color);
        if angle_valid && color_valid {
            Ok(())
        } else {
            Err(EditError::SymbolInvalid)
        }
    }

    /// The symbol moved by `delta`; its glyph, angle and colour are unchanged.
    pub(crate) fn translated(&self, delta: Vector) -> Result<Self, EditError> {
        Ok(Self {
            position: self.position.translated(delta)?,
            ..self.clone()
        })
    }

    /// The symbol after a checked transform. The centre maps as a point. The angle adds a
    /// rotation, and a reflection mirrors it, because every glyph is symmetric about its local
    /// vertical axis.
    pub(crate) fn transformed(
        &self,
        transform: SelectionTransform,
        prepared: PreparedTransform,
        pivot: Point,
    ) -> Result<Self, EditError> {
        let angle_deg = match transform {
            // Normalizing the turn first makes a whole-turn rotation add exactly 0, so the angle
            // is unchanged bit for bit.
            SelectionTransform::Rotate { degrees } => {
                normalized_angle(self.angle_deg + normalized_angle(degrees)?)?
            }
            SelectionTransform::ReflectHorizontal => normalized_angle(180.0 - self.angle_deg)?,
            SelectionTransform::ReflectVertical => normalized_angle(-self.angle_deg)?,
        };
        Ok(Self {
            position: prepared.point(self.position, pivot)?,
            angle_deg,
            ..self.clone()
        })
    }
}
