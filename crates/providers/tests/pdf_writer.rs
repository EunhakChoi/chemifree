//! Behavioral tests of the PDF writer (P40 S4a). krilla and krilla-svg draw the SVG drawing of an
//! export on one PDF page per requested page, with the bundled faces only: text is embedded as
//! text, no image file is read, and no date is written. The tests read the bytes that the writer
//! returns, so they check what a PDF reader would see, not the writer's internals.

use std::error::Error;
use std::io::Read;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chemifree_application::pdf::{PdfError, PdfPage, PdfRequest, PdfWriter};
use chemifree_application::raster::{BundledFonts, FaceRequest, GenericFamily, Rasterizer};
use chemifree_application::svg::ViewBox;
use chemifree_providers::pdf::KrillaPdfWriter;
use chemifree_providers::raster::ResvgRasterizer;
use flate2::read::ZlibDecoder;

type TestResult = Result<(), Box<dyn Error>>;

/// The id of the bundled fonts, which the PDF writer and the rasterizer both report.
const FONT_BUNDLE: &str = "chemifree-raster-fonts-1";

/// A 1x1 RGBA PNG, the same image as in raster_png.rs.
const PIXEL_PNG_BASE64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";

/// The characters of the coverage and fallback checks: Latin, Greek, a minus sign, an ellipsis, a
/// symbol that no bundled face has, and an emoji that no bundled face has.
const CHARACTERS: [char; 9] = [
    'H',
    'O',
    '2',
    '\u{0394}',
    '\u{03B1}',
    '\u{2212}',
    '\u{2026}',
    '\u{21CC}',
    '\u{1F600}',
];

/// The keys and XMP properties that would carry a creation or modification date.
const DATE_KEYS: [&[u8]; 4] = [
    b"/CreationDate",
    b"/ModDate",
    b"xmp:CreateDate",
    b"xmp:ModifyDate",
];

/// The view box with its origin at (`x`, `y`) and the size `width` x `height` pt.
fn view_box(x: f64, y: f64, width: f64, height: f64) -> ViewBox {
    ViewBox {
        x,
        y,
        width,
        height,
    }
}

/// The page whose top-left corner is at (`x`, `y`) of the drawing, `width` x `height` pt.
fn page(x: f64, y: f64, width: f64, height: f64) -> PdfPage {
    PdfPage {
        x,
        y,
        width,
        height,
    }
}

/// An SVG whose viewBox is `frame` and whose size is the width and height of `frame`, holding
/// `body`.
fn svg_in(frame: ViewBox, body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{}pt" height="{}pt" viewBox="{} {} {} {}">{body}</svg>"#,
        frame.width, frame.height, frame.x, frame.y, frame.width, frame.height,
    )
}

/// An SVG of `width` x `height` pt whose viewBox starts at the origin, holding `body`.
fn drawing(width: f64, height: f64, body: &str) -> String {
    svg_in(view_box(0.0, 0.0, width, height), body)
}

/// A `<text>` of `text` in `family` at `weight`, centred on (20, 10) of a 40 x 20 pt drawing.
fn text_body(family: &str, weight: u16, text: &str) -> String {
    format!(
        r#"<text x="20" y="10" text-anchor="middle" dominant-baseline="central" font-family="{family}" font-size="12" font-weight="{weight}">{text}</text>"#
    )
}

/// An `<image>` of `href` in the 4 x 4 pt box at the origin.
fn image_body(href: &str) -> String {
    format!(r#"<image x="0" y="0" width="4" height="4" xlink:href="{href}"/>"#)
}

/// The PNG of `PIXEL_PNG_BASE64` as a data URI.
fn data_uri() -> String {
    format!("data:image/png;base64,{PIXEL_PNG_BASE64}")
}

/// The bytes of the PNG of `PIXEL_PNG_BASE64`.
fn pixel_png() -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(STANDARD.decode(PIXEL_PNG_BASE64)?)
}

/// Writes `svg` with one page per entry of `pages` and returns the PDF bytes.
fn write_pdf(svg: &str, view_box: ViewBox, pages: &[PdfPage]) -> Result<Vec<u8>, PdfError> {
    KrillaPdfWriter::new().write(&PdfRequest {
        svg,
        view_box,
        pages,
    })
}

