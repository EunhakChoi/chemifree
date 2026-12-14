//! Scene objects on a document's page and the selection that names them.
//!
//! The page holds an ordered containment tree of scene objects: molecule scene instances (each
//! draws the document's chemical graph with one position per atom), groups (which contain other
//! objects), simple graphics (a line, rectangle, ellipse, arrow, polygon, or spline), scientific
//! symbols (free-floating glyphs with no chemical meaning), orbitals (free-floating outlines
//! with no chemical meaning), geometry objects (points, lines, planes and normals derived live
//! from atom placements and other geometry objects, with no chemical meaning, drawn since P37
//! S2a2), and measurements (distance, angle and dihedral annotations evaluated live, drawn
//! since P37 S3b). Each object has exactly one parent, the page or a group, and its place among
//! that parent's children is its drawing order.
//! All kinds share one identifier space (`s1`, `s2`, …) that is never reused.
//!
//! A selection names scene objects, atoms, and bonds. It is document state: each history entry
//! records the selection before and after its change, and undo and redo restore it with the
//! content.

mod arrangement;
pub mod arrow;
pub(crate) mod geometry;
pub mod graphic_style;
pub(crate) mod measurement;
mod orbital;
mod symbol;
mod transform;

pub(crate) use arrangement::plan as plan_arrangement;
pub use arrangement::{
    AlignMode, ArrangementPlan, ArrangementTranslation, ArrangementUnit, Bounds, DistributionAxis,
    ObjectArrangement,
};
pub use arrow::ArrowStyle;
pub use geometry::{
    ANGSTROM_PER_BOND_LENGTH, GEOMETRY_MODEL_ID, GEOMETRY_TOLERANCE, Geometry, GeometryBasis,
    GeometryBasisRef, GeometryEvaluation, GeometryKind, GeometryState, GeometryValue,
    MAX_GEOMETRY_BASIS, MAX_GEOMETRY_DEPTH, MAX_GEOMETRY_DISTANCE, MAX_GEOMETRY_FRACTION,
    SpaceEvaluation,
};
pub use graphic_style::{GraphicDash, GraphicStyle};
pub use measurement::{
    LabelOffset, MAX_LABEL_OFFSET, Measurement, MeasurementEvaluation, MeasurementKind,
    MeasurementSpace, MeasurementUnit,
};
pub use orbital::{DEFAULT_ORBITAL_SIZE, ORBITAL_SIZE_RANGE, Orbital, OrbitalFill, OrbitalKind};
pub use symbol::{Symbol, SymbolKind};
pub(crate) use transform::PreparedTransform;
pub use transform::{
    SelectionTransform, TransformPlan, TransformedGraphic, TransformedImage, TransformedOrbital,
    TransformedPosition, TransformedSymbol,
};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::document::{AtomId, BondId, EditError, ObjectId, Point, PositionKey, Vector};
use crate::image::Image;
use crate::settings::{LABEL_SIZE_RANGE, LINE_WIDTH_RANGE, LabelFont, SettingsError};

/// Scene objects a document holds, of every kind together.
pub const MAX_OBJECTS: usize = 1_000;
/// Internal resource-budget policy for one polygon; not a chemical constraint.
pub const MAX_POLYGON_VERTICES: usize = 64;
/// How deeply objects nest: a page root is at depth 1, a group's child one deeper.
pub const MAX_DEPTH: usize = 16;
/// Directed references held separately from the containment tree.
pub const MAX_REFERENCES: usize = 4_096;

/// The target of a scene object's reference. These links carry no chemical interpretation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReferenceTarget {
    Object(ObjectId),
    Atom(AtomId),
    Bond(BondId),
}

impl fmt::Display for ReferenceTarget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Object(id) => write!(formatter, "scene object {id}"),
            Self::Atom(id) => write!(formatter, "atom {id}"),
            Self::Bond(id) => write!(formatter, "bond {id}"),
        }
    }
}

/// A directed link owned by one scene object, independent of containment and drawing order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SceneReference {
    pub source: ObjectId,
    pub target: ReferenceTarget,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GraphicShape {
    Line,
    /// An axis-aligned rectangle between two opposite corners.
    Rectangle,
    /// A stroke-only axis-aligned ellipse between two opposite bounding-box corners.
    Ellipse,
    /// A line with its head at the second point.
    Arrow,
    /// An ordered, closed, stroke-only path with bounded vertices.
    Polygon,
    /// A single open cubic Bézier in P0, C1, C2, P3 order; no interpolation semantics.
    Spline,
}

