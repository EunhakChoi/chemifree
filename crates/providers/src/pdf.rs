//! The PDF writer (P40 S4a): krilla 0.8.2 and krilla-svg 0.8.1 draw the SVG drawing of the export
//! on one PDF page per requested page, with the bundled faces of `fonts.rs` loaded into a font
//! database of its own (fontdb 0.23, the version usvg 0.47 and krilla-svg use). Text is embedded
//! as text, not outlines. No system font is loaded and no image path is read. No metadata is
//! written, so the output has no dates and the same request gives the same bytes.

use std::sync::Arc;

use chemifree_application::pdf::{PdfError, PdfRequest, PdfWriter};
use chemifree_application::raster::{BundledFace, BundledFonts, FaceRequest, GenericFamily};
use krilla::geom::{Path, PathBuilder, Rect, Size, Transform};
use krilla::page::PageSettings;
use krilla::paint::FillRule;
use krilla::{Document, SerializeSettings};
use krilla_svg::{SurfaceExt, SvgSettings};
use skrifa::MetadataProvider;
use usvg::fontdb;

use crate::fonts::{BUNDLED_FONTS, FONT_BUNDLE};

/// Writes the SVG drawing of an export as a PDF with one page per requested page. The bundled
/// faces are loaded once into a font database of its own. It loads no system font and reads no
/// image reference other than a data URI.
pub struct KrillaPdfWriter {
    /// The database that usvg resolves the text of a drawing with, and that krilla-svg embeds the
    /// text from.
    fontdb: Arc<fontdb::Database>,
    /// The loaded faces in load order, each with the name it is reported under.
    faces: Vec<(fontdb::ID, &'static str)>,
}

impl KrillaPdfWriter {
    /// Loads the bundled faces and maps the generic families to the faces that they name.
    pub fn new() -> Self {
        let mut database = fontdb::Database::new();
        let mut faces = Vec::with_capacity(BUNDLED_FONTS.len());
        for &(data, name) in BUNDLED_FONTS.iter() {
            let before = database.len();
            database.load_font_data(data.to_vec());
            // A file that does not parse adds no face. The newest face then belongs to an earlier
            // file, so a face is recorded only when this file added one.
            if let Some(face) = database.faces().last().filter(|_| database.len() > before) {
                faces.push((face.id, name));
            }
        }
        database.set_sans_serif_family("Geist");
        database.set_serif_family("Liberation Serif");
        database.set_monospace_family("Liberation Mono");
        Self {
            fontdb: Arc::new(database),
            faces,
        }
    }

    /// The face that `request` resolves to. It is the query that usvg's default font selector
    /// makes, which appends the serif family as its last resort.
    fn query(&self, request: FaceRequest) -> Option<fontdb::ID> {
        let family = match request.family {
            GenericFamily::SansSerif => fontdb::Family::SansSerif,
            GenericFamily::Serif => fontdb::Family::Serif,
            GenericFamily::Monospace => fontdb::Family::Monospace,
        };
        self.fontdb.query(&fontdb::Query {
            families: &[family, fontdb::Family::Serif],
            weight: fontdb::Weight(request.weight),
            stretch: fontdb::Stretch::Normal,
            style: if request.italic {
                fontdb::Style::Italic
            } else {
                fontdb::Style::Normal
            },
        })
    }

    /// The bundled face that the database entry `id` describes.
    fn bundled(&self, id: fontdb::ID) -> Option<BundledFace> {
        let name = self.faces.iter().find(|(known, _)| *known == id)?.1;
        let info = self.fontdb.face(id)?;
        Some(BundledFace {
            name,
            weight: info.weight.0,
            italic: info.style != fontdb::Style::Normal,
        })
    }

    /// Whether the database face `id` has a glyph for `character`.
    fn face_covers(&self, id: fontdb::ID, character: char) -> bool {
        self.fontdb
            .with_face_data(id, |data, index| {
                skrifa::FontRef::from_index(data, index)
                    .is_ok_and(|font| has_glyph(&font, character))
            })
            .unwrap_or(false)
    }

    /// Parses `svg` as a drawing with the bundled faces. One SVG point is one PDF point, and an
    /// image reference that is not a data URI is declined.
    fn parse_drawing(&self, svg: &str) -> Result<usvg::Tree, PdfError> {
        let options = usvg::Options {
            // One SVG point is one PDF point.
            dpi: 72.0,
            fontdb: Arc::clone(&self.fontdb),
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: usvg::ImageHrefResolver::default_data_resolver(),
                resolve_string: Box::new(no_path_image),
            },
            ..usvg::Options::default()
        };
        usvg::Tree::from_str(svg, &options).map_err(|error| PdfError::InvalidSvg(error.to_string()))
    }
}

impl Default for KrillaPdfWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl BundledFonts for KrillaPdfWriter {
    fn face_for(&self, request: FaceRequest) -> Option<BundledFace> {
        let id = self.query(request)?;
        self.bundled(id)
    }