/// The offset of the first occurrence of `needle` in `haystack` at or after `from`. `needle` must
/// not be empty.
fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    let tail = haystack.get(from..)?;
    tail.windows(needle.len())
        .position(|window| window == needle)
        .map(|offset| from + offset)
}

/// The offsets of every occurrence of `needle` in `haystack`, in order. `needle` must not be
/// empty.
fn occurrences(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = find(haystack, needle, from) {
        found.push(at);
        from = at + 1;
    }
    found
}

/// Whether `needle` occurs in `haystack`. `needle` must not be empty.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    find(haystack, needle, 0).is_some()
}

/// The offset of the first byte at or after `from` that is not white space.
fn skip_whitespace(pdf: &[u8], from: usize) -> usize {
    let mut at = from;
    while pdf.get(at).is_some_and(|byte| byte.is_ascii_whitespace()) {
        at += 1;
    }
    at
}

/// The offsets of each `/key` of the PDF whose value is the name `/value`, after optional white
/// space. pdf-writer writes `/Type /Page` or `/Type/Page` depending on its output mode, and both
/// spacings match. A longer name does not: `/Pages` is not `/Page`.
fn name_value_offsets(pdf: &[u8], key: &str, value: &str) -> Vec<usize> {
    let key_name = format!("/{key}");
    let value_name = format!("/{value}");
    occurrences(pdf, key_name.as_bytes())
        .into_iter()
        .filter(|&at| {
            let value_at = skip_whitespace(pdf, at + key_name.len());
            let after = value_at + value_name.len();
            pdf.get(value_at..after) == Some(value_name.as_bytes())
                && !pdf.get(after).is_some_and(|&byte| is_name_byte(byte))
        })
        .collect()
}

/// Whether the PDF holds `/key /value` as a name-valued entry, in either spacing.
fn has_name_value(pdf: &[u8], key: &str, value: &str) -> bool {
    !name_value_offsets(pdf, key, value).is_empty()
}

/// How many page objects the PDF holds: `/Type /Page`, which is not the `/Type /Pages` tree.
fn page_count(pdf: &[u8]) -> usize {
    name_value_offsets(pdf, "Type", "Page").len()
}

/// The width and height in pt of each `/MediaBox` of the PDF, in file order.
fn media_box_sizes(pdf: &[u8]) -> Result<Vec<(f64, f64)>, Box<dyn Error>> {
    const KEY: &[u8] = b"/MediaBox";
    let mut sizes = Vec::new();
    for at in occurrences(pdf, KEY) {
        let open = find(pdf, b"[", at).ok_or("a /MediaBox has no array")?;
        let close = find(pdf, b"]", open).ok_or("a /MediaBox array is not closed")?;
        let body = pdf
            .get(open + 1..close)
            .ok_or("a /MediaBox array is out of range")?;
        let numbers = std::str::from_utf8(body)?
            .split_ascii_whitespace()
            .map(str::parse::<f64>)
            .collect::<Result<Vec<f64>, _>>()?;
        match numbers.as_slice() {
            [left, bottom, right, top] => sizes.push((right - left, top - bottom)),
            _ => {
                return Err(format!("a /MediaBox has {} numbers, not four", numbers.len()).into());
            }
        }
    }
    Ok(sizes)
}

/// Whether `byte` can be part of a PDF name written without delimiters.
fn is_name_byte(byte: u8) -> bool {
    !byte.is_ascii_whitespace()
        && !matches!(
            byte,
            b'/' | b'[' | b']' | b'<' | b'>' | b'(' | b')' | b'{' | b'}' | b'%'
        )
}

/// `name` without its subset tag: six capital letters and a `+`, as krilla writes them.
fn without_subset_tag(name: &str) -> Result<&str, String> {
    let (tag, postscript) = name
        .split_once('+')
        .ok_or_else(|| format!("{name} has no subset tag"))?;
    if tag.len() == 6 && tag.bytes().all(|byte| byte.is_ascii_uppercase()) {
        Ok(postscript)
    } else {
        Err(format!("{name} has no six-letter subset tag"))
    }
}

