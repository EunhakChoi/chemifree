//! Scene object, reference, arrangement, transform and caption shapes.

use chemifree_domain::scene::arrow::{Head, Variant};
use chemifree_domain::scene::{
    AlignMode, ArrowStyle, CaptionAlignment, CaptionRun, CaptionScript, CaptionStyle,
    CaptionWeight, DistributionAxis, GeometryBasis, GeometryKind, GraphicDash, GraphicStyle,
    LabelOffset, MeasurementKind, ObjectArrangement, OrbitalFill, OrbitalKind, SelectionTransform,
    SymbolKind,
};
use serde::{Deserialize, Serialize};

use super::settings::{LabelFontDto, font_view};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum GraphicShapeDto {
    Line,
    Rectangle,
    Ellipse,
    Arrow,
    Polygon,
    Spline,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ArrowHeadDto {
    None,
    Full,
    HalfLeft,
    HalfRight,
    Open,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ArrowVariantDto {
    Single,
    Equilibrium,
    Retrosynthetic,
    Resonance,
}

/// An arrow or spline graphic's arrow appearance. Appearance only: no reaction or electron role.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ArrowStyleDto {
    pub start: ArrowHeadDto,
    pub end: ArrowHeadDto,
    pub variant: ArrowVariantDto,
}

impl From<ArrowStyle> for ArrowStyleDto {
    fn from(style: ArrowStyle) -> Self {
        Self {
            start: head_to_dto(style.start),
            end: head_to_dto(style.end),
            variant: match style.variant {
                Variant::Single => ArrowVariantDto::Single,
                Variant::Equilibrium => ArrowVariantDto::Equilibrium,
                Variant::Retrosynthetic => ArrowVariantDto::Retrosynthetic,
                Variant::Resonance => ArrowVariantDto::Resonance,
            },
        }
    }
}

impl From<ArrowStyleDto> for ArrowStyle {
    fn from(style: ArrowStyleDto) -> Self {
        Self {
            start: head_from_dto(style.start),
            end: head_from_dto(style.end),
            variant: match style.variant {
                ArrowVariantDto::Single => Variant::Single,
                ArrowVariantDto::Equilibrium => Variant::Equilibrium,
                ArrowVariantDto::Retrosynthetic => Variant::Retrosynthetic,
                ArrowVariantDto::Resonance => Variant::Resonance,
            },
        }
    }
}

fn head_to_dto(head: Head) -> ArrowHeadDto {
    match head {
        Head::None => ArrowHeadDto::None,
        Head::Full => ArrowHeadDto::Full,
        Head::HalfLeft => ArrowHeadDto::HalfLeft,
        Head::HalfRight => ArrowHeadDto::HalfRight,
        Head::Open => ArrowHeadDto::Open,
    }
}

fn head_from_dto(head: ArrowHeadDto) -> Head {
    match head {
        ArrowHeadDto::None => Head::None,
        ArrowHeadDto::Full => Head::Full,
        ArrowHeadDto::HalfLeft => Head::HalfLeft,
        ArrowHeadDto::HalfRight => Head::HalfRight,
        ArrowHeadDto::Open => Head::Open,
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum GraphicDashDto {
    Solid,
    Dashed,
    Dotted,
}

/// A graphic's stroke colour, dash and fill (P36 S2a). Appearance only. Every key is required;
/// `color` and `fill` are null or canonical opaque `#RRGGBB` with uppercase hex digits, which the
/// domain checks (reason `graphic_style_invalid`). Only a rectangle, ellipse or polygon may hold a
/// fill.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct GraphicStyleDto {
    #[serde(deserialize_with = "super::command::nullable")]
    #[cfg_attr(
        feature = "schema",
        schemars(schema_with = "super::schema::nullable::<String>")
    )]
    pub color: Option<String>,
    pub dash: GraphicDashDto,
    #[serde(deserialize_with = "super::command::nullable")]
    #[cfg_attr(
        feature = "schema",
        schemars(schema_with = "super::schema::nullable::<String>")
    )]
    pub fill: Option<String>,
}