    fn covers(&self, character: char) -> bool {
        BUNDLED_FONTS.iter().any(|&(data, _)| {
            skrifa::FontRef::new(data).is_ok_and(|font| has_glyph(&font, character))
        })
    }

    /// The bundled face that usvg's fallback selector draws `character` with when the face that
    /// `request` resolves to lacks it. `None` when that face has the character, or when no bundled
    /// face has it. This mirrors the default fallback selector of usvg 0.47, which is the same rule
    /// as usvg 0.50's.
    ///
    /// The answer covers one character. usvg chooses fallback faces for a whole text run, so a run
    /// that needs more than one fallback can draw a character with a face that was chosen for
    /// another character of the run.
    fn fallback_for(&self, request: FaceRequest, character: char) -> Option<BundledFace> {
        let primary = self.query(request)?;
        if self.face_covers(primary, character) {
            return None;
        }
        let primary_face = self.fontdb.face(primary)?;
        for face in self.fontdb.faces() {
            // usvg skips a face only when its style, weight and stretch all differ from the primary
            // face. The bundled faces share the normal stretch, so this never skips one.
            let all_three_differ = primary_face.style != face.style
                && primary_face.weight != face.weight
                && primary_face.stretch != face.stretch;
            if face.id == primary || all_three_differ {
                continue;
            }
            if self.face_covers(face.id, character) {
                return self.bundled(face.id);
            }
        }
        None
    }
}

impl PdfWriter for KrillaPdfWriter {
    fn font_bundle(&self) -> &'static str {
        FONT_BUNDLE
    }

    fn write(&self, request: &PdfRequest<'_>) -> Result<Vec<u8>, PdfError> {
        if request.pages.is_empty() {
            return Err(PdfError::Writing("no page was requested".into()));
        }
        // A view box with a side that is not positive draws nothing, so the SVG is not read. The
        // drawing is parsed and sized before the first page is started, so no page holds a clip or
        // a transform when an error is returned.
        let drawing = if request.view_box.width > 0.0 && request.view_box.height > 0.0 {
            let tree = self.parse_drawing(request.svg)?;
            let size = Size::from_wh(tree.size().width(), tree.size().height())
                .ok_or_else(|| PdfError::Writing("the drawing has no size".into()))?;
            Some((tree, size))
        } else {
            None
        };
        // No metadata is set, so the PDF has no dates and krilla derives its ids from the content.
        let mut document = Document::new_with(SerializeSettings {
            // The export writes no tag tree.
            enable_tagging: false,
            ..SerializeSettings::default()
        });
        for page in request.pages {
            let size = Size::from_wh(page.width as f32, page.height as f32).ok_or_else(|| {
                PdfError::Writing(format!(
                    "a page of {} x {} pt has no size",
                    page.width, page.height
                ))
            })?;
            let mut pdf_page = document.start_page_with(PageSettings::new(size));
            let mut surface = pdf_page.surface();
            if let Some((tree, tree_size)) = &drawing {
                let clip = page_clip(size)?;
                // The clip is set before the transform, so it is the page rectangle in page
                // coordinates: the drawing is cut at the edge of the page.
                surface.push_clip_path(&clip, &FillRule::NonZero);
                // The tree's origin is the top-left corner of the view box, and the page's origin
                // is the top-left corner of the page rectangle. The drawing moves by the difference.
                surface.push_transform(&Transform::from_translate(
                    (request.view_box.x - page.x) as f32,
                    (request.view_box.y - page.y) as f32,
                ));
                let drawn = surface.draw_svg(
                    tree,
                    *tree_size,
                    SvgSettings {
                        embed_text: true,
                        ..SvgSettings::default()
                    },
                );
                surface.pop();
                surface.pop();
                drawn.ok_or_else(|| PdfError::Writing("the drawing could not be drawn".into()))?;
            }
            surface.finish();
            pdf_page.finish();
        }
        document
            .finish()
            .map_err(|error| PdfError::Writing(error.to_string()))
    }
}

/// The rectangle of a page of `size`, in page coordinates, as a clip path.
fn page_clip(size: Size) -> Result<Path, PdfError> {
    let rect = Rect::from_xywh(0.0, 0.0, size.width(), size.height())
        .ok_or_else(|| PdfError::Writing("a page has no clip rectangle".into()))?;
    let mut builder = PathBuilder::new();
    builder.push_rect(rect);
    builder
        .finish()
        .ok_or_else(|| PdfError::Writing("a page has no clip path".into()))
}

/// Whether the character map of `font` maps `character` to a glyph.
fn has_glyph(font: &skrifa::FontRef<'_>, character: char) -> bool {
    font.charmap().map(character).is_some()
}

/// Declines every image reference that is not a data URI. usvg's default string resolver would
/// read the referenced file, and the PDF writer never reads an image file.
fn no_path_image(_href: &str, _options: &usvg::Options<'_>) -> Option<usvg::ImageKind> {
    None
}
