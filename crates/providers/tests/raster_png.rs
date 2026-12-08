//! Behavioral tests of the PNG rasterizer (P39 S1). resvg 0.50 draws an SVG drawing with the four
//! bundled faces at the requested pixel size, scale and background. It loads no system font and
//! reads no image file; an embedded PNG data URI is drawn.

use std::error::Error;
use std::sync::OnceLock;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chemifree_application::raster::{
    Background, BundledFace, BundledFonts, FaceRequest, GenericFamily, RasterError, RasterRequest,
    Rasterizer,
};
use chemifree_providers::raster::ResvgRasterizer;
use sha2::{Digest, Sha256};
use skrifa::MetadataProvider;

type TestResult = Result<(), Box<dyn Error>>;

const GEIST_REGULAR: &[u8] = include_bytes!("../assets/fonts/Geist-Regular.ttf");
const GEIST_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Geist-Medium.ttf");
const LIBERATION_SERIF_REGULAR: &[u8] =
    include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf");

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];

/// A 1x1 RGBA PNG. Its only pixel decodes to red 255, green 0, blue 0, alpha 128.
const PIXEL_PNG_BASE64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";

/// The SHA-256 of the decoded RGBA pixels of the sans-serif "OH" drawing at scale 2 on a
/// transparent background. It is recorded once from this implementation under resvg =0.50.0, the
/// bundled Geist faces (font revision 1.9) and the bundled Liberation faces, on x86_64. A change to
/// the rendering or to the bundled faces changes it.
const GOLDEN_SANS_OH_SHA256: &str =
    "dfc9886dc019586b04a7312d36a7e207beb3c5e56526762781d8e9d0c4270da6";

/// A decoded PNG: its pixel size and its 8-bit RGBA pixels, row by row from the top left.
struct Picture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// The rasterizer under test, loaded once for this test binary.
fn rasterizer() -> &'static ResvgRasterizer {
    static RASTERIZER: OnceLock<ResvgRasterizer> = OnceLock::new();
    RASTERIZER.get_or_init(ResvgRasterizer::new)
}

/// A drawing of `width` x `height` points around `body`.
fn svg(width: u32, height: u32, body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{width}pt" height="{height}pt" viewBox="0 0 {width} {height}">{body}</svg>"#
    )
}

/// A 10 x 10 point drawing with a black square from (2, 2) to (8, 8).
fn square_svg() -> String {
    svg(
        10,
        10,
        r##"<rect x="2" y="2" width="6" height="6" fill="#000000"/>"##,
    )
}

/// A 40 x 20 point drawing of "OH" centred on (20, 10), in `family` at `weight`.
fn text_svg(family: &str, weight: u16, text: &str) -> String {
    let body = format!(
        r#"<text x="20" y="10" text-anchor="middle" dominant-baseline="central" font-family="{family}" font-size="12" font-weight="{weight}">{text}</text>"#
    );
    svg(40, 20, &body)
}

/// Draws `drawing` at `width_px` x `height_px` pixels, with `scale` pixels per point.
fn draw(
    drawing: &str,
    width_px: u32,
    height_px: u32,
    scale: f32,
    background: Background,
) -> Result<Vec<u8>, RasterError> {
    rasterizer().rasterize(&RasterRequest {
        svg: drawing,
        width_px,
        height_px,
        scale,
        background,
    })
}

/// Decodes `bytes`, which must be an 8-bit RGBA PNG.
fn decode(bytes: &[u8]) -> Result<Picture, Box<dyn Error>> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info()?;
    let size = reader
        .output_buffer_size()
        .ok_or("the PNG has no output buffer size")?;
    let mut rgba = vec![0_u8; size];
    let info = reader.next_frame(&mut rgba)?;
    if !matches!(info.color_type, png::ColorType::Rgba)
        || !matches!(info.bit_depth, png::BitDepth::Eight)
    {
        return Err(format!(
            "expected 8-bit RGBA, got {:?} at {:?}",
            info.color_type, info.bit_depth
        )
        .into());
    }
    rgba.truncate(info.buffer_size());
    Ok(Picture {
        width: info.width,
        height: info.height,
        rgba,
    })
}

/// Draws "OH" in `family` at `weight` on a 40 x 20 pixel picture at scale 1.
fn text_picture(family: &str, weight: u16) -> Result<Picture, Box<dyn Error>> {
    let bytes = draw(
        &text_svg(family, weight, "OH"),
        40,
        20,
        1.0,
        Background::Transparent,
    )?;
    decode(&bytes)
}