/// A simple graphic. It records geometry only; it has no chemical meaning.
#[derive(Clone, Debug, PartialEq)]
pub struct Graphic {
    /// None inherits the document line width dynamically; Some is an explicit point value.
    pub line_width_pt: Option<f64>,
    /// None draws the shape's default: an arrow's full head at its second point, no head on a spline.
    pub arrow: Option<ArrowStyle>,
    /// None draws the default style (theme foreground stroke, solid, no fill); Some is an explicit, non-default style (P36 S2a).
    pub style: Option<GraphicStyle>,
    pub shape: GraphicShape,
    /// Exactly two endpoints/corners for the original shapes, 3–64 ordered polygon vertices, or four cubic defining points.
    pub points: Vec<Point>,
}

impl Graphic {
    pub(crate) fn validate(&self) -> Result<(), EditError> {
        let valid_count = match self.shape {
            GraphicShape::Spline => self.points.len() == 4,
            GraphicShape::Polygon => (3..=MAX_POLYGON_VERTICES).contains(&self.points.len()),
            _ => self.points.len() == 2,
        };
        if !valid_count {
            return Err(EditError::GraphicGeometryInvalid);
        }
        if self
            .line_width_pt
            .is_some_and(|width| !width.is_finite() || !LINE_WIDTH_RANGE.contains(&width))
        {
            return Err(SettingsError::LineWidthOutOfRange.into());
        }
        if let Some(arrow) = self.arrow {
            arrow.validate_for(self.shape)?;
        }
        if let Some(style) = &self.style {
            style.validate_for(self.shape)?;
        }
        Ok(())
    }

    pub(crate) fn translated(&self, delta: Vector) -> Result<Self, EditError> {
        Ok(Self {
            line_width_pt: self.line_width_pt,
            arrow: self.arrow,
            style: self.style.clone(),
            shape: self.shape,
            points: self
                .points
                .iter()
                .map(|point| point.translated(delta))
                .collect::<Result<_, _>>()?,
        })
    }
}

/// A run's explicit baseline treatment. Text is not parsed as a chemical formula.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaptionScript {
    Baseline,
    Subscript,
    Superscript,
}

/// Physical horizontal alignment of the complete caption advance at its fixed anchor.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CaptionAlignment {
    #[default]
    Left,
    Center,
    Right,
}

/// Explicit caption run weight, independent of script and chemical meaning.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CaptionWeight {
    #[default]
    Normal,
    Bold,
}

/// Explicit caption run style, independent of script and chemical meaning.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CaptionStyle {
    #[default]
    Normal,
    Italic,
}

/// Text stored verbatim: no Unicode normalization or index-based edits.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptionRun {
    /// Offset translucent ink; independent of advance and chemical meaning.
    pub shadow: bool,
    /// Hollow glyphs; independent of underline, text advance and chemical meaning.
    pub outline: bool,
    /// Independent decoration; does not change text advance or chemical meaning.
    pub underline: bool,
    /// None inherits the current foreground; overrides are opaque canonical sRGB #RRGGBB.
    pub color: Option<String>,
    /// None follows the document label size dynamically; overrides are finite 4–72 pt.
    pub size_pt: Option<f64>,
    /// None follows the document label font; overrides use the same closed vocabulary.
    pub font: Option<LabelFont>,
    pub text: String,
    pub script: CaptionScript,
    pub weight: CaptionWeight,
    pub style: CaptionStyle,
}

/// A single-line independent annotation, with a fixed baseline anchor and physical horizontal alignment.
#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub alignment: CaptionAlignment,
    pub anchor: Point,
    pub runs: Vec<CaptionRun>,
}

/// Shared single-line text profile for captions and cosmetic graph display labels.
pub(crate) fn valid_caption_run_text(text: &str) -> bool {
    !text.is_empty()
        && !text
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

/// Shared colour profile for caption runs and graphic styles: canonical opaque sRGB `#RRGGBB`
/// with uppercase ASCII hex digits.
pub(crate) fn valid_canonical_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color.as_bytes()[1..]
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(byte))
}

/// `angle_deg` modulo 360 in `[0, 360)`, or `None` when it is not finite. `rem_euclid` can return
/// -0.0, and it can round a tiny negative input up to 360.0; both results become 0.
pub(crate) fn normalized_angle(angle_deg: f64) -> Option<f64> {
    if !angle_deg.is_finite() {
        return None;
    }
    let angle = angle_deg.rem_euclid(360.0);
    Some(if angle == 0.0 || angle >= 360.0 {
        0.0
    } else {
        angle
    })
}

/// Whether a stored angle lies in `[0, 360)` and is not negative zero.
pub(crate) fn valid_angle(angle_deg: f64) -> bool {
    (0.0..360.0).contains(&angle_deg) && !(angle_deg == 0.0 && angle_deg.is_sign_negative())
}

/// The angle of a symbol or orbital after a selection transform, or `None` for a non-finite
/// result. A rotation adds to it and a reflection mirrors it.
pub(crate) fn turned_angle(angle_deg: f64, transform: SelectionTransform) -> Option<f64> {
    match transform {
        // Normalizing the turn first makes a whole-turn rotation add exactly 0, so the angle
        // is unchanged bit for bit.
        SelectionTransform::Rotate { degrees } => {
            normalized_angle(angle_deg + normalized_angle(degrees)?)
        }
        SelectionTransform::ReflectHorizontal => normalized_angle(180.0 - angle_deg),
        SelectionTransform::ReflectVertical => normalized_angle(-angle_deg),
    }
}

