//! Stroke colour, dash and fill of a graphic (P36 S2a). Appearance only: no chemical meaning.

use super::{GraphicShape, valid_canonical_color};
use crate::document::EditError;

/// A graphic's stroke dash. Drawing layers scale each dash and gap length by the graphic's
/// effective line width.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GraphicDash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

/// The whole style of one graphic, replaced as a unit. A `None` colour inherits the theme
/// foreground (`#000000` in SVG, PNG and PDF output); a `None` fill leaves the interior unpainted.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GraphicStyle {
    pub color: Option<String>,
    pub dash: GraphicDash,
    pub fill: Option<String>,
}

impl GraphicStyle {
    /// Whether this is the all-default style: no colour, a solid stroke and no fill.
    #[must_use]
    pub fn is_default(&self) -> bool {
        self.color.is_none() && self.dash == GraphicDash::Solid && self.fill.is_none()
    }

    /// Maps an all-default style to `None`, so one appearance has one stored form.
    #[must_use]
    pub fn normalized(style: Option<Self>) -> Option<Self> {
        style.filter(|style| !style.is_default())
    }

    /// Checks this style against the shape that would hold it.
    ///
    /// # Errors
    /// Returns `GraphicStyleInvalid` for a colour or fill that is not canonical opaque `#RRGGBB`,
    /// for a fill on a shape other than a rectangle, ellipse or polygon, and for an all-default
    /// style, which is stored as `None` instead.
    pub(crate) fn validate_for(&self, shape: GraphicShape) -> Result<(), EditError> {
        let colors_canonical = self.color.as_deref().is_none_or(valid_canonical_color)
            && self.fill.as_deref().is_none_or(valid_canonical_color);
        let fill_allowed = self.fill.is_none()
            || matches!(
                shape,
                GraphicShape::Rectangle | GraphicShape::Ellipse | GraphicShape::Polygon
            );
        if self.is_default() || !colors_canonical || !fill_allowed {
            return Err(EditError::GraphicStyleInvalid);
        }
        Ok(())
    }
}