/// Draws `text` alone on a 40 x 20 pixel picture at scale 1, with its baseline at y = 10 and its
/// start at x = 20, so that no anchor or baseline depends on the face's metrics.
fn glyph_picture(family: &str, text: &str) -> Result<Picture, Box<dyn Error>> {
    let body =
        format!(r#"<text x="20" y="10" font-family="{family}" font-size="12">{text}</text>"#);
    let bytes = draw(&svg(40, 20, &body), 40, 20, 1.0, Background::Transparent)?;
    decode(&bytes)
}

/// The pixel at (`x`, `y`), counted from the top left.
fn pixel(picture: &Picture, x: u32, y: u32) -> Result<[u8; 4], Box<dyn Error>> {
    let index = usize::try_from(u64::from(y) * u64::from(picture.width) + u64::from(x))? * 4;
    let bytes = picture
        .rgba
        .get(index..index + 4)
        .ok_or_else(|| format!("pixel ({x}, {y}) is outside the picture"))?;
    Ok(<[u8; 4]>::try_from(bytes)?)
}

/// How many pixels have a non-zero alpha.
fn ink_pixels(picture: &Picture) -> usize {
    picture
        .rgba
        .chunks_exact(4)
        .filter(|pixel| matches!(pixel, [_, _, _, alpha] if *alpha > 0))
        .count()
}

/// The width and height that the IHDR chunk of the PNG `bytes` declares.
fn ihdr_size(bytes: &[u8]) -> Result<(u32, u32), Box<dyn Error>> {
    let width = bytes.get(16..20).ok_or("the PNG has no IHDR width")?;
    let height = bytes.get(20..24).ok_or("the PNG has no IHDR height")?;
    Ok((
        u32::from_be_bytes(<[u8; 4]>::try_from(width)?),
        u32::from_be_bytes(<[u8; 4]>::try_from(height)?),
    ))
}

/// The lowercase hex SHA-256 of `bytes`.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The bytes of the 1x1 PNG in `PIXEL_PNG_BASE64`.
fn pixel_png() -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(STANDARD.decode(PIXEL_PNG_BASE64)?)
}

/// Whether each channel of `actual` is within `tolerance` of `expected`.
fn near(actual: [u8; 4], expected: [u8; 4], tolerance: u8) -> bool {
    actual
        .iter()
        .zip(expected.iter())
        .all(|(actual, expected)| actual.abs_diff(*expected) <= tolerance)
}

/// Whether the font file `data` maps `character` to a glyph, read from the file itself.
fn font_has_glyph(data: &[u8], character: char) -> Result<bool, Box<dyn Error>> {
    let font = skrifa::FontRef::new(data).map_err(|error| format!("{error:?}"))?;
    Ok(font.charmap().map(character).is_some())
}

fn request(family: GenericFamily, weight: u16, italic: bool) -> FaceRequest {
    FaceRequest {
        family,
        weight,
        italic,
    }
}

fn bundled(name: &'static str, weight: u16, italic: bool) -> BundledFace {
    BundledFace {
        name,
        weight,
        italic,
    }
}

#[test]
fn a_filled_square_has_a_black_pixel_and_exact_ihdr() -> TestResult {
    let bytes = draw(&square_svg(), 20, 20, 2.0, Background::Transparent)?;
    assert_eq!(
        bytes.get(..8),
        Some(PNG_SIGNATURE.as_slice()),
        "the output must start with the PNG signature"
    );
    assert_eq!(
        bytes.get(12..16),
        Some(b"IHDR".as_slice()),
        "the first chunk must be IHDR"
    );
    assert_eq!(
        ihdr_size(&bytes)?,
        (20, 20),
        "the IHDR size must be the requested pixel size"
    );
    let picture = decode(&bytes)?;
    assert_eq!(
        (picture.width, picture.height),
        (20, 20),
        "the decoded size must match the IHDR"
    );
    assert_eq!(
        pixel(&picture, 10, 10)?,
        [0, 0, 0, 255],
        "the centre of the square at scale 2 must be black"
    );
    Ok(())
}

