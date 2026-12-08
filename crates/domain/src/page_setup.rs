//! A document's optional page setup: a grid of equal page cells laid over the one existing
//! canvas. Pages do not own objects. Orientation is derived from the size and never stored.
//! The accepted values are Chemifree policy, documented in docs/CONTRACT.md.
//!
//! Nothing here renders or exports pages. A document without a setup keeps the unbounded canvas
//! it always had. A setup is not checked when it is built; [`PageSetup::validate`] checks it.

use std::fmt;
use std::ops::RangeInclusive;

use crate::document::MAX_COORDINATE;

/// Page width and height, in pt. The upper limit is the PDF user-space page size limit.
pub const PAGE_SIDE_RANGE_PT: RangeInclusive<f64> = 72.0..=14_400.0;
/// A4 portrait, in pt.
pub const A4_SIZE_PT: PageSize = PageSize {
    width: 595.2756,
    height: 841.8898,
};
/// US Letter portrait, in pt.
pub const LETTER_SIZE_PT: PageSize = PageSize {
    width: 612.0,
    height: 792.0,
};
/// How far a named preset's size may differ from the named size, in pt, either way round.
pub const PRESET_TOLERANCE_PT: f64 = 0.01;
/// The allowed number of columns, and the allowed number of rows.
pub const GRID_AXIS_RANGE: RangeInclusive<u16> = 1..=64;
/// The most cells a page grid may hold: columns times rows.
pub const MAX_GRID_CELLS: u32 = 256;
/// The `invalid_command` reason of every refused page setup.
pub const PAGE_SETUP_INVALID: &str = "page_setup_invalid";

const SIDE_RULE: &str = "must be a finite number from 72 to 14400 pt";
const A4_RULE: &str = "a4 needs 595.2756 x 841.8898 pt either way round, within 0.01 pt";
const LETTER_RULE: &str = "letter needs 612 x 792 pt either way round, within 0.01 pt";
const MARGIN_RULE: &str = "must be a finite number of at least 0 pt";
const AXIS_RULE: &str = "must be from 1 to 64";
const ORIGIN_RULE: &str = "must be a finite number within 100000 pt of 0";

/// The named size a page setup was chosen from, or a custom size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Preset {
    A4,
    Letter,
    Custom,
}

/// The way a page lies, derived from its size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

/// A page size in pt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSize {
    pub width: f64,
    pub height: f64,
}

/// The space kept clear inside each page's edges, in pt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageMargins {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

/// A point in page (canvas) coordinates, in pt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageOrigin {
    pub x: f64,
    pub y: f64,
}

/// A document's page setup. `size_pt` is the laid-out page size with orientation already
/// applied. `origin_pt` is the top-left of the grid's first cell in page (canvas) coordinates.
/// The grid is `columns` cells across and `rows` cells down, each `size_pt`, touching one
/// another and running right and down from the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSetup {
    pub preset: Preset,
    pub size_pt: PageSize,
    pub margins_pt: PageMargins,
    pub origin_pt: PageOrigin,
    pub columns: u16,
    pub rows: u16,
}

impl PageSetup {
    /// Landscape exactly when the width is greater than the height. A square page is portrait.
    #[must_use]
    pub fn orientation(&self) -> Orientation {
        if self.size_pt.width > self.size_pt.height {
            Orientation::Landscape
        } else {
            Orientation::Portrait
        }
    }

