//! The bundled fonts (P39 S1, shared since P40 S4a): four SIL OFL-1.1 faces, Geist Regular and
//! Medium for sans-serif and Liberation Serif and Liberation Mono Regular for serif and monospace.
//! The PNG rasterizer (`raster.rs`) and the PDF writer (`pdf.rs`) each load them into a font
//! database of their own. No system font is ever loaded.

/// The id of the bundled fonts, reported as `font_bundle` by the PNG and PDF exports.
pub const FONT_BUNDLE: &str = "chemifree-raster-fonts-1";

/// The bundled faces: the font file bytes and the name that each face is reported under. The
/// order is the load order of each font database, which is the order that usvg's fallback
/// selector searches.
pub(crate) const BUNDLED_FONTS: [(&[u8], &str); 4] = [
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