#[test]
fn corners_follow_the_background() -> TestResult {
    let cases = [
        (Background::Transparent, [0, 0, 0, 0]),
        (Background::White, [255, 255, 255, 255]),
    ];
    let mut pictures = Vec::new();
    for (background, corner) in cases {
        let bytes = draw(&square_svg(), 20, 20, 2.0, background)?;
        let picture = decode(&bytes)?;
        assert_eq!(
            pixel(&picture, 0, 0)?,
            corner,
            "the top left corner on {background:?}"
        );
        pictures.push(bytes);
    }
    let [transparent, white] = pictures.as_slice() else {
        return Err("two pictures were expected".into());
    };
    assert_ne!(
        transparent, white,
        "a transparent and a white picture must differ"
    );
    Ok(())
}

#[test]
fn text_draws_ink_in_each_generic_family() -> TestResult {
    let mut pictures = Vec::new();
    for family in ["sans-serif", "serif", "monospace"] {
        let picture = text_picture(family, 500)?;
        let ink = ink_pixels(&picture);
        assert!(
            ink > 0,
            "{family} text must draw ink, got {ink} inked pixels"
        );
        pictures.push((family, picture.rgba));
    }
    for (index, (first_family, first)) in pictures.iter().enumerate() {
        for (second_family, second) in pictures.iter().skip(index + 1) {
            assert_ne!(
                first, second,
                "{first_family} and {second_family} must draw different pixels"
            );
        }
    }
    Ok(())
}

#[test]
fn no_system_font_is_used() -> TestResult {
    // DejaVu Sans is a common system font. The rasterizer loads no system font, so the unknown
    // name falls back to the serif face, which is what the serif family draws with.
    let unknown_name = text_picture("DejaVu Sans", 500)?;
    let serif = text_picture("serif", 500)?;
    let sans = text_picture("sans-serif", 500)?;
    assert_eq!(
        unknown_name.rgba, serif.rgba,
        "an unknown family must draw with the serif face"
    );
    assert_ne!(
        unknown_name.rgba, sans.rgba,
        "an unknown family must not draw with the sans-serif face"
    );
    Ok(())
}

#[test]
fn face_for_picks_the_face_fontdb_selects() -> TestResult {
    assert_eq!(rasterizer().font_bundle(), "chemifree-raster-fonts-1");
    let cases = [
        (
            request(GenericFamily::SansSerif, 400, false),
            bundled("Geist Regular", 400, false),
        ),
        (
            request(GenericFamily::SansSerif, 500, false),
            bundled("Geist Medium", 500, false),
        ),
        (
            request(GenericFamily::SansSerif, 700, false),
            bundled("Geist Medium", 500, false),
        ),
        (
            request(GenericFamily::SansSerif, 400, true),
            bundled("Geist Regular", 400, false),
        ),
        (
            request(GenericFamily::Serif, 400, false),
            bundled("Liberation Serif Regular", 400, false),
        ),
        (
            request(GenericFamily::Serif, 500, false),
            bundled("Liberation Serif Regular", 400, false),
        ),
        (
            request(GenericFamily::Monospace, 700, true),
            bundled("Liberation Mono Regular", 400, false),
        ),
    ];
    for (requested, expected) in cases {
        assert_eq!(
            rasterizer().face_for(requested),
            Some(expected),
            "face_for({requested:?})"
        );
    }
    Ok(())
}

#[test]
fn covers_checks_every_bundled_face_cmap() -> TestResult {
    let cases = [
        ('H', true),
        ('\u{03B1}', true),
        ('\u{2212}', true),
        ('\u{2026}', true),
        ('\u{21CC}', false),
        ('\u{1F600}', false),
    ];
    for (character, expected) in cases {
        assert_eq!(
            rasterizer().covers(character),
            expected,
            "covers({character:?})"
        );
    }
    Ok(())
}

