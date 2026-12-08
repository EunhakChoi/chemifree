//! The page setup as stored (v32): the wire fields without the derived orientation.

use chemifree_domain::page_setup::{PageMargins, PageOrigin, PageSetup, PageSize, Preset};
use serde::{Deserialize, Serialize};

use super::records::StoredPoint;
use super::required_option;

/// The named size a page setup was chosen from, stored as `a4`, `letter` or `custom`.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredPreset {
    A4,
    Letter,
    Custom,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredPageSize {
    pub(super) width: f64,
    pub(super) height: f64,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredPageMargins {
    pub(super) top: f64,
    pub(super) right: f64,
    pub(super) bottom: f64,
    pub(super) left: f64,
}

/// A stored page setup. Orientation is derived from the size, so it is not stored.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredPageSetup {
    pub(super) preset: StoredPreset,
    pub(super) size_pt: StoredPageSize,
    pub(super) margins_pt: StoredPageMargins,
    pub(super) origin_pt: StoredPoint,
    pub(super) columns: u16,
    pub(super) rows: u16,
}

/// A changed page setup in history. Both sides are required; `null` means no page setup.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredPageSetupChange {
    #[serde(deserialize_with = "required_option")]
    pub(super) before: Option<StoredPageSetup>,
    #[serde(deserialize_with = "required_option")]
    pub(super) after: Option<StoredPageSetup>,
}

pub(super) fn stored_page_setup(setup: &PageSetup) -> StoredPageSetup {
    StoredPageSetup {
        preset: match setup.preset {
            Preset::A4 => StoredPreset::A4,
            Preset::Letter => StoredPreset::Letter,
            Preset::Custom => StoredPreset::Custom,
        },
        size_pt: StoredPageSize {
            width: setup.size_pt.width,
            height: setup.size_pt.height,
        },
        margins_pt: StoredPageMargins {
            top: setup.margins_pt.top,
            right: setup.margins_pt.right,
            bottom: setup.margins_pt.bottom,
            left: setup.margins_pt.left,
        },
        origin_pt: StoredPoint {
            x: setup.origin_pt.x,
            y: setup.origin_pt.y,
        },
        columns: setup.columns,
        rows: setup.rows,
    }
}

/// Builds the domain page setup and validates it, so a stored value that no command could set
/// is refused instead of being read.
pub(super) fn read_page_setup(stored: &StoredPageSetup) -> Result<PageSetup, String> {
    let setup = PageSetup {
        preset: match stored.preset {
            StoredPreset::A4 => Preset::A4,
            StoredPreset::Letter => Preset::Letter,
            StoredPreset::Custom => Preset::Custom,
        },
        size_pt: PageSize {
            width: stored.size_pt.width,
            height: stored.size_pt.height,
        },
        margins_pt: PageMargins {
            top: stored.margins_pt.top,
            right: stored.margins_pt.right,
            bottom: stored.margins_pt.bottom,
            left: stored.margins_pt.left,
        },
        origin_pt: PageOrigin {
            x: stored.origin_pt.x,
            y: stored.origin_pt.y,
        },
        columns: stored.columns,
        rows: stored.rows,
    };
    setup.validate().map_err(|error| error.to_string())?;
    Ok(setup)
}