impl Caption {
    /// Validate edits and every restored/history state without truncating input.
    ///
    /// # Errors
    /// Returns `CaptionInvalid` for empty, over-limit, multiline or control-bearing text,
    /// a nonfinite/out-of-range run size, or a noncanonical color.
    pub fn validate(&self) -> Result<(), EditError> {
        let bytes: usize = self.runs.iter().map(|run| run.text.len()).sum();
        if self.runs.is_empty()
            || self.runs.len() > 32
            || bytes > 16_384
            || self.runs.iter().any(|run| {
                run.color
                    .as_deref()
                    .is_some_and(|color| !valid_canonical_color(color))
                    || run
                        .size_pt
                        .is_some_and(|size| !size.is_finite() || !LABEL_SIZE_RANGE.contains(&size))
                    || !valid_caption_run_text(&run.text)
            })
            || !self
                .runs
                .iter()
                .any(|run| run.text.chars().any(|ch| !ch.is_whitespace()))
        {
            return Err(EditError::CaptionInvalid);
        }
        Ok(())
    }
}

/// One scene object's own state. Containment is kept here for groups (their ordered children)
/// and by the tree for page roots.
#[derive(Clone, Debug, PartialEq)]
pub enum SceneObject {
    /// Independent text with no graph or abbreviation meaning.
    Caption(Caption),
    /// A molecule scene instance; its atom positions are kept apart, per atom.
    Instance,
    Group {
        children: Vec<ObjectId>,
    },
    Graphic(Graphic),
    Image(Image),
    /// A scientific symbol (P36 S3a): a drawn glyph with no chemical meaning.
    Symbol(Symbol),
    /// An orbital (P36 S4a): a drawn orbital outline with no chemical meaning.
    Orbital(Orbital),
    /// A geometry object (P37 S2a1): a point, line, plane or normal derived live from atom
    /// placements and other geometry objects. No chemical meaning; drawn since S2a2.
    Geometry(Geometry),
    /// A measurement (P37 S3a): a distance, angle or dihedral annotation on atom placements and
    /// geometry objects, evaluated live. No chemical meaning; drawn since S3b; never a basis.
    Measurement(Measurement),
}

impl SceneObject {
    pub const fn kind(&self) -> ObjectKind {
        match self {
            Self::Caption(_) => ObjectKind::Caption,
            Self::Instance => ObjectKind::Instance,
            Self::Group { .. } => ObjectKind::Group,
            Self::Graphic(_) => ObjectKind::Graphic,
            Self::Image(_) => ObjectKind::Image,
            Self::Symbol(_) => ObjectKind::Symbol,
            Self::Orbital(_) => ObjectKind::Orbital,
            Self::Geometry(_) => ObjectKind::Geometry,
            Self::Measurement(_) => ObjectKind::Measurement,
        }
    }

    /// Whether `other` is the same object in another state: no command changes an object's
    /// kind, a graphic's shape, a symbol's glyph, an orbital's kind, a geometry object's kind
    /// and basis, or a measurement's kind and basis.
    pub(crate) fn same_kind(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Graphic(a), Self::Graphic(b)) => a.shape == b.shape,
            (Self::Image(a), Self::Image(b)) => a.asset == b.asset,
            (Self::Symbol(a), Self::Symbol(b)) => a.symbol == b.symbol,
            (Self::Orbital(a), Self::Orbital(b)) => a.orbital == b.orbital,
            (Self::Geometry(a), Self::Geometry(b)) => {
                a.geometry == b.geometry && a.basis == b.basis
            }
            (Self::Measurement(a), Self::Measurement(b)) => {
                a.measurement == b.measurement && a.basis == b.basis
            }
            _ => self.kind() == other.kind(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectKind {
    Image,
    Caption,
    Instance,
    Group,
    Graphic,
    Symbol,
    Orbital,
    Geometry,
    Measurement,
}

impl fmt::Display for ObjectKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Caption => "a caption",
            Self::Instance => "a scene instance",
            Self::Group => "a group",
            Self::Graphic => "a graphic",
            Self::Image => "an image",
            Self::Symbol => "a symbol",
            Self::Orbital => "an orbital",
            Self::Geometry => "a geometry object",
            Self::Measurement => "a measurement",
        })
    }
}

/// What deleting an object does with its contents.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeleteMode {
    /// The object and everything it contains.
    Subtree,
    /// The object alone; its children take its place in its parent, in order.
    ObjectOnly,
}