impl From<GraphicStyle> for GraphicStyleDto {
    fn from(style: GraphicStyle) -> Self {
        Self {
            color: style.color,
            dash: match style.dash {
                GraphicDash::Solid => GraphicDashDto::Solid,
                GraphicDash::Dashed => GraphicDashDto::Dashed,
                GraphicDash::Dotted => GraphicDashDto::Dotted,
            },
            fill: style.fill,
        }
    }
}

impl From<GraphicStyleDto> for GraphicStyle {
    fn from(style: GraphicStyleDto) -> Self {
        Self {
            color: style.color,
            dash: match style.dash {
                GraphicDashDto::Solid => GraphicDash::Solid,
                GraphicDashDto::Dashed => GraphicDash::Dashed,
                GraphicDashDto::Dotted => GraphicDash::Dotted,
            },
            fill: style.fill,
        }
    }
}

/// The part of the stored PNG an image shows (`set_image_crop`, P36 S5a), in the PNG's pixels
/// before orientation. The values are read as JSON numbers so that a fraction or a negative value
/// is refused as `invalid_command` with reason `image_crop_invalid`, not as a malformed body.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ImageCropDto {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A scientific symbol's glyph (P36 S3a). Appearance only: no charge, radical, electron or
/// reaction meaning.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SymbolKindDto {
    Plus,
    Minus,
    CircledPlus,
    CircledMinus,
    Radical,
    LonePair,
    Dagger,
}

impl SymbolKindDto {
    /// The wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Plus => "plus",
            Self::Minus => "minus",
            Self::CircledPlus => "circled_plus",
            Self::CircledMinus => "circled_minus",
            Self::Radical => "radical",
            Self::LonePair => "lone_pair",
            Self::Dagger => "dagger",
        }
    }
}

impl From<SymbolKind> for SymbolKindDto {
    fn from(kind: SymbolKind) -> Self {
        match kind {
            SymbolKind::Plus => SymbolKindDto::Plus,
            SymbolKind::Minus => SymbolKindDto::Minus,
            SymbolKind::CircledPlus => SymbolKindDto::CircledPlus,
            SymbolKind::CircledMinus => SymbolKindDto::CircledMinus,
            SymbolKind::Radical => SymbolKindDto::Radical,
            SymbolKind::LonePair => SymbolKindDto::LonePair,
            SymbolKind::Dagger => SymbolKindDto::Dagger,
        }
    }
}

impl From<SymbolKindDto> for SymbolKind {
    fn from(kind: SymbolKindDto) -> Self {
        match kind {
            SymbolKindDto::Plus => SymbolKind::Plus,
            SymbolKindDto::Minus => SymbolKind::Minus,
            SymbolKindDto::CircledPlus => SymbolKind::CircledPlus,
            SymbolKindDto::CircledMinus => SymbolKind::CircledMinus,
            SymbolKindDto::Radical => SymbolKind::Radical,
            SymbolKindDto::LonePair => SymbolKind::LonePair,
            SymbolKindDto::Dagger => SymbolKind::Dagger,
        }
    }
}

/// An orbital's kind (P36 S4a). Appearance only: no electron, bonding or reaction meaning.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum OrbitalKindDto {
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

impl OrbitalKindDto {
    /// The wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::S => "s",
            Self::Oval => "oval",
            Self::Lobe => "lobe",
            Self::P => "p",
            Self::HybridPlus => "hybrid_plus",
            Self::HybridMinus => "hybrid_minus",
            Self::Dz2Plus => "dz2_plus",
            Self::Dz2Minus => "dz2_minus",
            Self::Dxy => "dxy",
        }
    }
}

