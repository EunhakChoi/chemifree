//! The document snapshot: graph, scene, page and placement views.

use chemifree_domain::image::{ImageCrop, ImageOrientation};
use serde::Serialize;

use super::chemistry::{BondOrderDto, BondQueryDto, HydrogensDto, QueryDto, RadicalDto};
use super::page_setup::PageSetupView;
use super::request::SelectionDto;
use super::scene::{
    ArrowStyleDto, CaptionAlignmentDto, CaptionRunDto, FragmentDisplayRunDto, GeometryBasisDto,
    GeometryKindDto, GraphicShapeDto, GraphicStyleDto, LabelOffsetDto, MeasurementKindDto,
    OrbitalFillDto, OrbitalKindDto, ReferenceDto, SymbolKindDto,
};
use super::settings::SettingsDto;
use super::stereo::{MarkDto, StereoView};

/// `atoms` and `bonds` are the chemical graph, `molecule`; `scene` places it on the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DocumentView {
    /// Plain display text never defines chemistry; every member remains in the graph.
    pub fragment_displays: Vec<FragmentDisplayView>,
    /// Et is display metadata; all graph IDs and coordinates remain present.
    pub abbreviations: Vec<AbbreviationView>,
    pub id: String,
    pub title: String,
    pub revision: u64,
    pub atoms: Vec<AtomView>,
    pub bonds: Vec<BondView>,
    pub molecule: MoleculeView,
    pub scene: SceneView,
    pub selection: SelectionDto,
    pub settings: SettingsDto,
    /// The optional page grid laid over the canvas, with its derived orientation. Added within
    /// v1; always present, `null` when the document has none. `scene.pages` keeps its one page.
    pub page_setup: Option<PageSetupView>,
    /// Stated stereo configurations. Added within v1; always present, with empty lists when no
    /// configuration is stated. No record means "unspecified": it says nothing about whether an
    /// atom or bond is stereogenic.
    pub stereo: StereoView,
}

/// A bounded explicit fragment contraction, independent of Et metadata.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FragmentDisplayView {
    pub instance: String,
    pub anchor: String,
    pub members: Vec<String>,
    pub text: String,
    pub runs: Vec<FragmentDisplayRunDto>,
}

/// The two real graph atoms represented by a per-placement Et label.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AbbreviationView {
    pub display_label: String,
    pub instance: String,
    pub anchor: String,
    pub terminal: String,
}

impl DocumentView {
    /// Whether the drawing holds any stereo mark or stated configuration, of any kind
    /// (including wavy, crossed, and `unknown`). Operations that ignore stereo say so when this
    /// is true.
    pub fn holds_stereo(&self) -> bool {
        !self.stereo.atoms.is_empty()
            || !self.stereo.bonds.is_empty()
            || self.bonds.iter().any(|bond| bond.mark.is_some())
    }
}