/// A refused scene command or selection. Each has a stable code, sent as `reason` with
/// `invalid_command`. The list is closed and documented in docs/CONTRACT.md.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SceneError {
    /// Unsupported or invalid Et display.
    AbbreviationInvalid,
    /// Explicit fragment display is outside its supported graph profile.
    FragmentDisplayInvalid,
    /// Cosmetic display text violates the shared single-line profile or 128-byte bound.
    DisplayLabelInvalid,
    /// Caption content violates the bounded text profile.
    CaptionInvalid,
    /// An edit would exceed the caption-safe persistence/history reservation.
    CaptionPersistenceLimit,
    /// The stored point count does not meet the shape-specific geometry profile.
    GraphicGeometryInvalid,
    /// Polygon and two-point geometry commands are distinct.
    GraphicCommandMismatch,
    /// An arrow appearance violates its shape rules.
    GraphicArrowInvalid,
    /// A graphic style violates its colour, fill or canonical-form rules.
    GraphicStyleInvalid,
    /// A symbol's angle is not finite, is not stored in `[0, 360)` with no negative zero, or its
    /// colour is not canonical.
    SymbolInvalid,
    /// An orbital's size is not finite or lies outside 4–200 pt, its angle is not finite or is not
    /// stored in `[0, 360)` with no negative zero, its fill is shaded on a kind other than s,
    /// oval, lobe or p, or its colour is not canonical.
    OrbitalInvalid,
    /// A geometry object's kind, arity, basis entry, value or colour is invalid, or its depth
    /// exceeds [`MAX_GEOMETRY_DEPTH`].
    GeometryInvalid,
    /// A plane, a normal's plane, a dihedral or a measurement with a plane basis rests on an atom
    /// without stored xyz when it is added.
    GeometryNeeds3d,
    /// A plane, a normal, a dihedral or a measurement with a plane basis rests on atoms of more
    /// than one molecule scene instance.
    GeometryMixedInstances,
    /// A measurement's kind, arity, basis role or entry, label offset or colour is invalid.
    MeasurementInvalid,
    /// A `place_orbital` target is unknown, has the wrong kind for its role (`at` an atom or a
    /// centroid or point_at_* object; `direction` also a line), is a self or forward `$N`, names
    /// the same entry as `at`, or its `offset_deg` is not finite.
    OrbitalPlacementInvalid,
    /// A `place_orbital` point object or direction line has no 2D value (its 2D state is not ok),
    /// or its direction is shorter than 1e-6 pt.
    OrbitalPlacementUnavailable,
    /// A polygon-bearing edit cannot fit the shared variable-size persistence budget.
    PolygonPersistenceLimit,
    /// A spline-bearing edit cannot fit the shared variable-size persistence budget.
    SplinePersistenceLimit,
    ImageInvalid,
    ImagePixelLimit,
    ImageHistoryPixelLimit,
    ImagePersistenceLimit,
    ImageUnsupported,
    /// An image crop is not a whole-pixel rectangle of positive size inside the stored PNG, or a stored crop covers the whole PNG.
    ImageCropInvalid,
    /// This operation cannot preserve a caption.
    CaptionUnsupported,
    /// A command names a scene object that does not exist.
    ObjectUnknown,
    /// A command names an object of a kind it does not act on.
    ObjectKindMismatch,
    /// Objects to group do not share one parent.
    GroupMixedParents,
    /// Objects would nest deeper than [`MAX_DEPTH`].
    DepthLimit,
    /// The document would hold more than [`MAX_OBJECTS`] scene objects.
    ObjectLimit,
    /// A position among a parent's children that does not exist.
    IndexOutOfRange,
    /// The last molecule scene instance cannot be deleted.
    LastInstance,
    /// `delete_objects` without its required `mode`.
    DeleteModeMissing,
    /// A selection names what does not exist (or, for `$N`, a command that creates no object).
    SelectionUnknown,
    /// A reference names a missing target or a link that is not present.
    ReferenceUnknown,
    /// A target is still referenced by a scene object that would survive the deletion.
    ReferenceInUse,
    /// The document would exceed the reference limit.
    ReferenceLimit,
    /// Alignment needs two outermost units; distribution needs three.
    ArrangementTooFewUnits,
    /// A selected unit has no atom positions or graphic points to bound.
    ArrangementEmptyGeometry,
    /// Fixed endpoint units leave insufficient space for nonoverlapping equal gaps.
    ArrangementNegativeGap,
    /// Rounded center alignment would change again on an identical second command.
    ArrangementCenterUnstable,
    /// A rotation angle is not finite.
    TransformInvalidAngle,
    /// An arbitrary rotation cannot retain an axis-aligned rectangle's representation.
    TransformRectangleUnsupported,
    /// An arbitrary rotation cannot retain an axis-aligned ellipse's representation.
    TransformEllipseUnsupported,
}