    /// Checks every field and returns the first violation, in this order: the size, the preset's
    /// size, the margins, the grid, then the origin and the far edges of the grid.
    pub fn validate(&self) -> Result<(), PageSetupError> {
        let size = self.size_pt;
        let margins = self.margins_pt;
        let origin = self.origin_pt;

        if !(size.width.is_finite() && PAGE_SIDE_RANGE_PT.contains(&size.width)) {
            return Err(PageSetupError {
                field: "size_pt.width",
                rule: SIDE_RULE,
            });
        }
        if !(size.height.is_finite() && PAGE_SIDE_RANGE_PT.contains(&size.height)) {
            return Err(PageSetupError {
                field: "size_pt.height",
                rule: SIDE_RULE,
            });
        }

        let preset_violation = match self.preset {
            Preset::A4 if !same_size(size, A4_SIZE_PT) => Some(A4_RULE),
            Preset::Letter if !same_size(size, LETTER_SIZE_PT) => Some(LETTER_RULE),
            Preset::A4 | Preset::Letter | Preset::Custom => None,
        };
        if let Some(rule) = preset_violation {
            return Err(PageSetupError {
                field: "preset",
                rule,
            });
        }

        for (field, value) in [
            ("margins_pt.top", margins.top),
            ("margins_pt.right", margins.right),
            ("margins_pt.bottom", margins.bottom),
            ("margins_pt.left", margins.left),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                return Err(PageSetupError {
                    field,
                    rule: MARGIN_RULE,
                });
            }
        }
        if margins.left + margins.right >= size.width {
            return Err(PageSetupError {
                field: "margins_pt",
                rule: "left + right must be less than the page width",
            });
        }
        if margins.top + margins.bottom >= size.height {
            return Err(PageSetupError {
                field: "margins_pt",
                rule: "top + bottom must be less than the page height",
            });
        }

        if !GRID_AXIS_RANGE.contains(&self.columns) {
            return Err(PageSetupError {
                field: "columns",
                rule: AXIS_RULE,
            });
        }
        if !GRID_AXIS_RANGE.contains(&self.rows) {
            return Err(PageSetupError {
                field: "rows",
                rule: AXIS_RULE,
            });
        }
        if u32::from(self.columns) * u32::from(self.rows) > MAX_GRID_CELLS {
            return Err(PageSetupError {
                field: "rows",
                rule: "makes columns x rows more than 256 cells",
            });
        }

        if !(origin.x.is_finite() && origin.x.abs() <= MAX_COORDINATE) {
            return Err(PageSetupError {
                field: "origin_pt.x",
                rule: ORIGIN_RULE,
            });
        }
        if !(origin.y.is_finite() && origin.y.abs() <= MAX_COORDINATE) {
            return Err(PageSetupError {
                field: "origin_pt.y",
                rule: ORIGIN_RULE,
            });
        }
        if origin.x + f64::from(self.columns) * size.width > MAX_COORDINATE {
            return Err(PageSetupError {
                field: "origin_pt.x",
                rule: "puts the grid's right edge beyond 100000 pt",
            });
        }
        if origin.y + f64::from(self.rows) * size.height > MAX_COORDINATE {
            return Err(PageSetupError {
                field: "origin_pt.y",
                rule: "puts the grid's bottom edge beyond 100000 pt",
            });
        }
        Ok(())
    }
}

/// Whether `size` matches `named` within [`PRESET_TOLERANCE_PT`], with either side as the width.
fn same_size(size: PageSize, named: PageSize) -> bool {
    let close = |actual: f64, expected: f64| (actual - expected).abs() <= PRESET_TOLERANCE_PT;
    (close(size.width, named.width) && close(size.height, named.height))
        || (close(size.width, named.height) && close(size.height, named.width))
}

/// A refused page setup: the field at fault and the rule it broke. Its code is
/// [`PAGE_SETUP_INVALID`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageSetupError {
    field: &'static str,
    rule: &'static str,
}

impl PageSetupError {
    /// The stable machine-readable code.
    pub const fn code(self) -> &'static str {
        PAGE_SETUP_INVALID
    }

    /// The dotted name of the field at fault, such as `margins_pt.top`.
    pub const fn field(self) -> &'static str {
        self.field
    }
}

impl fmt::Display for PageSetupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "page_setup.{} {}", self.field, self.rule)
    }
}

impl std::error::Error for PageSetupError {}
