//! The PNG rasterizer (P39 S1): resvg 0.50 draws the SVG drawing with four bundled OFL-1.1 faces
//! (Geist Regular and Medium for sans-serif, Liberation Serif and Liberation Mono Regular for serif
//! and monospace). No system font is ever loaded and no image path is read from disk.

use std::sync::Arc;

use chemifree_application::raster::{
    Background, BundledFace, FaceRequest, GenericFamily, RasterError, RasterRequest, Rasterizer,
};
use resvg::usvg::fontdb;
use resvg::{tiny_skia, usvg};
use skrifa::MetadataProvider;

/// The id of the bundled fonts, reported as `font_bundle`.
pub const FONT_BUNDLE: &str = "chemifree-raster-fonts-1";

/// The bundled faces: the font file bytes and the name that each face is reported under. The
/// order is the load order of the font database, which is the order that usvg's fallback selector
/// searches.
const FACES: [(&[u8], &str); 4] = [
    (
        include_bytes!("../assets/fonts/Geist-Regular.ttf"),
        "Geist Regular",
    ),
    (
        include_bytes!("../assets/fonts/Geist-Medium.ttf"),
        "Geist Medium",
    ),
    (
        include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf"),
        "Liberation Serif Regular",
    ),
    (
        include_bytes!("../assets/fonts/LiberationMono-Regular.ttf"),
        "Liberation Mono Regular",
    ),
];

/// Draws SVG drawings with resvg and the bundled faces, which it loads once into a font database
/// of its own. It loads no system font and reads no image reference other than a data URI.
pub struct ResvgRasterizer {
    fontdb: Arc<fontdb::Database>,
    /// The loaded faces in load order, each with the name it is reported under.
    faces: Vec<(fontdb::ID, &'static str)>,
}

impl ResvgRasterizer {
    /// Loads the bundled faces and maps the generic families to the faces that they name.
    pub fn new() -> Self {
        let mut database = fontdb::Database::new();
        let mut faces = Vec::with_capacity(FACES.len());
        for (data, name) in FACES {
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
}

impl Default for ResvgRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rasterizer for ResvgRasterizer {
    /// The bundled face that usvg's fallback selector draws `character` with when the face that
    /// `request` resolves to lacks it. `None` when that face has the character, or when no bundled
    /// face has it.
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

    fn font_bundle(&self) -> &'static str {
        FONT_BUNDLE
    }

    fn face_for(&self, request: FaceRequest) -> Option<BundledFace> {
        let id = self.query(request)?;
        self.bundled(id)
    }

    fn covers(&self, character: char) -> bool {
        FACES.iter().any(|&(data, _)| {
            skrifa::FontRef::new(data).is_ok_and(|font| has_glyph(&font, character))
        })
    }

    fn rasterize(&self, request: &RasterRequest<'_>) -> Result<Vec<u8>, RasterError> {
        let options = usvg::Options {
            // One SVG point is one pixel here; the request scale maps points to pixels.
            dpi: 72.0,
            fontdb: Arc::clone(&self.fontdb),
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: usvg::ImageHrefResolver::default_data_resolver(),
                resolve_string: Box::new(no_path_image),
            },
            ..usvg::Options::default()
        };
        let tree = usvg::Tree::from_str(request.svg, &options)
            .map_err(|error| RasterError::InvalidSvg(error.to_string()))?;
        let mut pixmap = tiny_skia::Pixmap::new(request.width_px, request.height_px)
            .ok_or(RasterError::Allocation)?;
        if request.background == Background::White {
            pixmap.fill(tiny_skia::Color::WHITE);
        }
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(request.scale, request.scale),
            &mut pixmap.as_mut(),
        );
        pixmap
            .encode_png()
            .map_err(|error| RasterError::Encoding(error.to_string()))
    }
}

/// Whether the character map of `font` maps `character` to a glyph.
fn has_glyph(font: &skrifa::FontRef<'_>, character: char) -> bool {
    font.charmap().map(character).is_some()
}

/// Declines every image reference that is not a data URI. usvg's default string resolver would
/// read the referenced file, and the rasterizer never reads an image file.
fn no_path_image(_href: &str, _options: &usvg::Options<'_>) -> Option<usvg::ImageKind> {
    None
}