impl SceneError {
    /// Every code, in documentation order.
    pub const ALL: [Self; 45] = [
        Self::CaptionInvalid,
        Self::CaptionPersistenceLimit,
        Self::GraphicGeometryInvalid,
        Self::GraphicCommandMismatch,
        Self::GraphicArrowInvalid,
        Self::GraphicStyleInvalid,
        Self::SymbolInvalid,
        Self::OrbitalInvalid,
        Self::GeometryInvalid,
        Self::GeometryNeeds3d,
        Self::GeometryMixedInstances,
        Self::MeasurementInvalid,
        Self::OrbitalPlacementInvalid,
        Self::OrbitalPlacementUnavailable,
        Self::PolygonPersistenceLimit,
        Self::SplinePersistenceLimit,
        Self::ImageInvalid,
        Self::ImagePixelLimit,
        Self::ImageHistoryPixelLimit,
        Self::ImagePersistenceLimit,
        Self::ImageUnsupported,
        Self::ImageCropInvalid,
        Self::CaptionUnsupported,
        Self::AbbreviationInvalid,
        Self::FragmentDisplayInvalid,
        Self::DisplayLabelInvalid,
        Self::ObjectUnknown,
        Self::ObjectKindMismatch,
        Self::GroupMixedParents,
        Self::DepthLimit,
        Self::ObjectLimit,
        Self::IndexOutOfRange,
        Self::LastInstance,
        Self::DeleteModeMissing,
        Self::SelectionUnknown,
        Self::ReferenceUnknown,
        Self::ReferenceInUse,
        Self::ReferenceLimit,
        Self::ArrangementTooFewUnits,
        Self::ArrangementEmptyGeometry,
        Self::ArrangementNegativeGap,
        Self::ArrangementCenterUnstable,
        Self::TransformInvalidAngle,
        Self::TransformRectangleUnsupported,
        Self::TransformEllipseUnsupported,
    ];

    /// The stable machine-readable code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::CaptionInvalid => "caption_invalid",
            Self::CaptionPersistenceLimit => "caption_persistence_limit",
            Self::GraphicGeometryInvalid => "graphic_geometry_invalid",
            Self::GraphicCommandMismatch => "graphic_command_mismatch",
            Self::GraphicArrowInvalid => "graphic_arrow_invalid",
            Self::GraphicStyleInvalid => "graphic_style_invalid",
            Self::SymbolInvalid => "symbol_invalid",
            Self::OrbitalInvalid => "orbital_invalid",
            Self::GeometryInvalid => "geometry_invalid",
            Self::GeometryNeeds3d => "geometry_needs_3d",
            Self::GeometryMixedInstances => "geometry_mixed_instances",
            Self::MeasurementInvalid => "measurement_invalid",
            Self::OrbitalPlacementInvalid => "orbital_placement_invalid",
            Self::OrbitalPlacementUnavailable => "orbital_placement_unavailable",
            Self::PolygonPersistenceLimit => "polygon_persistence_limit",
            Self::SplinePersistenceLimit => "spline_persistence_limit",
            Self::ImageInvalid => "image_invalid",
            Self::ImagePixelLimit => "image_pixel_limit",
            Self::ImageHistoryPixelLimit => "image_history_pixel_limit",
            Self::ImagePersistenceLimit => "image_persistence_limit",
            Self::ImageUnsupported => "image_unsupported",
            Self::ImageCropInvalid => "image_crop_invalid",
            Self::CaptionUnsupported => "caption_unsupported",
            Self::AbbreviationInvalid => "abbreviation_invalid",
            Self::FragmentDisplayInvalid => "fragment_display_invalid",
            Self::DisplayLabelInvalid => "display_label_invalid",
            Self::ObjectUnknown => "object_unknown",
            Self::ObjectKindMismatch => "object_kind_mismatch",
            Self::GroupMixedParents => "group_mixed_parents",
            Self::DepthLimit => "depth_limit",
            Self::ObjectLimit => "object_limit",
            Self::IndexOutOfRange => "index_out_of_range",
            Self::LastInstance => "last_instance",
            Self::DeleteModeMissing => "delete_mode_missing",
            Self::SelectionUnknown => "selection_unknown",
            Self::ReferenceUnknown => "reference_unknown",
            Self::ReferenceInUse => "reference_in_use",
            Self::ReferenceLimit => "reference_limit",
            Self::ArrangementTooFewUnits => "arrangement_too_few_units",
            Self::ArrangementEmptyGeometry => "arrangement_empty_geometry",
            Self::ArrangementNegativeGap => "arrangement_negative_gap",
            Self::ArrangementCenterUnstable => "arrangement_center_unstable",
            Self::TransformInvalidAngle => "transform_invalid_angle",
            Self::TransformRectangleUnsupported => "transform_rectangle_unsupported",
            Self::TransformEllipseUnsupported => "transform_ellipse_unsupported",
        }
    }
}