/// Positions are scene points; x grows right and y grows down.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AtomView {
    pub id: String,
    /// The element symbol, or for a query atom its label (see [`query_label`](super::chemistry::query_label)), which is not
    /// an element symbol: `kind` says which.
    pub element: String,
    pub charge: i8,
    pub isotope: Option<u16>,
    /// The atom's position in the first scene instance, kept for v1 clients.
    pub position: PositionView,
    /// `element` or `query`. This and the fields below were added within v1.
    pub kind: AtomKindView,
    /// The query a query atom stands for; null for an element.
    pub query: Option<QueryDto>,
    /// `{"mode": "inferred"}` has no stored count; inspection may derive one separately.
    pub hydrogens: HydrogensDto,
    pub radical: RadicalDto,
    /// Ascending, 1-4; empty when there are none.
    pub attachment_points: Vec<u8>,
    /// The atom's stored 3D coordinate in the first scene instance (angstrom); absent when it has
    /// none. Added within v1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xyz: Option<Coordinates3dView>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AtomKindView {
    Element,
    Query,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MoleculeView {
    pub id: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SceneView {
    pub pages: Vec<PageView>,
    /// In order; the first one's positions are `atoms[].position`.
    pub instances: Vec<InstanceView>,
    /// Page roots and all objects in depth-first drawing order.
    pub roots: Vec<String>,
    pub objects: Vec<SceneObjectView>,
    pub references: Vec<ReferenceDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SceneObjectView {
    Caption {
        id: String,
        parent: Option<String>,
        anchor: PositionView,
        alignment: CaptionAlignmentDto,
        runs: Vec<CaptionRunDto>,
    },
    Instance {
        id: String,
        parent: Option<String>,
        molecule: &'static str,
    },
    Group {
        id: String,
        parent: Option<String>,
        children: Vec<String>,
    },
    Image {
        id: String,
        parent: Option<String>,
        mime_type: &'static str,
        data_base64: String,
        origin: PositionView,
        size_pt: PositionView,
        orientation: ImageOrientationView,
        /// Null draws the whole stored PNG; always present (P36 S5a).
        crop: Option<ImageCropView>,
        pixel_width: u32,
        pixel_height: u32,
    },
    Graphic {
        id: String,
        parent: Option<String>,
        line_width_pt: Option<f64>,
        arrow: Option<ArrowStyleDto>,
        /// Null draws the default style; always present (P36 S2a).
        style: Option<GraphicStyleDto>,
        shape: GraphicShapeDto,
        points: Vec<PositionView>,
    },
    /// A scientific symbol (P36 S3a): its glyph, centre, clockwise angle in [0, 360) and colour
    /// (null draws the default). Always all keys.
    Symbol {
        id: String,
        parent: Option<String>,
        symbol: SymbolKindDto,
        position: PositionView,
        angle_deg: f64,
        color: Option<String>,
    },
    /// An orbital (P36 S4a): its kind, nucleus position, lobe length in pt, clockwise angle in
    /// [0, 360), fill and colour (null draws the default). Always all keys.
    Orbital {
        id: String,
        parent: Option<String>,
        orbital: OrbitalKindDto,
        position: PositionView,
        size: f64,
        angle_deg: f64,
        fill: OrbitalFillDto,
        color: Option<String>,
    },
    /// A geometry object (P37 S2a1): its kind, ordered basis, value (null for a kind without one)
    /// and colour (null is the default). No computed values: see `document.geometry_inspect`. Drawn
    /// since S2a2. Always all keys.
    Geometry {
        id: String,
        parent: Option<String>,
        geometry: GeometryKindDto,
        basis: Vec<GeometryBasisDto>,
        value: Option<f64>,
        color: Option<String>,
    },
    /// A measurement (P37 S3a): its kind, ordered basis, label offset in pt and colour (null is
    /// the default). No measured values: see `document.geometry_inspect`. Not drawn until S3b.
    /// Always all keys.
    Measurement {
        id: String,
        parent: Option<String>,
        measurement: MeasurementKindDto,
        basis: Vec<GeometryBasisDto>,
        label_offset: LabelOffsetDto,
        color: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PageView {
    pub id: &'static str,
}

/// A molecule scene instance: the molecule drawn on a page, one position per atom.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InstanceView {
    pub id: String,
    pub page: &'static str,
    pub molecule: &'static str,
    pub positions: Vec<AtomPositionView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AtomPositionView {
    pub atom: String,
    pub x: f64,
    pub y: f64,
    /// This placement's stored 3D coordinate (angstrom); absent when it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xyz: Option<Coordinates3dView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PositionView {
    pub x: f64,
    pub y: f64,
}

/// A stored 3D atom coordinate in angstrom, independent of the 2D drawing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Coordinates3dView {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// How an image's stored PNG is drawn in its displayed box (`origin`, `size_pt`): first mirrored
/// left-right when `reflected`, then turned `quarter_turns` x 90 degrees clockwise about the box
/// center.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct ImageOrientationView {
    pub quarter_turns: u8,
    pub reflected: bool,
}

impl From<ImageOrientation> for ImageOrientationView {
    fn from(orientation: ImageOrientation) -> Self {
        Self {
            quarter_turns: orientation.quarter_turns,
            reflected: orientation.reflected,
        }
    }
}

/// The part of an image's stored PNG drawn in its box (P36 S5a), in the PNG's pixels before
/// orientation; `null` draws the whole PNG.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct ImageCropView {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl From<ImageCrop> for ImageCropView {
    fn from(crop: ImageCrop) -> Self {
        Self {
            x: crop.x,
            y: crop.y,
            width: crop.width,
            height: crop.height,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BondView {
    pub id: String,
    /// The donor when `order` is `dative`.
    pub begin: String,
    pub end: String,
    pub order: BondOrderDto,
    /// What a bond of order `query` stands for; null otherwise. Added within v1.
    pub query: Option<BondQueryDto>,
    /// How the bond is drawn; null for a plain bond. Added within v1. A drawing fact only: it
    /// states no configuration, and `null` means "plain", not "non-stereogenic".
    pub mark: Option<MarkDto>,
}
