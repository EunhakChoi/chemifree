//! The PDF writer port (P40 S4a): the application hands the SVG drawing of document.export
//! format svg, and the page rectangles it is cut into, to a connected PDF writer, which providers
//! implement with krilla, krilla-svg and the bundled fonts. No system fonts, no file access.

use std::fmt;

use crate::raster::BundledFonts;
use crate::svg::ViewBox;

/// The model id of a PDF export, reported as `model_id`.
pub const PDF_MODEL: &str = "chemifree-pdf-1";

/// The longest page side a PDF export writes, in pt. It is the PDF page size limit, and the same
/// value bounds the sides of a page setup (`PAGE_SIDE_RANGE_PT`), so only a drawing without a page
/// setup can exceed it.
pub const MAX_PAGE_SIDE_PT: f64 = *chemifree_domain::page_setup::PAGE_SIDE_RANGE_PT.end();

/// One page of a PDF: the rectangle of the drawing that the page shows, in pt, in the drawing's own
/// coordinates (those of the SVG's viewBox and of render.scene's rect_pt). The page is `width` x
/// `height` pt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PdfPage {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// One drawing to write as PDF, and the pages that it is cut into.
#[derive(Clone, Copy, Debug)]
pub struct PdfRequest<'a> {
    /// The SVG drawing (document.export with `format: "svg"`) of the snapshot.
    pub svg: &'a str,
    /// The drawing's viewBox. When a side is not positive, nothing is drawn: the SVG is not read
    /// and every page is blank.
    pub view_box: ViewBox,
    /// The pages in PDF order, at least one. Page `i` shows `pages[i]` of the drawing, translated
    /// to the page's origin and clipped to the page.
    pub pages: &'a [PdfPage],
}

/// Why a PDF writer could not write the drawing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PdfError {
    /// The SVG text could not be parsed. The message comes from the parser.
    InvalidSvg(String),
    /// The PDF could not be written. The message comes from the writer.
    Writing(String),
}

impl fmt::Display for PdfError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSvg(message) => write!(formatter, "invalid SVG: {message}"),
            Self::Writing(message) => write!(formatter, "PDF writing failed: {message}"),
        }
    }
}

impl std::error::Error for PdfError {}

/// Writes SVG drawings as PDF with the bundled fonts only: no system fonts and no file access. An
/// embedded image is drawn from its data URI; any other image reference resolves to nothing and is
/// not read. Text is embedded as text.
pub trait PdfWriter: BundledFonts + Send + Sync {
    /// The id of the bundled fonts, reported as `font_bundle`.
    fn font_bundle(&self) -> &'static str;

    /// Writes one PDF page per `request.pages` entry, with `request.svg` drawn on it.
    ///
    /// # Errors
    ///
    /// [`PdfError::InvalidSvg`] when the text does not parse, and [`PdfError::Writing`] when the
    /// PDF cannot be written.
    fn write(&self, request: &PdfRequest<'_>) -> Result<Vec<u8>, PdfError>;
}