/// What is selected: scene objects, atoms, and bonds, each a set.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Selection {
    pub objects: BTreeSet<ObjectId>,
    pub atoms: BTreeSet<AtomId>,
    pub bonds: BTreeSet<BondId>,
}

/// Deterministic movement targets resolved from one selection and its graph placement.
/// Scene objects include selected groups and their descendants. Positions are unique per
/// instance and atom, including selected bond endpoints; graphics are unique geometry targets.
/// Containment expands selected groups; directed scene references are never followed.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SelectionScope {
    pub objects: BTreeSet<ObjectId>,
    pub positions: BTreeSet<PositionKey>,
    pub graphics: BTreeSet<ObjectId>,
}

/// A scene object named in a selection: an existing one, or one created earlier in the same
/// transaction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectRef {
    Id(ObjectId),
    /// The object created by the command at this index: any command that creates a scene object
    /// (`add_instance`, `add_graphic`, `group`, and so on). An `add_geometry` or `add_measurement`
    /// basis entry may name it too.
    Created(usize),
}

/// The selection a transaction leaves, as the client names it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectionRequest {
    pub objects: Vec<ObjectRef>,
    pub atoms: Vec<AtomId>,
    pub bonds: Vec<BondId>,
}

/// The selections a transaction records. `before` is the client's selection when it made the
/// edit (the document's current selection when `None`); `after` is the selection the edit
/// leaves (the selection before, less what no longer exists, when `None`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransactionSelection {
    pub before: Option<Selection>,
    pub after: Option<SelectionRequest>,
}

/// Where an object sits: `None` for the page, or the group that contains it.
pub type Parent = Option<ObjectId>;

/// The page's containment tree: its ordered root objects and every object's state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SceneTree {
    pub(crate) roots: Vec<ObjectId>,
    pub(crate) objects: BTreeMap<ObjectId, SceneObject>,
}

impl SceneTree {
    /// A page holding one molecule scene instance.
    pub(crate) fn with_instance(instance: ObjectId) -> Self {
        Self {
            roots: vec![instance],
            objects: BTreeMap::from([(instance, SceneObject::Instance)]),
        }
    }

    pub(crate) fn get(&self, id: ObjectId) -> Result<&SceneObject, EditError> {
        self.objects.get(&id).ok_or(EditError::UnknownObject(id))
    }

    /// Fails unless `id` is an object of `kind`.
    pub(crate) fn require(&self, id: ObjectId, kind: ObjectKind) -> Result<(), EditError> {
        if self.get(id)?.kind() == kind {
            Ok(())
        } else {
            Err(EditError::ObjectKindMismatch {
                object: id,
                expected: kind,
            })
        }
    }

    /// The molecule scene instances in identifier order.
    pub(crate) fn instances(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.objects
            .iter()
            .filter(|(_, object)| matches!(object, SceneObject::Instance))
            .map(|(id, _)| *id)
    }

    fn children(&self, parent: Parent) -> &[ObjectId] {
        match parent {
            None => &self.roots,
            Some(group) => match self.objects.get(&group) {
                Some(SceneObject::Group { children }) => children,
                _ => &[],
            },
        }
    }

    fn children_mut(&mut self, parent: Parent) -> &mut Vec<ObjectId> {
        match parent {
            None => &mut self.roots,
            Some(group) => match self.objects.get_mut(&group) {
                Some(SceneObject::Group { children }) => children,
                _ => unreachable!("a parent is the page or an existing group"),
            },
        }
    }

    /// Every object's parent.
    fn parents(&self) -> BTreeMap<ObjectId, Parent> {
        let mut parents: BTreeMap<ObjectId, Parent> =
            self.roots.iter().map(|id| (*id, None)).collect();
        for (id, object) in &self.objects {
            if let SceneObject::Group { children } = object {
                parents.extend(children.iter().map(|child| (*child, Some(*id))));
            }
        }
        parents
    }

    pub(crate) fn parent(&self, id: ObjectId) -> Result<Parent, EditError> {
        self.get(id)?;
        Ok(self.parents().get(&id).copied().flatten())
    }

    /// Selected objects with every object whose ancestor is also selected removed.
    pub(crate) fn outermost(
        &self,
        ids: &BTreeSet<ObjectId>,
    ) -> Result<BTreeSet<ObjectId>, EditError> {
        for id in ids {
            self.get(*id)?;
        }
        let parents = self.parents();
        let mut roots = BTreeSet::new();
        for id in ids {
            let mut current = *id;
            let mut covered = false;
            while let Some(Some(parent)) = parents.get(&current) {
                if ids.contains(parent) {
                    covered = true;
                    break;
                }
                current = *parent;
            }
            if !covered {
                roots.insert(*id);
            }
        }
        Ok(roots)
    }

    /// The depth of a child of `parent`: 1 under the page.
    fn child_depth(&self, parent: Parent) -> usize {
        let parents = self.parents();
        let mut depth = 1;
        let mut current = parent;
        while let Some(group) = current {
            depth += 1;
            current = parents.get(&group).copied().flatten();
        }
        depth
    }