/// The PostScript name of each `/BaseFont` of the PDF, without its subset tag, in file order.
fn base_font_names(pdf: &[u8]) -> Result<Vec<String>, Box<dyn Error>> {
    const KEY: &[u8] = b"/BaseFont";
    let mut names = Vec::new();
    for at in occurrences(pdf, KEY) {
        let slash = skip_whitespace(pdf, at + KEY.len());
        if pdf.get(slash) != Some(&b'/') {
            return Err(format!("the /BaseFont at {at} has no name").into());
        }
        let raw: Vec<u8> = pdf
            .get(slash + 1..)
            .ok_or("a /BaseFont name is out of range")?
            .iter()
            .copied()
            .take_while(|&byte| is_name_byte(byte))
            .collect();
        let name = String::from_utf8(raw)?;
        names.push(without_subset_tag(&name)?.to_string());
    }
    Ok(names)
}

/// The decoded bytes of the FlateDecode stream of the object whose header starts at `from`.
fn inflate_stream_after(pdf: &[u8], from: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    const KEYWORD: &[u8] = b"stream";
    let keyword = find(pdf, KEYWORD, from).ok_or("the object has no stream keyword")?;
    // The stream dictionary lies between the object header and the keyword.
    if find(pdf, b"/FlateDecode", from).is_none_or(|at| at >= keyword) {
        return Err("the stream is not FlateDecode".into());
    }
    let mut start = keyword + KEYWORD.len();
    // The keyword is followed by an end-of-line marker, CRLF or LF.
    if pdf.get(start) == Some(&b'\r') {
        start += 1;
    }
    if pdf.get(start) == Some(&b'\n') {
        start += 1;
    }
    let end = find(pdf, b"endstream", start).ok_or("the stream has no endstream")?;
    let data = pdf
        .get(start..end)
        .ok_or("the stream bounds are out of range")?;
    let mut decoded = Vec::new();
    ZlibDecoder::new(data).read_to_end(&mut decoded)?;
    Ok(decoded)
}

/// The object number of the content stream that the first `/Contents` of the PDF refers to.
fn contents_object_number(pdf: &[u8]) -> Result<usize, Box<dyn Error>> {
    const KEY: &[u8] = b"/Contents";
    let start = find(pdf, KEY, 0).ok_or("the PDF has no /Contents")? + KEY.len();
    // The reference is `N 0 R`, so a short window after the key holds it.
    let head: Vec<u8> = pdf.iter().skip(start).take(16).copied().collect();
    let text = std::str::from_utf8(&head)?;
    let number = text
        .split_ascii_whitespace()
        .next()
        .ok_or("/Contents has no object number")?;
    let number: usize = number.parse()?;
    Ok(number)
}

/// The decoded content stream of the first page of the PDF.
fn page_content(pdf: &[u8]) -> Result<String, Box<dyn Error>> {
    let number = contents_object_number(pdf)?;
    // krilla and pdf-writer start each object header on its own line.
    let header = format!("\n{number} 0 obj");
    let object = find(pdf, header.as_bytes(), 0)
        .ok_or_else(|| format!("object {number} is not in the PDF"))?;
    Ok(String::from_utf8(inflate_stream_after(pdf, object)?)?)
}

/// Whether `content` shows text with the `Tj` or `TJ` operator. The operator must stand alone, with
/// no letter or digit on either side, because pdf-writer's compact output may leave no space
/// before it.
fn shows_text(content: &[u8]) -> bool {
    [b"Tj".as_slice(), b"TJ".as_slice()].iter().any(|operator| {
        occurrences(content, operator).into_iter().any(|at| {
            let before = at.checked_sub(1).and_then(|index| content.get(index));
            let after = content.get(at + operator.len());
            before.is_none_or(|byte| !byte.is_ascii_alphanumeric())
                && after.is_none_or(|byte| !byte.is_ascii_alphanumeric())
        })
    })
}

/// A PDF transformation matrix [a b c d e f]. The point (x, y) maps to
/// (a x + c y + e, b x + d y + f).
#[derive(Clone, Copy, Debug)]
struct Matrix([f64; 6]);

/// The identity matrix, which maps every point to itself.
const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

impl Matrix {
    /// The matrix that maps a point by `self` and then by `next`.
    fn then(self, next: Self) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let [p, q, r, s, t, u] = next.0;
        Self([
            a * p + b * r,
            a * q + b * s,
            c * p + d * r,
            c * q + d * s,
            e * p + f * r + t,
            e * q + f * s + u,
        ])
    }

    /// The point (x, y) mapped by this matrix.
    fn apply(self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }
}