#[test]
fn fallback_for_names_the_first_bundled_face_with_the_character() -> TestResult {
    const DELTA: char = '\u{0394}';
    // The rows below rest on font facts, so the font files must confirm those facts first.
    assert!(
        !font_has_glyph(GEIST_REGULAR, DELTA)?,
        "Geist Regular must lack U+0394"
    );
    assert!(
        !font_has_glyph(GEIST_MEDIUM, DELTA)?,
        "Geist Medium must lack U+0394"
    );
    assert!(
        font_has_glyph(LIBERATION_SERIF_REGULAR, DELTA)?,
        "Liberation Serif Regular must have U+0394"
    );
    let liberation_serif = bundled("Liberation Serif Regular", 400, false);
    let cases = [
        (
            request(GenericFamily::SansSerif, 400, false),
            DELTA,
            Some(liberation_serif),
        ),
        (
            request(GenericFamily::SansSerif, 500, false),
            DELTA,
            Some(liberation_serif),
        ),
        (request(GenericFamily::Serif, 400, false), DELTA, None),
        (request(GenericFamily::SansSerif, 400, false), 'H', None),
        (
            request(GenericFamily::SansSerif, 400, false),
            '\u{21CC}',
            None,
        ),
    ];
    for (requested, character, expected) in cases {
        assert_eq!(
            rasterizer().fallback_for(requested, character),
            expected,
            "fallback_for({requested:?}, {character:?})"
        );
    }
    Ok(())
}

#[test]
fn a_character_missing_from_the_primary_face_is_drawn_with_the_fallback() -> TestResult {
    // Geist has no U+0394, so usvg draws it with Liberation Serif, exactly as a serif run does.
    let sans = glyph_picture("sans-serif", "\u{0394}")?;
    let serif = glyph_picture("serif", "\u{0394}")?;
    assert!(
        ink_pixels(&sans) > 0,
        "the fallback face must draw the character"
    );
    assert_eq!(
        sans.rgba, serif.rgba,
        "the fallback glyph must be the Liberation Serif glyph at the same size"
    );
    Ok(())
}

#[test]
fn an_embedded_png_data_uri_is_drawn() -> TestResult {
    let image = decode(&pixel_png()?)?;
    let expected = pixel(&image, 0, 0)?;
    let drawing = svg(
        4,
        4,
        &format!(
            r#"<image x="0" y="0" width="4" height="4" xlink:href="data:image/png;base64,{PIXEL_PNG_BASE64}"/>"#
        ),
    );
    let picture = decode(&draw(&drawing, 4, 4, 1.0, Background::Transparent)?)?;
    let drawn = pixel(&picture, 2, 2)?;
    // The picture stores premultiplied colour and the filter resamples, so each channel may
    // round by one step.
    assert!(
        near(drawn, expected, 2),
        "the image colour {expected:?} must be drawn in its box, got {drawn:?}"
    );
    Ok(())
}

#[test]
fn an_image_path_is_never_read_from_disk() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("pixel.png");
    std::fs::write(&path, pixel_png()?)?;
    assert!(
        path.is_file(),
        "the image file must exist, or the test proves nothing"
    );
    let with_path = svg(
        4,
        4,
        &format!(
            r#"<image x="0" y="0" width="4" height="4" xlink:href="{}"/>"#,
            path.display()
        ),
    );
    let without_image = svg(4, 4, "");
    let drawn = decode(&draw(&with_path, 4, 4, 1.0, Background::Transparent)?)?;
    let empty = decode(&draw(&without_image, 4, 4, 1.0, Background::Transparent)?)?;
    assert_eq!(
        drawn.rgba, empty.rgba,
        "a path href must draw nothing and must not read the file"
    );
    Ok(())
}

#[test]
fn invalid_svg_is_a_typed_error() -> TestResult {
    let result = draw("not svg", 4, 4, 1.0, Background::Transparent);
    assert!(
        matches!(result, Err(RasterError::InvalidSvg(_))),
        "expected InvalidSvg, got {result:?}"
    );
    Ok(())
}

#[test]
fn a_zero_sized_picture_is_an_allocation_error() -> TestResult {
    let result = draw(&square_svg(), 0, 0, 1.0, Background::Transparent);
    assert_eq!(
        result,
        Err(RasterError::Allocation),
        "a picture without pixels cannot be allocated"
    );
    Ok(())
}

#[test]
fn golden_text_checksum_is_pinned() -> TestResult {
    let drawing = text_svg("sans-serif", 500, "OH");
    let transparent = decode(&draw(&drawing, 80, 40, 2.0, Background::Transparent)?)?;
    let white = decode(&draw(&drawing, 80, 40, 2.0, Background::White)?)?;
    assert_eq!(
        sha256_hex(&transparent.rgba),
        GOLDEN_SANS_OH_SHA256,
        "the decoded pixels of the golden drawing changed"
    );
    assert_ne!(
        sha256_hex(&white.rgba),
        sha256_hex(&transparent.rgba),
        "a white background must change the pixels"
    );
    Ok(())
}
