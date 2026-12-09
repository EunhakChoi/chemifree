//! Orbitals (P36 S4a): free-floating drawn orbital outlines with no chemical meaning. An orbital
//! is never anchored to an atom, and nothing in chemistry, layout or the codecs reads it.

use std::ops::RangeInclusive;

use super::{
    PreparedTransform, SelectionTransform, normalized_angle, turned_angle, valid_angle,
    valid_canonical_color,
};
use crate::document::{EditError, Point, Vector};

/// The lobe length `L` of an orbital, in points. This is a Chemifree drawing policy, not a
/// chemical constraint.
pub const ORBITAL_SIZE_RANGE: RangeInclusive<f64> = 4.0..=200.0;
/// The lobe length of a newly drawn orbital, in points.
pub const DEFAULT_ORBITAL_SIZE: f64 = 20.0;

/// An orbital's shape. It is fixed at creation: no command changes it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrbitalKind {
    /// A circle centred on the nucleus.
    S,
    /// An ellipse centred on the nucleus.
    Oval,
    /// One lobe pointing up from the nucleus.
    Lobe,
    /// One lobe pointing up and one pointing down from the nucleus.
    P,
    /// A large lobe up and a small lobe down. Filled, the large lobe is solid.
    HybridPlus,
    /// A large lobe up and a small lobe down. Filled, the small lobe is solid.
    HybridMinus,
    /// Lobes up and down with a collar around the nucleus. Filled, both lobes are solid.
    Dz2Plus,
    /// Lobes up and down with a collar around the nucleus. Filled, the collar is solid.
    Dz2Minus,
    /// Four lobes along the two axes. Filled, the up and down lobes are solid.
    Dxy,
}

impl OrbitalKind {
    /// Whether the kind may be shaded: s, oval, lobe and p only.
    pub const fn allows_shaded(self) -> bool {
        matches!(self, Self::S | Self::Oval | Self::Lobe | Self::P)
    }
}

/// How an orbital's parts are painted. Open parts are outlines only. Solid parts use the stroke
/// colour, and shaded parts use a tint of it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum OrbitalFill {
    /// Every part is an outline with no fill.
    #[default]
    Open,
    /// The parts that the kind marks as solid are filled with the stroke colour.
    Filled,
    /// As `Filled`, with a tint of the stroke colour instead. Only s, oval, lobe and p allow it.
    Shaded,
}

/// One orbital: its shape, its nucleus point, its size, its clockwise angle, its fill and its
/// colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Orbital {
    /// The shape. Fixed at creation: no command changes it.
    pub orbital: OrbitalKind,
    /// The nucleus point, in page points.
    pub position: Point,
    /// The lobe length `L` in points, within [`ORBITAL_SIZE_RANGE`].
    pub size: f64,
    /// The clockwise angle, stored in `[0, 360)` with no negative zero.
    pub angle_deg: f64,
    /// How the parts are painted.
    pub fill: OrbitalFill,
    /// Canonical opaque `#RRGGBB` with uppercase hex digits, or `None` for the default colour.
    pub color: Option<String>,
}

impl Orbital {
    /// An orbital whose angle is normalized into `[0, 360)`. Stored and pasted states are checked
    /// with [`Orbital::validate`] instead, which never normalizes.
    ///
    /// # Errors
    /// Returns `OrbitalInvalid` for a non-finite angle or for any state that
    /// [`Orbital::validate`] refuses.
    pub fn new(
        orbital: OrbitalKind,
        position: Point,
        size: f64,
        angle_deg: f64,
        fill: OrbitalFill,
        color: Option<String>,
    ) -> Result<Self, EditError> {
        let orbital = Self {
            orbital,
            position,
            size,
            angle_deg: normalized_angle(angle_deg).ok_or(EditError::OrbitalInvalid)?,
            fill,
            color,
        };
        orbital.validate()?;
        Ok(orbital)
    }

    /// Checks an orbital as it is stored. The size, angle and fill are validated, never
    /// normalized.
    ///
    /// # Errors
    /// Returns `OrbitalInvalid` for a size that is not finite or lies outside
    /// [`ORBITAL_SIZE_RANGE`], an angle that is not finite, lies outside `[0, 360)` or is negative
    /// zero, a shaded fill on a kind that forbids it, or a colour that is not canonical.
    pub fn validate(&self) -> Result<(), EditError> {
        let size_valid = self.size.is_finite() && ORBITAL_SIZE_RANGE.contains(&self.size);
        let fill_valid = self.fill != OrbitalFill::Shaded || self.orbital.allows_shaded();
        let color_valid = self.color.as_deref().is_none_or(valid_canonical_color);
        if size_valid && valid_angle(self.angle_deg) && fill_valid && color_valid {
            Ok(())
        } else {
            Err(EditError::OrbitalInvalid)
        }
    }

    /// The orbital moved by `delta`; its shape, size, angle, fill and colour are unchanged.
    pub(crate) fn translated(&self, delta: Vector) -> Result<Self, EditError> {
        Ok(Self {
            position: self.position.translated(delta)?,
            ..self.clone()
        })
    }

    /// The orbital after a checked transform. The nucleus maps as a point, and the size and fill
    /// are kept. The angle follows the symbol rules: a rotation adds to it, and a reflection
    /// mirrors it, because every kind is symmetric about its local vertical axis.
    pub(crate) fn transformed(
        &self,
        transform: SelectionTransform,
        prepared: PreparedTransform,
        pivot: Point,
    ) -> Result<Self, EditError> {
        let angle_deg = turned_angle(self.angle_deg, transform).ok_or(EditError::OrbitalInvalid)?;
        Ok(Self {
            position: prepared.point(self.position, pivot)?,
            angle_deg,
            ..self.clone()
        })
    }
}