/// Whether `token` is a content-stream operator: letters, with `*`, `'` or `"` in some of them.
fn is_operator(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'*' | b'\'' | b'"'))
}

/// The operands of the operator `operator` as an array of exactly `N` numbers.
fn operands_of<const N: usize>(operator: &str, operands: &[f64]) -> Result<[f64; N], String> {
    <[f64; N]>::try_from(operands)
        .map_err(|_| format!("{operator} takes {N} operands, got {operands:?}"))
}

/// The bounds (x0, y0, x1, y1) of `points`, or `None` when there are no points.
fn bounds_of(points: &[(f64, f64)]) -> Option<[f64; 4]> {
    let &(first_x, first_y) = points.first()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first_x, first_y, first_x, first_y);
    for &(x, y) in points {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    Some([x0, y0, x1, y1])
}

/// The bounds in pt of each path that `content` fills. Each path point is mapped by the current
/// transformation matrix when the path adds it, as the PDF specification defines. Only the
/// operators that the placement check needs are interpreted; the others are skipped.
fn fill_bounds(content: &str) -> Result<Vec<[f64; 4]>, Box<dyn Error>> {
    let mut bounds = Vec::new();
    let mut ctm = IDENTITY;
    let mut saved = Vec::new();
    let mut operands: Vec<f64> = Vec::new();
    let mut points: Vec<(f64, f64)> = Vec::new();
    for token in content.split_ascii_whitespace() {
        if let Ok(number) = token.parse::<f64>() {
            operands.push(number);
            continue;
        }
        if !is_operator(token) {
            // A name, a string or an array operand. No operator of this check reads one.
            continue;
        }
        match token {
            "q" => saved.push(ctm),
            "Q" => ctm = saved.pop().ok_or("Q without a matching q")?,
            "cm" => {
                let [a, b, c, d, e, f] = operands_of::<6>(token, &operands)?;
                // The new matrix maps a point first, so the current matrix is applied after it.
                ctm = Matrix([a, b, c, d, e, f]).then(ctm);
            }
            "m" | "l" => {
                let [x, y] = operands_of::<2>(token, &operands)?;
                points.push(ctm.apply(x, y));
            }
            "c" => {
                // The end point of a curve is its last two operands.
                let [_, _, _, _, x, y] = operands_of::<6>(token, &operands)?;
                points.push(ctm.apply(x, y));
            }
            "re" => {
                let [x, y, width, height] = operands_of::<4>(token, &operands)?;
                let corners = [
                    (x, y),
                    (x + width, y),
                    (x + width, y + height),
                    (x, y + height),
                ];
                for (px, py) in corners {
                    points.push(ctm.apply(px, py));
                }
            }
            "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => {
                bounds.extend(bounds_of(&points));
                points.clear();
            }
            "n" | "S" | "s" => points.clear(),
            _ => {}
        }
        operands.clear();
    }
    Ok(bounds)
}

/// Whether two lengths in pt agree within 0.01 pt.
fn near(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= 0.01
}

/// Whether `actual` and `expected` agree within 0.01 pt in every coordinate.
fn same_bounds(actual: &[f64; 4], expected: &[f64; 4]) -> bool {
    actual.iter().zip(expected).all(|(a, e)| near(*a, *e))
}

/// What a write answered: the page count of the PDF it returned, or the kind of its error.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Pages(usize),
    InvalidSvg,
    Writing,
}

/// The outcome of a write result.
fn outcome(result: Result<Vec<u8>, PdfError>) -> Outcome {
    match result {
        Ok(pdf) => Outcome::Pages(page_count(&pdf)),
        Err(PdfError::InvalidSvg(_)) => Outcome::InvalidSvg,
        Err(PdfError::Writing(_)) => Outcome::Writing,
    }
}