    /// Levels an object occupies: 1 for anything but a non-empty group.
    fn height(&self, id: ObjectId) -> usize {
        match self.objects.get(&id) {
            Some(SceneObject::Group { children }) => {
                1 + children
                    .iter()
                    .map(|child| self.height(*child))
                    .max()
                    .unwrap_or(0)
            }
            _ => 1,
        }
    }

    /// `ids` and everything they contain, each once.
    pub(crate) fn subtrees(&self, ids: &BTreeSet<ObjectId>) -> BTreeSet<ObjectId> {
        let mut found = BTreeSet::new();
        let mut pending: Vec<ObjectId> = ids.iter().copied().collect();
        while let Some(id) = pending.pop() {
            if found.insert(id)
                && let Some(SceneObject::Group { children }) = self.objects.get(&id)
            {
                pending.extend(children);
            }
        }
        found
    }

    /// Objects in drawing order: depth first, each parent before its children, siblings in
    /// order, with each object's parent.
    pub(crate) fn depth_first(&self) -> Vec<(ObjectId, Parent)> {
        let mut order = Vec::with_capacity(self.objects.len());
        let mut pending: Vec<(ObjectId, Parent)> =
            self.roots.iter().rev().map(|id| (*id, None)).collect();
        while let Some((id, parent)) = pending.pop() {
            order.push((id, parent));
            if let Some(SceneObject::Group { children }) = self.objects.get(&id) {
                pending.extend(children.iter().rev().map(|child| (*child, Some(id))));
            }
        }
        order
    }

    /// Checks that every object is contained exactly once, under the page, within the depth
    /// and object limits, and that every contained identifier exists.
    pub(crate) fn validate(&self) -> Result<(), EditError> {
        if self.objects.len() > MAX_OBJECTS {
            return Err(EditError::ObjectLimit);
        }
        let mut seen = BTreeSet::new();
        let mut pending: Vec<(ObjectId, usize)> = self.roots.iter().map(|id| (*id, 1)).collect();
        while let Some((id, depth)) = pending.pop() {
            let object = self.get(id)?;
            match object {
                SceneObject::Caption(caption) => caption.validate()?,
                SceneObject::Graphic(graphic) => graphic.validate()?,
                SceneObject::Image(image) => image.validate()?,
                SceneObject::Symbol(symbol) => symbol.validate()?,
                SceneObject::Orbital(orbital) => orbital.validate()?,
                SceneObject::Geometry(geometry) => geometry.validate()?,
                SceneObject::Measurement(measurement) => measurement.validate()?,
                _ => {}
            }
            if !seen.insert(id) {
                return Err(EditError::SceneTreeInvalid(format!(
                    "scene object {id} is contained more than once"
                )));
            }
            if depth > MAX_DEPTH {
                return Err(EditError::DepthLimit);
            }
            if let SceneObject::Group { children } = object {
                pending.extend(children.iter().map(|child| (*child, depth + 1)));
            }
        }
        if let Some(loose) = self.objects.keys().find(|id| !seen.contains(id)) {
            return Err(EditError::SceneTreeInvalid(format!(
                "scene object {loose} is not on the page"
            )));
        }
        Ok(())
    }

    /// Inserts a new object under `parent` at `index` (the end when `None`).
    pub(crate) fn insert(
        &mut self,
        id: ObjectId,
        object: SceneObject,
        parent: Parent,
        index: Option<usize>,
    ) -> Result<(), EditError> {
        if let Some(group) = parent {
            self.require(group, ObjectKind::Group)?;
        }
        let siblings = self.children(parent).len();
        let index = index.unwrap_or(siblings);
        if index > siblings {
            return Err(EditError::IndexOutOfRange {
                index,
                len: siblings,
            });
        }
        if self.child_depth(parent) > MAX_DEPTH {
            return Err(EditError::DepthLimit);
        }
        self.objects.insert(id, object);
        self.children_mut(parent).insert(index, id);
        Ok(())
    }

    /// Puts `members` (at least two, sharing one parent) into the new group `id`, which takes
    /// the place of the earliest of them; they keep their order.
    pub(crate) fn group(&mut self, id: ObjectId, members: &[ObjectId]) -> Result<(), EditError> {
        let members: BTreeSet<ObjectId> = members.iter().copied().collect();
        for member in &members {
            self.get(*member)?;
        }
        if members.len() < 2 {
            return Err(EditError::GroupTooSmall);
        }
        let parents = self.parents();
        let mut shared = members
            .iter()
            .map(|member| parents.get(member).copied().flatten());
        let parent = shared.next().flatten();
        if shared.any(|other| other != parent) {
            return Err(EditError::GroupMixedParents);
        }
        let height = members
            .iter()
            .map(|member| self.height(*member))
            .max()
            .unwrap_or(1);
        // Members move one level down, below the new group.
        if self.child_depth(parent) + height > MAX_DEPTH {
            return Err(EditError::DepthLimit);
        }
        let siblings = self.children_mut(parent);
        let place = siblings
            .iter()
            .position(|sibling| members.contains(sibling))
            .expect("members are children of their shared parent");
        let children: Vec<ObjectId> = siblings
            .iter()
            .copied()
            .filter(|sibling| members.contains(sibling))
            .collect();
        siblings.retain(|sibling| !members.contains(sibling));
        siblings.insert(place, id);
        self.objects.insert(id, SceneObject::Group { children });
        Ok(())
    }