impl From<OrbitalKind> for OrbitalKindDto {
    fn from(kind: OrbitalKind) -> Self {
        match kind {
            OrbitalKind::S => OrbitalKindDto::S,
            OrbitalKind::Oval => OrbitalKindDto::Oval,
            OrbitalKind::Lobe => OrbitalKindDto::Lobe,
            OrbitalKind::P => OrbitalKindDto::P,
            OrbitalKind::HybridPlus => OrbitalKindDto::HybridPlus,
            OrbitalKind::HybridMinus => OrbitalKindDto::HybridMinus,
            OrbitalKind::Dz2Plus => OrbitalKindDto::Dz2Plus,
            OrbitalKind::Dz2Minus => OrbitalKindDto::Dz2Minus,
            OrbitalKind::Dxy => OrbitalKindDto::Dxy,
        }
    }
}

impl From<OrbitalKindDto> for OrbitalKind {
    fn from(kind: OrbitalKindDto) -> Self {
        match kind {
            OrbitalKindDto::S => OrbitalKind::S,
            OrbitalKindDto::Oval => OrbitalKind::Oval,
            OrbitalKindDto::Lobe => OrbitalKind::Lobe,
            OrbitalKindDto::P => OrbitalKind::P,
            OrbitalKindDto::HybridPlus => OrbitalKind::HybridPlus,
            OrbitalKindDto::HybridMinus => OrbitalKind::HybridMinus,
            OrbitalKindDto::Dz2Plus => OrbitalKind::Dz2Plus,
            OrbitalKindDto::Dz2Minus => OrbitalKind::Dz2Minus,
            OrbitalKindDto::Dxy => OrbitalKind::Dxy,
        }
    }
}

/// An orbital's fill (P36 S4a): open (no fill), filled (the stroke colour) or shaded (a 30% tint).
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum OrbitalFillDto {
    #[default]
    Open,
    Filled,
    Shaded,
}

impl OrbitalFillDto {
    /// The wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Filled => "filled",
            Self::Shaded => "shaded",
        }
    }
}

impl From<OrbitalFill> for OrbitalFillDto {
    fn from(fill: OrbitalFill) -> Self {
        match fill {
            OrbitalFill::Open => OrbitalFillDto::Open,
            OrbitalFill::Filled => OrbitalFillDto::Filled,
            OrbitalFill::Shaded => OrbitalFillDto::Shaded,
        }
    }
}

impl From<OrbitalFillDto> for OrbitalFill {
    fn from(fill: OrbitalFillDto) -> Self {
        match fill {
            OrbitalFillDto::Open => OrbitalFill::Open,
            OrbitalFillDto::Filled => OrbitalFill::Filled,
            OrbitalFillDto::Shaded => OrbitalFill::Shaded,
        }
    }
}

/// A geometry object's kind (P37 S2a1). No chemical meaning.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum GeometryKindDto {
    Centroid,
    PointAtDistance,
    PointAtFraction,
    Line,
    Plane,
    Normal,
}

impl GeometryKindDto {
    /// The wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Centroid => "centroid",
            Self::PointAtDistance => "point_at_distance",
            Self::PointAtFraction => "point_at_fraction",
            Self::Line => "line",
            Self::Plane => "plane",
            Self::Normal => "normal",
        }
    }
}

impl From<GeometryKind> for GeometryKindDto {
    fn from(kind: GeometryKind) -> Self {
        match kind {
            GeometryKind::Centroid => GeometryKindDto::Centroid,
            GeometryKind::PointAtDistance => GeometryKindDto::PointAtDistance,
            GeometryKind::PointAtFraction => GeometryKindDto::PointAtFraction,
            GeometryKind::Line => GeometryKindDto::Line,
            GeometryKind::Plane => GeometryKindDto::Plane,
            GeometryKind::Normal => GeometryKindDto::Normal,
        }
    }
}

impl From<GeometryKindDto> for GeometryKind {
    fn from(kind: GeometryKindDto) -> Self {
        match kind {
            GeometryKindDto::Centroid => GeometryKind::Centroid,
            GeometryKindDto::PointAtDistance => GeometryKind::PointAtDistance,
            GeometryKindDto::PointAtFraction => GeometryKind::PointAtFraction,
            GeometryKindDto::Line => GeometryKind::Line,
            GeometryKindDto::Plane => GeometryKind::Plane,
            GeometryKindDto::Normal => GeometryKind::Normal,
        }
    }
}