#[test]
fn one_page_per_request_with_the_requested_media_box() -> TestResult {
    let square = drawing(
        10.0,
        10.0,
        r##"<rect x="0" y="0" width="10" height="10" fill="#000000"/>"##,
    );
    let requested = [(595.2756, 841.8898), (300.0, 200.0), (72.0, 72.0)];
    let pages = [
        page(0.0, 0.0, 595.2756, 841.8898),
        page(5.0, 5.0, 300.0, 200.0),
        page(-20.0, -20.0, 72.0, 72.0),
    ];
    let pdf = write_pdf(&square, view_box(0.0, 0.0, 10.0, 10.0), &pages)?;
    assert_eq!(
        page_count(&pdf),
        requested.len(),
        "one page object per requested page"
    );
    let sizes = media_box_sizes(&pdf)?;
    assert_eq!(
        sizes.len(),
        requested.len(),
        "one /MediaBox per requested page, got {sizes:?}"
    );
    for (index, (size, wanted)) in sizes.iter().zip(requested).enumerate() {
        assert!(
            near(size.0, wanted.0) && near(size.1, wanted.1),
            "page {index} must be {wanted:?} pt, got {size:?}"
        );
    }
    Ok(())
}

#[test]
fn two_writes_are_byte_identical_and_carry_no_dates() -> TestResult {
    let body = format!(
        "{}{}",
        text_body("sans-serif", 400, "OH"),
        image_body(&data_uri())
    );
    let svg = drawing(40.0, 20.0, &body);
    let pages = [page(0.0, 0.0, 40.0, 20.0)];
    let request = PdfRequest {
        svg: &svg,
        view_box: view_box(0.0, 0.0, 40.0, 20.0),
        pages: &pages,
    };
    let first = KrillaPdfWriter::new().write(&request)?;
    let second = KrillaPdfWriter::new().write(&request)?;
    assert!(
        first == second,
        "two writes of one request differ: {} and {} bytes",
        first.len(),
        second.len()
    );
    for key in DATE_KEYS {
        assert!(
            !contains(&first, key),
            "the PDF must carry no {}",
            String::from_utf8_lossy(key)
        );
    }
    Ok(())
}

#[test]
fn text_is_embedded_as_text_with_a_bundled_font() -> TestResult {
    let pdf = write_pdf(
        &drawing(40.0, 20.0, &text_body("sans-serif", 400, "OH")),
        view_box(0.0, 0.0, 40.0, 20.0),
        &[page(0.0, 0.0, 40.0, 20.0)],
    )?;
    assert!(
        contains(&pdf, b"/FontFile"),
        "text must embed a font program"
    );
    let names = base_font_names(&pdf)?;
    assert!(
        names.iter().any(|name| name.starts_with("Geist")),
        "sans-serif text must embed Geist, got {names:?}"
    );
    let content = page_content(&pdf)?;
    assert!(
        shows_text(content.as_bytes()),
        "text must be shown by a text operator, not drawn as outlines"
    );
    Ok(())
}

#[test]
fn text_in_an_unbundled_family_embeds_only_bundled_faces() -> TestResult {
    let pdf = write_pdf(
        &drawing(40.0, 20.0, &text_body("DejaVu Sans", 400, "OH")),
        view_box(0.0, 0.0, 40.0, 20.0),
        &[page(0.0, 0.0, 40.0, 20.0)],
    )?;
    let names = base_font_names(&pdf)?;
    assert!(!names.is_empty(), "the text must embed a font");
    for name in &names {
        assert!(
            name.starts_with("Geist") || name.starts_with("Liberation"),
            "the PDF embeds {name}, which is not a bundled face: no system font may be loaded"
        );
    }
    Ok(())
}

#[test]
fn an_image_href_that_is_not_a_data_uri_reads_no_file() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("pixel.png");
    std::fs::write(&path, pixel_png()?)?;
    assert!(
        path.is_file(),
        "the image file must exist, or the test proves nothing"
    );
    let pages = [page(0.0, 0.0, 40.0, 20.0)];
    let by_path = drawing(40.0, 20.0, &image_body(&path.display().to_string()));
    let pdf = write_pdf(&by_path, view_box(0.0, 0.0, 40.0, 20.0), &pages)?;
    assert!(
        !has_name_value(&pdf, "Subtype", "Image"),
        "a path href must not be read, yet the PDF embeds an image"
    );
    // The control: the same picture as a data URI is embedded, so the absence above is not a
    // failure of image drawing.
    let by_data_uri = drawing(40.0, 20.0, &image_body(&data_uri()));
    let control = write_pdf(&by_data_uri, view_box(0.0, 0.0, 40.0, 20.0), &pages)?;
    assert!(
        has_name_value(&control, "Subtype", "Image"),
        "control: a data URI image must be embedded"
    );
    Ok(())
}

