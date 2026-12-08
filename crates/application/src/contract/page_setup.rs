//! The page setup on the wire: the `set_page_setup` object and the snapshot's `page_setup`.

use chemifree_domain::page_setup::{
    Orientation, PageMargins, PageOrigin, PageSetup, PageSize, Preset,
};
use serde::{Deserialize, Serialize};

/// `a4`, `letter` or `custom`; a preset's size is stated in `size_pt`, either way round.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum PresetDto {
    A4,
    Letter,
    Custom,
}

/// Derived from the size: `landscape` when the width is greater than the height.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrientationDto {
    Portrait,
    Landscape,
}

/// A page size in pt.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PageSizeDto {
    pub width: f64,
    pub height: f64,
}

/// The space kept clear inside each page's edges, in pt.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PageMarginsDto {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

/// A point in page (canvas) coordinates, in pt.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PageOriginDto {
    pub x: f64,
    pub y: f64,
}

/// The `page_setup` object of `set_page_setup`, lengths in pt. Orientation is derived, never sent.
/// `columns` and `rows` are read as unsigned integers; the service accepts 1–64 each.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PageSetupDto {
    pub preset: PresetDto,
    pub size_pt: PageSizeDto,
    pub margins_pt: PageMarginsDto,
    pub origin_pt: PageOriginDto,
    pub columns: u64,
    pub rows: u64,
}

/// The snapshot's `page_setup`. Added within v1; `null` when the document has none.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PageSetupView {
    pub preset: PresetDto,
    pub size_pt: PageSizeDto,
    pub orientation: OrientationDto,
    pub margins_pt: PageMarginsDto,
    pub origin_pt: PageOriginDto,
    pub columns: u16,
    pub rows: u16,
}

/// The domain page setup a command names; the domain validates it when the command applies.
/// A count above u16 saturates, so it is refused there as out of range with its field.
pub(crate) fn to_page_setup(dto: &PageSetupDto) -> PageSetup {
    PageSetup {
        preset: match dto.preset {
            PresetDto::A4 => Preset::A4,
            PresetDto::Letter => Preset::Letter,
            PresetDto::Custom => Preset::Custom,
        },
        size_pt: PageSize {
            width: dto.size_pt.width,
            height: dto.size_pt.height,
        },
        margins_pt: PageMargins {
            top: dto.margins_pt.top,
            right: dto.margins_pt.right,
            bottom: dto.margins_pt.bottom,
            left: dto.margins_pt.left,
        },
        origin_pt: PageOrigin {
            x: dto.origin_pt.x,
            y: dto.origin_pt.y,
        },
        columns: u16::try_from(dto.columns).unwrap_or(u16::MAX),
        rows: u16::try_from(dto.rows).unwrap_or(u16::MAX),
    }
}

/// The snapshot view of a stored page setup.
pub(crate) fn page_setup_view(setup: &PageSetup) -> PageSetupView {
    PageSetupView {
        preset: match setup.preset {
            Preset::A4 => PresetDto::A4,
            Preset::Letter => PresetDto::Letter,
            Preset::Custom => PresetDto::Custom,
        },
        size_pt: PageSizeDto {
            width: setup.size_pt.width,
            height: setup.size_pt.height,
        },
        orientation: match setup.orientation() {
            Orientation::Portrait => OrientationDto::Portrait,
            Orientation::Landscape => OrientationDto::Landscape,
        },
        margins_pt: PageMarginsDto {
            top: setup.margins_pt.top,
            right: setup.margins_pt.right,
            bottom: setup.margins_pt.bottom,
            left: setup.margins_pt.left,
        },
        origin_pt: PageOriginDto {
            x: setup.origin_pt.x,
            y: setup.origin_pt.y,
        },
        columns: setup.columns,
        rows: setup.rows,
    }
}