/// One atom placement of a geometry basis: a scene instance and an atom. The atom may be
/// `$N` in commands.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AtomBasisDto {
    pub instance: String,
    pub atom: String,
}

/// A geometry object of a geometry basis. It may be `$N` in commands.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ObjectBasisDto {
    pub object: String,
}

/// One ordered basis entry: `{instance, atom}` or `{object}`.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum GeometryBasisDto {
    Atom(AtomBasisDto),
    Object(ObjectBasisDto),
}

impl From<GeometryBasis> for GeometryBasisDto {
    fn from(basis: GeometryBasis) -> Self {
        match basis {
            GeometryBasis::Atom(key) => Self::Atom(AtomBasisDto {
                instance: key.instance.to_string(),
                atom: key.atom.to_string(),
            }),
            GeometryBasis::Object(object) => Self::Object(ObjectBasisDto {
                object: object.to_string(),
            }),
        }
    }
}

/// A measurement's kind (P37 S3a). Not drawn until S3b.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MeasurementKindDto {
    Distance,
    Angle,
    Dihedral,
}

impl MeasurementKindDto {
    /// The wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Distance => "distance",
            Self::Angle => "angle",
            Self::Dihedral => "dihedral",
        }
    }
}

impl From<MeasurementKind> for MeasurementKindDto {
    fn from(kind: MeasurementKind) -> Self {
        match kind {
            MeasurementKind::Distance => MeasurementKindDto::Distance,
            MeasurementKind::Angle => MeasurementKindDto::Angle,
            MeasurementKind::Dihedral => MeasurementKindDto::Dihedral,
        }
    }
}

impl From<MeasurementKindDto> for MeasurementKind {
    fn from(kind: MeasurementKindDto) -> Self {
        match kind {
            MeasurementKindDto::Distance => MeasurementKind::Distance,
            MeasurementKindDto::Angle => MeasurementKind::Angle,
            MeasurementKindDto::Dihedral => MeasurementKind::Dihedral,
        }
    }
}

/// A measurement label's offset in pt (P37 S3a). Each value must be finite with |value| <= 1000;
/// the domain refuses others with `measurement_invalid`.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LabelOffsetDto {
    pub dx: f64,
    pub dy: f64,
}

impl From<LabelOffset> for LabelOffsetDto {
    fn from(offset: LabelOffset) -> Self {
        Self {
            dx: offset.dx,
            dy: offset.dy,
        }
    }
}

