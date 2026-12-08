//! The PNG rasterizer port (P39 S1): the application hands the SVG drawing of document.export
//! format svg to a connected rasterizer, which providers implement with resvg and bundled fonts.
//! No system fonts, no file access.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The model id of a PNG export, reported as `model_id`.
pub const PNG_MODEL: &str = "chemifree-png-1";

/// The DPI of a PNG export whose request sets none. One point is `dpi / 72` pixels.
pub const DEFAULT_DPI: f64 = 96.0;
/// The smallest DPI a PNG export accepts. At this DPI one point is one pixel.
pub const MIN_DPI: f64 = 72.0;
/// The largest DPI a PNG export accepts.
pub const MAX_DPI: f64 = 600.0;

/// The longest side of a PNG export, in pixels. Chemifree resource policy, not a format limit.
pub const MAX_EDGE_PX: u32 = 16_384;
/// The most pixels in a PNG export. Chemifree resource policy, not a format limit.
pub const MAX_PIXELS: u64 = 67_108_864;

/// The most bytes that a PNG export's reply takes: the 8 MiB reply limit of the MCP adapter
/// (`MAX_REPLY_BYTES` in `apps/mcp/src/client.rs`), which reads a whole reply. The reply is the
/// compact JSON of the whole operation reply, so the PNG's base64 text, the document snapshot and
/// the losses share this limit. The application applies it to every adapter, so HTTP and the CLI
/// refuse a PNG reply of this size too.
pub const MAX_REPLY_BYTES: usize = 8 * 1024 * 1024;

/// The background a PNG export is drawn on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    /// Pixels that the drawing does not paint stay transparent.
    #[default]
    Transparent,
    /// The drawing is placed on opaque white.
    White,
}

/// The generic font families that drawn text can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GenericFamily {
    SansSerif,
    Serif,
    Monospace,
}

impl GenericFamily {
    /// The CSS keyword that the SVG drawing writes for this family.
    pub fn css_name(self) -> &'static str {
        match self {
            Self::SansSerif => "sans-serif",
            Self::Serif => "serif",
            Self::Monospace => "monospace",
        }
    }

    /// The family that `css_name` writes for it: the inverse of `css_name`, or `None` for any
    /// other name.
    pub fn from_css_name(name: &str) -> Option<Self> {
        match name {
            "sans-serif" => Some(Self::SansSerif),
            "serif" => Some(Self::Serif),
            "monospace" => Some(Self::Monospace),
            _ => None,
        }
    }
}

/// A face that drawn text asks for. The fields are declared in the order that the derived `Ord`
/// compares them: family, then weight, then italic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FaceRequest {
    pub family: GenericFamily,
    /// The CSS font weight, such as 400 for normal and 700 for bold.
    pub weight: u16,
    pub italic: bool,
}

/// A face of the bundled fonts, as the rasterizer names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BundledFace {
    /// The name of the bundled face, such as `Liberation Serif Regular`.
    pub name: &'static str,
    /// The CSS font weight of the face.
    pub weight: u16,
    pub italic: bool,
}

/// One drawing to rasterize. `scale` is the number of pixels per SVG point, `dpi / 72`.
#[derive(Clone, Copy, Debug)]
pub struct RasterRequest<'a> {
    /// The SVG drawing to draw.
    pub svg: &'a str,
    pub width_px: u32,
    pub height_px: u32,
    pub scale: f32,
    pub background: Background,
}

/// Why a rasterizer could not produce a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RasterError {
    /// The SVG text could not be parsed. The message comes from the parser.
    InvalidSvg(String),
    /// The pixel buffer for the picture could not be allocated.
    Allocation,
    /// The picture was drawn but could not be encoded as PNG.
    Encoding(String),
}

impl fmt::Display for RasterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSvg(message) => write!(formatter, "invalid SVG: {message}"),
            Self::Allocation => formatter.write_str("the picture could not be allocated"),
            Self::Encoding(message) => write!(formatter, "PNG encoding failed: {message}"),
        }
    }
}

impl std::error::Error for RasterError {}

/// The bundled faces that the rasterizer or the PDF writer draws text with. Both answer these
/// three questions with the same meaning, so the drawn-text checks take either one.
pub trait BundledFonts {
    /// The bundled face that draws text requested as `request`, as the rasterizer or the PDF
    /// writer itself picks it; `None` when no bundled face would.
    fn face_for(&self, request: FaceRequest) -> Option<BundledFace>;

    /// Whether any bundled face has a glyph for `character`.
    fn covers(&self, character: char) -> bool;

    /// The bundled face that draws `character` when the face `request` resolves to lacks it (the
    /// per-character fallback of the rasterizer or the PDF writer); `None` when that face has the
    /// character, or when no bundled face has it. The answer is per character: a run that needs
    /// several fallbacks may draw a character with a face chosen for another character of the run.
    fn fallback_for(&self, request: FaceRequest, character: char) -> Option<BundledFace>;
}

/// Draws SVG drawings with the bundled fonts only: no system fonts and no file access. An
/// embedded image is drawn from its data URI; any other image reference resolves to nothing and
/// is not read.
pub trait Rasterizer: BundledFonts + Send + Sync {
    /// The id of the bundled fonts, reported as `font_bundle`.
    fn font_bundle(&self) -> &'static str;

    /// Draws `request.svg` into a `width_px` x `height_px` picture scaled by `request.scale` on
    /// `request.background`, and returns it PNG-encoded.
    ///
    /// # Errors
    ///
    /// [`RasterError::InvalidSvg`] when the text does not parse, [`RasterError::Allocation`] when
    /// the picture cannot be allocated, and [`RasterError::Encoding`] when PNG encoding fails.
    fn rasterize(&self, request: &RasterRequest<'_>) -> Result<Vec<u8>, RasterError>;
}

/// Why a drawing has no PNG size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeRefusal {
    /// A side of the view box is zero, or not a positive number.
    Empty,
    /// The picture would exceed the resource policy. The sides are the computed pixel sides,
    /// which may be above the limits.
    TooLarge { width_px: u64, height_px: u64 },
}

/// The pixel size of a `width_pt` x `height_pt` view box at `dpi`, with each side rounded up.
/// `dpi` must be finite and positive; the export operation checks it against [`MIN_DPI`] and
/// [`MAX_DPI`] first.
///
/// # Errors
///
/// [`SizeRefusal::Empty`] when a side is not positive, and [`SizeRefusal::TooLarge`] when a side
/// exceeds [`MAX_EDGE_PX`] or the area exceeds [`MAX_PIXELS`]. This allocates nothing, so the
/// export refuses a size before any picture is drawn.
pub fn pixel_size(width_pt: f64, height_pt: f64, dpi: f64) -> Result<(u32, u32), SizeRefusal> {
    // The negated comparison also refuses NaN.
    if !(width_pt > 0.0 && height_pt > 0.0) {
        return Err(SizeRefusal::Empty);
    }
    let width = (width_pt * dpi / 72.0).ceil();
    let height = (height_pt * dpi / 72.0).ceil();
    if width > f64::from(MAX_EDGE_PX)
        || height > f64::from(MAX_EDGE_PX)
        || width * height > MAX_PIXELS as f64
    {
        return Err(SizeRefusal::TooLarge {
            width_px: width as u64,
            height_px: height as u64,
        });
    }
    Ok((width as u32, height as u32))
}