#[test]
fn refused_and_blank_requests() -> TestResult {
    /// One request of the table and the outcome it must have.
    struct Case<'a> {
        name: &'static str,
        view_box: ViewBox,
        svg: &'a str,
        pages: &'a [PdfPage],
        expected: Outcome,
    }
    let two_pages = [page(0.0, 0.0, 10.0, 10.0), page(0.0, 0.0, 10.0, 10.0)];
    let no_pages: [PdfPage; 0] = [];
    let square = drawing(
        10.0,
        10.0,
        r##"<rect width="10" height="10" fill="#000000"/>"##,
    );
    let cases = [
        Case {
            name: "a zero-width view box draws nothing and does not read the SVG",
            view_box: view_box(0.0, 0.0, 0.0, 10.0),
            svg: "not svg",
            pages: &two_pages,
            expected: Outcome::Pages(2),
        },
        Case {
            name: "a zero-height view box draws nothing and does not read the SVG",
            view_box: view_box(0.0, 0.0, 10.0, 0.0),
            svg: "not svg",
            pages: &two_pages,
            expected: Outcome::Pages(2),
        },
        Case {
            name: "a drawing that does not parse is refused as InvalidSvg",
            view_box: view_box(0.0, 0.0, 10.0, 10.0),
            svg: "not svg",
            pages: &two_pages,
            expected: Outcome::InvalidSvg,
        },
        Case {
            name: "a request without pages is refused as Writing",
            view_box: view_box(0.0, 0.0, 10.0, 10.0),
            svg: &square,
            pages: &no_pages,
            expected: Outcome::Writing,
        },
    ];
    for case in cases {
        let got = outcome(write_pdf(case.svg, case.view_box, case.pages));
        assert_eq!(got, case.expected, "{}", case.name);
    }
    Ok(())
}

#[test]
fn the_page_shows_the_drawing_translated_to_its_origin() -> TestResult {
    // The viewBox starts at (10, 20) and the page at (110, 220), so the drawing moves by
    // (-100, -200). The drawing point (110, 220) is then the top-left corner of the page, which is
    // (0, 100) in PDF space on a 100 pt page. A 10 pt square at (110, 220) therefore fills
    // (0, 90) to (10, 100). The square lies outside the viewBox, so krilla-svg's viewport clip
    // hides it on this page; the check is on where its path is placed.
    let frame = view_box(10.0, 20.0, 40.0, 20.0);
    let body = r##"<rect x="110" y="220" width="10" height="10" fill="#000000"/>"##;
    let pdf = write_pdf(
        &svg_in(frame, body),
        frame,
        &[page(110.0, 220.0, 100.0, 100.0)],
    )?;
    let fills = fill_bounds(&page_content(&pdf)?)?;
    let expected = [0.0, 90.0, 10.0, 100.0];
    assert!(
        fills.iter().any(|bounds| same_bounds(bounds, &expected)),
        "the square must fill (0, 90) to (10, 100) on the 100 pt page, got {fills:?}"
    );
    Ok(())
}

#[test]
fn the_writer_and_the_rasterizer_choose_the_same_faces() -> TestResult {
    let writer = KrillaPdfWriter::new();
    let rasterizer = ResvgRasterizer::new();
    assert_eq!(writer.font_bundle(), FONT_BUNDLE);
    assert_eq!(rasterizer.font_bundle(), FONT_BUNDLE);
    for character in CHARACTERS {
        assert_eq!(
            writer.covers(character),
            rasterizer.covers(character),
            "covers({character:?})"
        );
    }
    for family in [
        GenericFamily::SansSerif,
        GenericFamily::Serif,
        GenericFamily::Monospace,
    ] {
        for weight in (100_u16..=900).step_by(100) {
            for italic in [false, true] {
                let request = FaceRequest {
                    family,
                    weight,
                    italic,
                };
                let face = writer.face_for(request);
                assert!(
                    face.is_some(),
                    "face_for({request:?}) must choose a bundled face"
                );
                assert_eq!(face, rasterizer.face_for(request), "face_for({request:?})");
                for character in CHARACTERS {
                    assert_eq!(
                        writer.fallback_for(request, character),
                        rasterizer.fallback_for(request, character),
                        "fallback_for({request:?}, {character:?})"
                    );
                }
            }
        }
    }
    Ok(())
}