impl From<LabelOffsetDto> for LabelOffset {
    fn from(offset: LabelOffsetDto) -> Self {
        Self {
            dx: offset.dx,
            dy: offset.dy,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum DeleteModeDto {
    Subtree,
    ObjectOnly,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ReferenceTargetDto {
    Object { id: String },
    Atom { id: String },
    Bond { id: String },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceDto {
    pub source: String,
    pub target: ReferenceTargetDto,
}

/// Geometry-only rigid arrangements of outermost selected scene objects.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ArrangementModeDto {
    AlignLeft,
    AlignHorizontalCenter,
    AlignRight,
    AlignTop,
    AlignVerticalCenter,
    AlignBottom,
    DistributeHorizontal,
    DistributeVertical,
}

impl From<ArrangementModeDto> for ObjectArrangement {
    fn from(mode: ArrangementModeDto) -> Self {
        match mode {
            ArrangementModeDto::AlignLeft => Self::Align(AlignMode::Left),
            ArrangementModeDto::AlignHorizontalCenter => Self::Align(AlignMode::HorizontalCenter),
            ArrangementModeDto::AlignRight => Self::Align(AlignMode::Right),
            ArrangementModeDto::AlignTop => Self::Align(AlignMode::Top),
            ArrangementModeDto::AlignVerticalCenter => Self::Align(AlignMode::VerticalCenter),
            ArrangementModeDto::AlignBottom => Self::Align(AlignMode::Bottom),
            ArrangementModeDto::DistributeHorizontal => {
                Self::Distribute(DistributionAxis::Horizontal)
            }
            ArrangementModeDto::DistributeVertical => Self::Distribute(DistributionAxis::Vertical),
        }
    }
}

/// Geometry-only transform about an explicit page-coordinate pivot.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SelectionTransformDto {
    Rotate { degrees: f64 },
    // Empty struct variants keep deny_unknown_fields effective for reflection objects.
    ReflectHorizontal {},
    ReflectVertical {},
}

impl From<SelectionTransformDto> for SelectionTransform {
    fn from(transform: SelectionTransformDto) -> Self {
        match transform {
            SelectionTransformDto::Rotate { degrees } => Self::Rotate { degrees },
            SelectionTransformDto::ReflectHorizontal {} => Self::ReflectHorizontal,
            SelectionTransformDto::ReflectVertical {} => Self::ReflectVertical,
        }
    }
}

/// Fragment runs inherit document label style and vary only their baseline treatment.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FragmentDisplayRunDto {
    pub text: String,
    pub script: CaptionScriptDto,
}

/// Physical alignment of a complete caption, independent of paragraph direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CaptionAlignmentDto {
    #[default]
    Left,
    Center,
    Right,
}

impl From<CaptionAlignmentDto> for CaptionAlignment {
    fn from(value: CaptionAlignmentDto) -> Self {
        match value {
            CaptionAlignmentDto::Left => Self::Left,
            CaptionAlignmentDto::Center => Self::Center,
            CaptionAlignmentDto::Right => Self::Right,
        }
    }
}

impl From<CaptionAlignment> for CaptionAlignmentDto {
    fn from(value: CaptionAlignment) -> Self {
        match value {
            CaptionAlignment::Left => Self::Left,
            CaptionAlignment::Center => Self::Center,
            CaptionAlignment::Right => Self::Right,
        }
    }
}

/// A complete run value; it carries no byte or UTF-16 substring indices.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CaptionRunDto {
    /// Omission means false; null and non-booleans are malformed.
    #[serde(default)]
    pub shadow: bool,
    /// Omission means false; null and non-booleans are malformed.
    #[serde(default)]
    pub outline: bool,
    /// Omission means false; null and non-booleans are malformed.
    #[serde(default)]
    pub underline: bool,
    /// Null or omission follows the theme foreground; overrides are opaque sRGB #RRGGBB.
    #[serde(default)]
    pub color: Option<String>,
    /// Null or omission dynamically follows the document label size (finite 4–72 pt).
    #[serde(default)]
    pub size_pt: Option<f64>,
    /// Null or omission follows the document label font.
    #[serde(default)]
    pub font: Option<LabelFontDto>,
    pub text: String,
    pub script: CaptionScriptDto,
    #[serde(default)]
    pub style: CaptionStyleDto,
    #[serde(default)]
    pub weight: CaptionWeightDto,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CaptionScriptDto {
    Baseline,
    Subscript,
    Superscript,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CaptionWeightDto {
    #[default]
    Normal,
    Bold,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CaptionStyleDto {
    #[default]
    Normal,
    Italic,
}

impl From<&CaptionRun> for CaptionRunDto {
    fn from(run: &CaptionRun) -> Self {
        Self {
            shadow: run.shadow,
            outline: run.outline,
            underline: run.underline,
            color: run.color.clone(),
            size_pt: run.size_pt,
            font: run.font.map(font_view),
            text: run.text.clone(),
            style: match run.style {
                CaptionStyle::Normal => CaptionStyleDto::Normal,
                CaptionStyle::Italic => CaptionStyleDto::Italic,
            },
            weight: match run.weight {
                CaptionWeight::Normal => CaptionWeightDto::Normal,
                CaptionWeight::Bold => CaptionWeightDto::Bold,
            },
            script: match run.script {
                CaptionScript::Baseline => CaptionScriptDto::Baseline,
                CaptionScript::Subscript => CaptionScriptDto::Subscript,
                CaptionScript::Superscript => CaptionScriptDto::Superscript,
            },
        }
    }
}