    /// Removes the group `id`; its children take its place.
    pub(crate) fn ungroup(&mut self, id: ObjectId) -> Result<(), EditError> {
        self.require(id, ObjectKind::Group)?;
        let parent = self.parent(id)?;
        let Some(SceneObject::Group { children }) = self.objects.remove(&id) else {
            unreachable!("checked to be a group");
        };
        let siblings = self.children_mut(parent);
        let place = siblings
            .iter()
            .position(|sibling| *sibling == id)
            .expect("an object is among its parent's children");
        siblings.splice(place..=place, children);
        Ok(())
    }

    /// Moves `id` to `index` among its parent's children.
    pub(crate) fn reorder(&mut self, id: ObjectId, index: usize) -> Result<(), EditError> {
        let parent = self.parent(id)?;
        let siblings = self.children_mut(parent);
        if index >= siblings.len() {
            return Err(EditError::IndexOutOfRange {
                index,
                len: siblings.len(),
            });
        }
        siblings.retain(|sibling| *sibling != id);
        siblings.insert(index, id);
        Ok(())
    }

    /// Deletes `ids` as `mode` says and returns every object removed. Each must exist.
    pub(crate) fn delete(
        &mut self,
        ids: &BTreeSet<ObjectId>,
        mode: DeleteMode,
    ) -> Result<BTreeSet<ObjectId>, EditError> {
        for id in ids {
            self.get(*id)?;
        }
        let removed = match mode {
            DeleteMode::Subtree => self.subtrees(ids),
            DeleteMode::ObjectOnly => ids.clone(),
        };
        let mut rebuilt = BTreeMap::new();
        let roots = self.kept(&self.roots, &removed, &mut rebuilt);
        self.roots = roots;
        for (group, children) in rebuilt {
            if let Some(SceneObject::Group { children: kept }) = self.objects.get_mut(&group) {
                *kept = children;
            }
        }
        self.objects.retain(|id, _| !removed.contains(id));
        if self.instances().next().is_none() {
            return Err(EditError::LastInstance);
        }
        Ok(removed)
    }

    /// `list` without the removed objects: a removed object's surviving children take its place.
    /// Collects every surviving group's new children into `rebuilt`.
    fn kept(
        &self,
        list: &[ObjectId],
        removed: &BTreeSet<ObjectId>,
        rebuilt: &mut BTreeMap<ObjectId, Vec<ObjectId>>,
    ) -> Vec<ObjectId> {
        let mut kept = Vec::with_capacity(list.len());
        for id in list {
            let children = match self.objects.get(id) {
                Some(SceneObject::Group { children }) => self.kept(children, removed, rebuilt),
                _ => Vec::new(),
            };
            if removed.contains(id) {
                kept.extend(children);
            } else {
                if matches!(self.objects.get(id), Some(SceneObject::Group { .. })) {
                    rebuilt.insert(*id, children);
                }
                kept.push(*id);
            }
        }
        kept
    }

    /// Translates every graphic in `ids` and what they contain once; returns the instances
    /// among them, whose positions the caller moves.
    pub(crate) fn translate(
        &mut self,
        ids: &BTreeSet<ObjectId>,
        delta: Vector,
    ) -> Result<Vec<ObjectId>, EditError> {
        for id in ids {
            self.get(*id)?;
        }
        let mut instances = Vec::new();
        for id in self.subtrees(ids) {
            match self.objects.get_mut(&id) {
                Some(SceneObject::Instance) => instances.push(id),
                Some(SceneObject::Graphic(graphic)) => *graphic = graphic.translated(delta)?,
                Some(SceneObject::Image(image)) => *image = image.translated(delta)?,
                Some(SceneObject::Symbol(symbol)) => *symbol = symbol.translated(delta)?,
                Some(SceneObject::Orbital(orbital)) => *orbital = orbital.translated(delta)?,
                Some(SceneObject::Caption(caption)) => {
                    caption.anchor = caption.anchor.translated(delta)?
                }
                // Geometry and measurements own no points: their positions are derived from
                // their basis.
                Some(
                    SceneObject::Group { .. }
                    | SceneObject::Geometry(_)
                    | SceneObject::Measurement(_),
                )
                | None => {}
            }
        }
        Ok(instances)
    }
}
