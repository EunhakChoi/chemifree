//! The version 40 shapes: document, history, scene objects, geometry, measurements, references,
//! selection, groups and the fragment-display, display-label and Et maps.

use chemifree_domain::image::ImageCrop;
use serde::{Deserialize, Serialize};

use super::page_setup::{StoredPageSetup, StoredPageSetupChange};
use super::records::{
    AtomState, BondState, Coordinate3dChange, Keyed, PositionChange, Stored, StoredChange,
    StoredMolecule, StoredPage, StoredPoint, StoredStereoState, StoredXyz,
};
use super::required_option;
use super::settings::{StoredFont, StoredSettings};

/// Current v40 scene/history: groups, styled/aligned captions, Et display maps, symbols,
/// orbitals, stored 3D atom coordinates, geometry objects, and measurement objects.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneFile {
    pub(super) format: String,
    pub(super) format_version: u32,
    pub(super) document: SceneDocument,
    pub(super) history: SceneHistory,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneDraftFile {
    pub(super) format: String,
    pub(super) format_version: u32,
    pub(super) base_revision: u64,
    pub(super) saved_at_ms: u64,
    pub(super) document: SceneDocument,
    pub(super) history: SceneHistory,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneDocument {
    #[serde(default)]
    pub(super) fragment_displays: Vec<StoredFragmentDisplay>,
    #[serde(default)]
    pub(super) abbreviations: Vec<StoredAbbreviation>,
    #[serde(default)]
    pub(super) display_labels: Vec<StoredDisplayLabel>,
    pub(super) id: String,
    pub(super) revision: u64,
    pub(super) title: String,
    pub(super) settings: StoredSettings,
    /// v32: required, `null` or the page setup; v1–31 forbid the key (`check_page_setup_fields`).
    /// The default serves migration only.
    #[serde(default)]
    pub(super) page_setup: Option<StoredPageSetup>,
    pub(super) molecule: StoredMolecule<AtomState, BondState>,
    pub(super) pages: Vec<StoredPage>,
    pub(super) roots: Vec<String>,
    pub(super) objects: Vec<Stored<SceneState>>,
    pub(super) references: Vec<StoredReference>,
    pub(super) positions: Vec<ScenePosition>,
    /// Stated configurations; the id is an atom's (a center) or a bond's (a double bond).
    pub(super) stereo: Vec<Stored<StoredStereoState>>,
    /// Enhanced-stereo groups in identifier order; the id is `e<serial>`.
    pub(super) stereo_groups: Vec<Stored<StoredGroup>>,
    pub(super) selection: StoredSelection,
    pub(super) next_atom: u32,
    pub(super) next_bond: u32,
    pub(super) next_object: u32,
    pub(super) next_group: u32,
}

/// An enhanced-stereo group: `number` is the number as stated (`null` when none), members are
/// atom identifiers, written in ascending order and read in any order like every list in the
/// file (a member listed twice is refused).
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredGroup {
    pub(super) kind: StoredGroupKind,
    #[serde(deserialize_with = "required_option")]
    pub(super) number: Option<i32>,
    pub(super) members: Vec<String>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredGroupKind {
    Absolute,
    And,
    Or,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum SceneState {
    Caption {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alignment: Option<StoredCaptionAlignment>,
        anchor: StoredPoint,
        runs: Vec<StoredCaptionRun>,
    },
    Instance {
        molecule: String,
    },
    Group {
        children: Vec<String>,
    },
    Image {
        mime_type: String,
        data_base64: String,
        origin: StoredPoint,
        size_pt: StoredPoint,
        #[serde(default)]
        orientation: Option<StoredImageOrientation>,
        /// v37: required, `null` or the crop; v1–36 forbid the key (`check_image_crop_fields`). The
        /// default serves migration only.
        #[serde(default)]
        crop: Option<StoredImageCrop>,
    },
    Graphic {
        shape: StoredShape,
        points: Vec<StoredPoint>,
        #[serde(default)]
        line_width_pt: Option<f64>,
        /// v33–40: required, `null` or the arrow; v1–32 forbid the key (`check_arrow_fields`). The
        /// default serves migration only.
        #[serde(default)]
        arrow: Option<StoredArrow>,
        /// v34–40: required, `null` or the style; v1–33 forbid the key (`check_style_fields`). The
        /// default serves migration only.
        #[serde(default)]
        style: Option<StoredStyle>,
    },
    /// v35–40 (`check_symbol_fields`): every key required, `color` as null or the colour.
    /// Validation is left to Document::restore.
    Symbol {
        symbol: StoredSymbolKind,
        position: StoredPoint,
        angle_deg: f64,
        color: Option<String>,
    },
    /// v36–40 (`check_orbital_fields`): every key required, `color` as null or the colour.
    /// Validation is left to Document::restore.
    Orbital {
        orbital: StoredOrbitalKind,
        position: StoredPoint,
        size: f64,
        angle_deg: f64,
        fill: StoredOrbitalFill,
        color: Option<String>,
    },
    /// v39–40 (`check_geometry_fields`): every key required, `value` and `color` as null or the
    /// value. Validation is left to Document::restore. Evaluations are never stored.
    Geometry {
        geometry: StoredGeometryKind,
        basis: Vec<StoredGeometryBasis>,
        #[serde(deserialize_with = "required_option")]
        value: Option<f64>,
        color: Option<String>,
    },
    /// v40 (`check_measurement_fields`): every key required, `color` as null or the colour.
    /// Validation is left to Document::restore. Measured values are never stored.
    Measurement {
        measurement: StoredMeasurementKind,
        basis: Vec<StoredGeometryBasis>,
        label_offset: StoredLabelOffset,
        color: Option<String>,
    },
}

/// An image's orientation (v31): clockwise quarter turns 0..=3 after an optional left-right
/// mirror. v1–30 files have none and read as the identity.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredImageOrientation {
    pub(super) quarter_turns: u8,
    pub(super) reflected: bool,
}

/// An image's crop (v37): a rectangle of the stored PNG in its pixels before orientation. v1–36
/// files have none.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredImageCrop {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl From<ImageCrop> for StoredImageCrop {
    fn from(crop: ImageCrop) -> Self {
        Self {
            x: crop.x,
            y: crop.y,
            width: crop.width,
            height: crop.height,
        }
    }
}

impl From<StoredImageCrop> for ImageCrop {
    fn from(stored: StoredImageCrop) -> Self {
        Self {
            x: stored.x,
            y: stored.y,
            width: stored.width,
            height: stored.height,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredCaptionRun {
    #[serde(default)]
    pub(super) shadow: bool,
    #[serde(default)]
    pub(super) outline: bool,
    #[serde(default)]
    pub(super) underline: bool,
    #[serde(default)]
    pub(super) color: Option<String>,
    #[serde(default)]
    pub(super) size_pt: Option<f64>,
    #[serde(default)]
    pub(super) font: Option<StoredFont>,
    pub(super) text: String,
    pub(super) script: StoredCaptionScript,
    #[serde(default)]
    pub(super) style: Option<StoredCaptionStyle>,
    #[serde(default)]
    pub(super) weight: Option<StoredCaptionWeight>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredCaptionAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredCaptionWeight {
    Normal,
    Bold,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredCaptionStyle {
    Normal,
    Italic,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredCaptionScript {
    Baseline,
    Subscript,
    Superscript,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredShape {
    Line,
    Rectangle,
    Ellipse,
    Arrow,
    Polygon,
    Spline,
}

/// A graphic's arrow appearance (v33): a head at each end and the straight-arrow variant. v1–32
/// have none, and a null `arrow` keeps today's appearance.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredArrow {
    pub(super) start: StoredArrowHead,
    pub(super) end: StoredArrowHead,
    pub(super) variant: StoredArrowVariant,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredArrowHead {
    None,
    Full,
    HalfLeft,
    HalfRight,
    Open,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredArrowVariant {
    Single,
    Equilibrium,
    Retrosynthetic,
    Resonance,
}

/// A graphic's style (v34): stroke colour, dash and fill. v1–33 have none, and a null `style`
/// keeps today's appearance. Colours are checked by the domain on restore.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredStyle {
    #[serde(deserialize_with = "required_option")]
    pub(super) color: Option<String>,
    pub(super) dash: StoredDash,
    #[serde(deserialize_with = "required_option")]
    pub(super) fill: Option<String>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredDash {
    Solid,
    Dashed,
    Dotted,
}

/// The glyph of a symbol object (v35); the snake_case names are the stored strings.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredSymbolKind {
    Plus,
    Minus,
    CircledPlus,
    CircledMinus,
    Radical,
    LonePair,
    Dagger,
}

/// The kind of an orbital object (v36); the snake_case names are the stored strings.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredOrbitalKind {
    S,
    Oval,
    Lobe,
    P,
    HybridPlus,
    HybridMinus,
    Dz2Plus,
    Dz2Minus,
    Dxy,
}

/// The fill of an orbital object (v36); the snake_case names are the stored strings.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredOrbitalFill {
    Open,
    Filled,
    Shaded,
}

/// The kind of a geometry object (v39); the snake_case names are the stored strings.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredGeometryKind {
    Centroid,
    PointAtDistance,
    PointAtFraction,
    Line,
    Plane,
    Normal,
}

/// One entry of a geometry object's basis (v39): an atom placement or an existing geometry
/// object. Untagged, so the entry's keys decide; each struct refuses the other shape's keys.
#[derive(Deserialize, Serialize)]
#[serde(untagged)]
pub(super) enum StoredGeometryBasis {
    Atom(StoredAtomBasis),
    Object(StoredObjectBasis),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredAtomBasis {
    pub(super) instance: String,
    pub(super) atom: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredObjectBasis {
    pub(super) object: String,
}

/// The kind of a measurement object (v40); the snake_case names are the stored strings.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredMeasurementKind {
    Distance,
    Angle,
    Dihedral,
}

/// A measurement's label offset (v40) in points: both keys required. Its bounds are left to
/// Document::restore.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredLabelOffset {
    pub(super) dx: f64,
    pub(super) dy: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ScenePosition {
    pub(super) instance: String,
    pub(super) atom: String,
    pub(super) x: f64,
    pub(super) y: f64,
    /// v38: the stored 3D coordinate; absent when none. Version gates are in checks.rs (v4-6
    /// share this shape).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) xyz: Option<StoredXyz>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredSelection {
    pub(super) objects: Vec<String>,
    pub(super) atoms: Vec<String>,
    pub(super) bonds: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredReference {
    pub(super) source: String,
    pub(super) target: StoredReferenceTarget,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum StoredReferenceTarget {
    Object { id: String },
    Atom { id: String },
    Bond { id: String },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredReferenceChange {
    pub(super) reference: StoredReference,
    pub(super) before: bool,
    pub(super) after: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneHistory {
    pub(super) undo: Vec<SceneChangeSet>,
    pub(super) redo: Vec<SceneChangeSet>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SceneChangeSet {
    #[serde(default)]
    pub(super) fragment_displays: Vec<StoredFragmentDisplayChange>,
    #[serde(default)]
    pub(super) abbreviations: Vec<StoredAbbreviationChange>,
    #[serde(default)]
    pub(super) display_labels: Vec<StoredDisplayLabelChange>,
    pub(super) title: Option<StoredChange<String>>,
    #[serde(deserialize_with = "required_option")]
    pub(super) settings: Option<StoredChange<StoredSettings>>,
    /// v32: required, `null` when unchanged; v1–31 forbid the key. The default serves
    /// migration only.
    #[serde(default)]
    pub(super) page_setup: Option<StoredPageSetupChange>,
    pub(super) atoms: Vec<Keyed<AtomState>>,
    pub(super) bonds: Vec<Keyed<BondState>>,
    pub(super) roots: Option<StoredChange<Vec<String>>>,
    pub(super) objects: Vec<Keyed<SceneState>>,
    pub(super) references: Vec<StoredReferenceChange>,
    pub(super) positions: Vec<PositionChange>,
    /// v38: stored 3D coordinate changes; omitted when empty, forbidden in v1-37 (checks.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) coordinates_3d: Vec<Coordinate3dChange>,
    pub(super) stereo: Vec<Keyed<StoredStereoState>>,
    pub(super) stereo_groups: Vec<Keyed<StoredGroup>>,
    pub(super) selection: StoredChange<StoredSelection>,
}

/// Graph membership is explicit. Display text has no chemical interpretation.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredFragmentDisplay {
    pub(super) instance: String,
    pub(super) anchor: String,
    pub(super) members: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) runs: Option<Vec<StoredFragmentDisplayRun>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredFragmentDisplayState {
    pub(super) members: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) runs: Option<Vec<StoredFragmentDisplayRun>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredFragmentDisplayRun {
    pub(super) text: String,
    pub(super) script: StoredCaptionScript,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredFragmentDisplayChange {
    pub(super) instance: String,
    pub(super) anchor: String,
    #[serde(deserialize_with = "required_option")]
    pub(super) before: Option<StoredFragmentDisplayState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) after: Option<StoredFragmentDisplayState>,
}

/// Cosmetic strings are separate from the existing graph membership history.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredDisplayLabel {
    pub(super) instance: String,
    pub(super) anchor: String,
    pub(super) text: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredDisplayLabelChange {
    pub(super) instance: String,
    pub(super) anchor: String,
    #[serde(deserialize_with = "required_option")]
    pub(super) before: Option<String>,
    #[serde(deserialize_with = "required_option")]
    pub(super) after: Option<String>,
}

/// The only supported abbreviation is Et; IDs continue to name real graph atoms.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredAbbreviation {
    pub(super) instance: String,
    pub(super) anchor: String,
    pub(super) terminal: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredAbbreviationChange {
    pub(super) instance: String,
    pub(super) anchor: String,
    #[serde(deserialize_with = "required_option")]
    pub(super) before: Option<String>,
    #[serde(deserialize_with = "required_option")]
    pub(super) after: Option<String>,
}
