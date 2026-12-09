//! Scientific symbols (P36 S3a) through the public contract. `add_symbol` and `update_symbol` are
//! transaction commands on a free-floating `symbol` scene object: its glyph is fixed, its centre
//! moves through the existing move, arrange and transform commands, and its angle turns and mirrors
//! with them. The SVG, PNG and PDF drawings, `render.scene`, the scene clipboard (version 9) and the
//! page grid carry it. No chemistry reads a symbol, and the molecule and drawing codecs report it as
//! a `scene_object` loss.

use std::error::Error;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::{Application, transport_base64};
use chemifree_domain::document::{EditError, Point};
use chemifree_domain::scene::{SceneError, Symbol, SymbolKind};
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::pdf::KrillaPdfWriter;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::raster::ResvgRasterizer;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec, V2000Codec};
use serde_json::{Map, Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The seven glyphs, as their wire names and domain kinds.
const SYMBOL_KINDS: [(&str, SymbolKind); 7] = [
    ("plus", SymbolKind::Plus),
    ("minus", SymbolKind::Minus),
    ("circled_plus", SymbolKind::CircledPlus),
    ("circled_minus", SymbolKind::CircledMinus),
    ("radical", SymbolKind::Radical),
    ("lone_pair", SymbolKind::LonePair),
    ("dagger", SymbolKind::Dagger),
];
/// The angles that the drawing tests turn a glyph to: none, and a clockwise quarter turn.
const ANGLES: [f64; 2] = [0.0, 90.0];
/// The colours that the drawing tests give a glyph: the theme default, then a canonical colour.
const COLOURS: [Option<&str>; 2] = [None, Some("#1A2B3C")];
/// How far a drawn number may differ from the geometry it comes from. The writer rounds to the
/// hundredth, so a rounded number is at most half of that away; the rest is slack for rotation.
const TOLERANCE: f64 = 0.006;
/// The bytes that every PNG file starts with.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// The bytes that every PDF file starts with.
const PDF_SIGNATURE: &[u8] = b"%PDF-";
/// The start and the end of the opening tag of a symbol's group in an SVG drawing.
const SYMBOL_GROUP_START: &str = r#"<g fill="none" stroke=""#;
const SYMBOL_GROUP_END: &str = r#"stroke-linecap="butt">"#;

/// An application with the codecs, image decoder, rasterizer and PDF writer that the symbol,
/// export and clipboard operations attach.
fn app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
        .with_image_decoder(EmbeddedPngDecoder)
        .with_rasterizer(ResvgRasterizer::new())
        .with_pdf_writer(KrillaPdfWriter::new())
}

/// Sends `operation` through `Application::execute` as request `request_id`, and returns the reply.
fn send(
    application: &App,
    request_id: &str,
    operation: &str,
    parameters: Value,
) -> TestResult<Value> {
    let request = json!({
        "contract": 1,
        "request_id": request_id,
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    Ok(serde_json::to_value(
        application.execute(request.to_string().as_bytes()),
    )?)
}

/// Sends `operation` under a request id that no call in this process has used.
fn call(application: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);
    let number = NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    send(
        application,
        &format!("symbol-{number}"),
        operation,
        parameters,
    )
}

/// Creates an empty document and returns its id.
fn create(application: &App) -> TestResult<String> {
    let reply = call(application, "document.create", json!({}))?;
    let id = reply["result"]["document"]["id"]
        .as_str()
        .ok_or("document.create replied without a document id")?;
    Ok(id.to_owned())
}

/// The `result` of `document.snapshot` for document `id`: its document, session and history.
fn document_snapshot(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(application, "document.snapshot", json!({"document_id": id}))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply["result"].clone())
}

/// The current revision of document `id`.
fn revision(application: &App, id: &str) -> TestResult<u64> {
    let document = document_snapshot(application, id)?;
    let revision = document["document"]["revision"]
        .as_u64()
        .ok_or("the snapshot has no revision")?;
    Ok(revision)
}

/// Sends `commands` to document `id` as one transaction at its current revision, and returns the
/// reply whatever its outcome.
fn edit(application: &App, id: &str, commands: Value) -> TestResult<Value> {
    let expected_revision = revision(application, id)?;
    call(
        application,
        "document.transaction",
        json!({"document_id": id, "expected_revision": expected_revision, "commands": commands}),
    )
}

/// `edit`, which must be accepted.
fn accept(application: &App, id: &str, commands: Value) -> TestResult<Value> {
    let reply = edit(application, id, commands)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply)
}

/// Sends `history.undo` or `history.redo` for document `id` at `expected_revision`.
fn history(
    application: &App,
    operation: &str,
    id: &str,
    expected_revision: u64,
) -> TestResult<Value> {
    call(
        application,
        operation,
        json!({"document_id": id, "expected_revision": expected_revision}),
    )
}

/// The ids of the scene objects of `kind` in document `id`, in scene order.
fn ids_of_kind(application: &App, id: &str, kind: &str) -> TestResult<Vec<String>> {
    let document = document_snapshot(application, id)?;
    let objects = document["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the scene has no objects")?;
    let mut ids = Vec::new();
    for object in objects {
        if object["kind"] == kind {
            let found = object["id"].as_str().ok_or("a scene object has no id")?;
            ids.push(found.to_owned());
        }
    }
    Ok(ids)
}

/// The ids of every scene object in a `document.snapshot` result, in scene order.
fn all_ids(snapshot: &Value) -> TestResult<Vec<String>> {
    let objects = snapshot["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the scene has no objects")?;
    let mut ids = Vec::new();
    for object in objects {
        let found = object["id"].as_str().ok_or("a scene object has no id")?;
        ids.push(found.to_owned());
    }
    Ok(ids)
}

/// The scene object `object` of a `document.snapshot` result.
fn find_object(snapshot: &Value, object: &str) -> TestResult<Value> {
    let objects = snapshot["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the scene has no objects")?;
    objects
        .iter()
        .find(|candidate| candidate["id"] == object)
        .cloned()
        .ok_or_else(|| format!("the scene has no object {object}").into())
}

/// The scene object `object` of document `id`, as its snapshot reports it.
fn scene_object(application: &App, id: &str, object: &str) -> TestResult<Value> {
    let document = document_snapshot(application, id)?;
    find_object(&document, object)
}

/// The only item of `items`, which must hold exactly one.
fn only<'a, T>(items: &'a [T], what: &str) -> TestResult<&'a T> {
    match items {
        [single] => Ok(single),
        other => Err(format!("expected one {what}, found {}", other.len()).into()),
    }
}

/// Whether `id` is an object id of the form `s<n>`, which is how the scene allocates them.
fn is_fresh_id(id: &str) -> bool {
    id.strip_prefix('s')
        .and_then(|number| number.parse::<u64>().ok())
        .is_some()
}

/// The `(x, y)` position of a symbol object.
fn position_of(object: &Value) -> TestResult<(f64, f64)> {
    let x = object["position"]["x"]
        .as_f64()
        .ok_or("the symbol has no x position")?;
    let y = object["position"]["y"]
        .as_f64()
        .ok_or("the symbol has no y position")?;
    Ok((x, y))
}

/// The angle, in degrees, of a symbol object.
fn angle_of(object: &Value) -> TestResult<f64> {
    object["angle_deg"]
        .as_f64()
        .ok_or_else(|| format!("the symbol has no angle: {object}").into())
}

/// The add command of a `symbol` glyph at `position`, turned `angle_deg` and coloured `color`.
fn add_symbol(symbol: &str, position: (f64, f64), angle_deg: f64, color: Value) -> Value {
    json!({
        "op": "add_symbol",
        "symbol": symbol,
        "position": {"x": position.0, "y": position.1},
        "angle_deg": angle_deg,
        "color": color,
    })
}

/// The add command of a `symbol` glyph at `position` with the default angle and colour.
fn add_plain(symbol: &str, position: (f64, f64)) -> Value {
    json!({"op": "add_symbol", "symbol": symbol, "position": {"x": position.0, "y": position.1}})
}

/// The update command that replaces `object`'s angle and colour together.
fn update_symbol(object: &str, angle_deg: f64, color: Value) -> Value {
    json!({"op": "update_symbol", "object": object, "angle_deg": angle_deg, "color": color})
}

/// The add command of a line from `from` to `to`.
fn add_line(from: (f64, f64), to: (f64, f64)) -> Value {
    json!({
        "op": "add_graphic",
        "shape": "line",
        "points": [{"x": from.0, "y": from.1}, {"x": to.0, "y": to.1}],
    })
}

/// The transaction command that renames the document, used to show that a refusal is atomic.
fn rename(title: &str) -> Value {
    json!({"op": "rename", "title": title})
}

/// The transaction command that sets `object`'s graphic style to a solid stroke in `#1A2B3C`.
fn set_style(object: &str) -> Value {
    json!({
        "op": "set_graphic_style",
        "object": object,
        "style": {"color": "#1A2B3C", "dash": "solid", "fill": null},
    })
}

/// The transaction command that transforms the `selection` about the origin.
fn transform_command(selection: Value, transform: Value) -> Value {
    json!({
        "op": "transform_selection",
        "selection": selection,
        "pivot": {"x": 0, "y": 0},
        "transform": transform,
    })
}

/// A document with one `plus` symbol at `position`, turned `angle_deg`: `(document, symbol)`.
fn symbol_document(
    application: &App,
    position: (f64, f64),
    angle_deg: f64,
) -> TestResult<(String, String)> {
    let id = create(application)?;
    accept(
        application,
        &id,
        json!([add_symbol("plus", position, angle_deg, Value::Null)]),
    )?;
    let symbols = ids_of_kind(application, &id, "symbol")?;
    Ok((id, only(&symbols, "symbol")?.clone()))
}

/// Asserts that `reply` refuses with diagnostic `code` and, in its details, `reason`.
fn assert_refusal(reply: &Value, code: &str, reason: &str) {
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert_eq!(reply["diagnostics"][0]["code"], code, "{reply}");
    assert_eq!(
        reply["diagnostics"][0]["details"]["reason"], reason,
        "{reply}"
    );
}

/// The `render.scene` reply for document `id`, which must be ok and carry the scene layout model.
fn render_reply(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(application, "render.scene", json!({"document_id": id}))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(reply["model_id"], "chemifree-scene-10", "{reply}");
    Ok(reply)
}

/// The page cell at row-major `index` of a `pages` value.
fn cell(pages: &Value, index: usize) -> TestResult<&Value> {
    pages["cells"]
        .get(index)
        .ok_or_else(|| format!("the page grid has no cell {index}: {pages}").into())
}

/// The left edge, in pt, of the rectangle of the page cell at row-major `index`.
fn cell_left(pages: &Value, index: usize) -> TestResult<f64> {
    let left = cell(pages, index)?["rect_pt"]["x"]
        .as_f64()
        .ok_or("a page cell has no rectangle")?;
    Ok(left)
}

/// The `set_page_setup` command for a grid of `columns` by `rows` cells, each `width` by `height`
/// pt, from the origin, with 20 pt margins on every side.
fn page_grid(width: f64, height: f64, columns: u16, rows: u16) -> Value {
    json!({"op": "set_page_setup", "page_setup": {
        "preset": "custom",
        "size_pt": {"width": width, "height": height},
        "margins_pt": {"top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0},
        "origin_pt": {"x": 0.0, "y": 0.0},
        "columns": columns,
        "rows": rows,
    }})
}

/// The `not_laid_out` codes of a `render.scene` reply.
fn not_laid_out(reply: &Value) -> TestResult<Vec<String>> {
    let codes = reply["result"]["not_laid_out"]
        .as_array()
        .ok_or("the reply has no not_laid_out list")?;
    let mut found = Vec::new();
    for code in codes {
        found.push(
            code.as_str()
                .ok_or("a not_laid_out code is not text")?
                .to_owned(),
        );
    }
    Ok(found)
}

/// The SVG export reply of document `id` with the extra `parameters`, which must be ok.
fn svg_reply(application: &App, id: &str, extra: Value) -> TestResult<Value> {
    let mut parameters = json!({"format": "svg", "document_id": id});
    if let Some(fields) = extra.as_object() {
        for (key, value) in fields {
            parameters[key.as_str()] = value.clone();
        }
    }
    let reply = call(application, "document.export", parameters)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(reply["model_id"], "chemifree-svg-11", "{reply}");
    Ok(reply)
}

/// The SVG drawing of document `id`, which `document.export` must accept.
fn export_svg(application: &App, id: &str) -> TestResult<String> {
    let reply = svg_reply(application, id, json!({}))?;
    let content = reply["result"]["content"]
        .as_str()
        .ok_or("the SVG export has no content")?;
    Ok(content.to_owned())
}

/// The features that a reply's `loss_report` lists.
fn loss_features(reply: &Value) -> TestResult<Vec<String>> {
    let losses = reply["loss_report"]
        .as_array()
        .ok_or("the reply has no loss_report list")?;
    let mut features = Vec::new();
    for loss in losses {
        features.push(
            loss["feature"]
                .as_str()
                .ok_or("a loss has no feature")?
                .to_owned(),
        );
    }
    Ok(features)
}

/// The four numbers of the `viewBox` of an SVG drawing: x, y, width and height.
fn svg_view_box(content: &str) -> TestResult<[f64; 4]> {
    let (_, rest) = content
        .split_once("viewBox=\"")
        .ok_or("the SVG root has no viewBox")?;
    let (value, _) = rest.split_once('"').ok_or("the viewBox is not closed")?;
    let numbers = value
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<f64>, _>>()?;
    <[f64; 4]>::try_from(numbers)
        .map_err(|numbers| format!("a viewBox holds four numbers, not {numbers:?}").into())
}

/// One drawn primitive of a glyph, in page points: a stroked segment with butt caps, an unfilled
/// ring, or a filled dot.
#[derive(Clone, Copy, Debug)]
enum Mark {
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        width: f64,
    },
    Ring {
        cx: f64,
        cy: f64,
        r: f64,
        width: f64,
    },
    Dot {
        cx: f64,
        cy: f64,
        r: f64,
    },
}

impl Mark {
    /// Whether `self` and `other` are the same kind of mark with every number within `TOLERANCE`.
    fn close_to(self, other: Self) -> bool {
        let close = |a: f64, b: f64| (a - b).abs() <= TOLERANCE;
        match (self, other) {
            (
                Self::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    width,
                },
                Self::Line {
                    x1: u1,
                    y1: v1,
                    x2: u2,
                    y2: v2,
                    width: w,
                },
            ) => {
                close(x1, u1) && close(y1, v1) && close(x2, u2) && close(y2, v2) && close(width, w)
            }
            (
                Self::Ring { cx, cy, r, width },
                Self::Ring {
                    cx: u,
                    cy: v,
                    r: s,
                    width: w,
                },
            ) => close(cx, u) && close(cy, v) && close(r, s) && close(width, w),
            (Self::Dot { cx, cy, r }, Self::Dot { cx: u, cy: v, r: s }) => {
                close(cx, u) && close(cy, v) && close(r, s)
            }
            _ => false,
        }
    }
}

/// The marks of glyph `name` centred on `centre` and turned `degrees` clockwise on screen, in paint
/// order. The geometry is written out here from the glyph table, not read from the code under test:
/// a local point (x, y) lands at (x cos - y sin, x sin + y cos) about the centre, with +y down.
fn glyph_marks(name: &str, centre: (f64, f64), degrees: f64) -> TestResult<Vec<Mark>> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let at = |x: f64, y: f64| (centre.0 + x * cos - y * sin, centre.1 + x * sin + y * cos);
    let segment = |from: (f64, f64), to: (f64, f64), width: f64| {
        let (x1, y1) = at(from.0, from.1);
        let (x2, y2) = at(to.0, to.1);
        Mark::Line {
            x1,
            y1,
            x2,
            y2,
            width,
        }
    };
    let ring = |r: f64, width: f64| {
        let (cx, cy) = at(0.0, 0.0);
        Mark::Ring { cx, cy, r, width }
    };
    let dot = |x: f64, y: f64, r: f64| {
        let (cx, cy) = at(x, y);
        Mark::Dot { cx, cy, r }
    };
    let marks = match name {
        "plus" => vec![
            segment((-3.0, 0.0), (3.0, 0.0), 1.0),
            segment((0.0, -3.0), (0.0, 3.0), 1.0),
        ],
        "minus" => vec![segment((-3.0, 0.0), (3.0, 0.0), 1.0)],
        "circled_plus" => vec![
            ring(4.5, 0.8),
            segment((-2.5, 0.0), (2.5, 0.0), 0.8),
            segment((0.0, -2.5), (0.0, 2.5), 0.8),
        ],
        "circled_minus" => vec![ring(4.5, 0.8), segment((-2.5, 0.0), (2.5, 0.0), 0.8)],
        "radical" => vec![dot(0.0, 0.0, 1.4)],
        "lone_pair" => vec![dot(-2.4, 0.0, 1.4), dot(2.4, 0.0, 1.4)],
        "dagger" => vec![
            segment((0.0, -5.0), (0.0, 5.0), 1.0),
            segment((-2.5, -2.0), (2.5, -2.0), 1.0),
        ],
        other => return Err(format!("no geometry for the glyph {other}").into()),
    };
    Ok(marks)
}

/// The box that the ink of `marks` covers, as (min x, min y, max x, max y). A line grows by half its
/// width on every side, a ring by its radius and half its width, and a dot by its radius.
fn ink_box(marks: &[Mark]) -> (f64, f64, f64, f64) {
    let mut edges = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for mark in marks {
        let (left, top, right, bottom) = match *mark {
            Mark::Line {
                x1,
                y1,
                x2,
                y2,
                width,
            } => {
                let half = width / 2.0;
                (
                    x1.min(x2) - half,
                    y1.min(y2) - half,
                    x1.max(x2) + half,
                    y1.max(y2) + half,
                )
            }
            Mark::Ring { cx, cy, r, width } => {
                let reach = r + width / 2.0;
                (cx - reach, cy - reach, cx + reach, cy + reach)
            }
            Mark::Dot { cx, cy, r } => (cx - r, cy - r, cx + r, cy + r),
        };
        edges = (
            edges.0.min(left),
            edges.1.min(top),
            edges.2.max(right),
            edges.3.max(bottom),
        );
    }
    edges
}

/// Asserts that the SVG `view_box` holds the box `ink` (min x, min y, max x, max y) within tolerance.
fn assert_view_box_holds(view_box: [f64; 4], ink: (f64, f64, f64, f64), label: &str) -> TestResult {
    let [x, y, width, height] = view_box;
    let (left, top, right, bottom) = ink;
    if x > left + TOLERANCE
        || y > top + TOLERANCE
        || x + width < right - TOLERANCE
        || y + height < bottom - TOLERANCE
    {
        return Err(
            format!("{label}: the view box {view_box:?} does not hold the ink {ink:?}").into(),
        );
    }
    Ok(())
}

/// The value of attribute `name` in one SVG element line, such as `x1` in a `<line>`.
fn attribute(element: &str, name: &str) -> TestResult<f64> {
    let marker = format!(" {name}=\"");
    let (_, rest) = element
        .split_once(marker.as_str())
        .ok_or_else(|| format!("{element} has no {name}"))?;
    let (value, _) = rest.split_once('"').ok_or("an attribute is not closed")?;
    Ok(value.parse::<f64>()?)
}

/// The mark that one SVG element line draws: a line, a dot (a circle with a fill), or a ring.
fn parse_mark(element: &str) -> TestResult<Mark> {
    if element.starts_with("<line") {
        Ok(Mark::Line {
            x1: attribute(element, "x1")?,
            y1: attribute(element, "y1")?,
            x2: attribute(element, "x2")?,
            y2: attribute(element, "y2")?,
            width: attribute(element, "stroke-width")?,
        })
    } else if element.starts_with("<circle") && element.contains(" fill=") {
        Ok(Mark::Dot {
            cx: attribute(element, "cx")?,
            cy: attribute(element, "cy")?,
            r: attribute(element, "r")?,
        })
    } else if element.starts_with("<circle") {
        Ok(Mark::Ring {
            cx: attribute(element, "cx")?,
            cy: attribute(element, "cy")?,
            r: attribute(element, "r")?,
            width: attribute(element, "stroke-width")?,
        })
    } else {
        Err(format!("{element} is not a symbol mark").into())
    }
}

/// The marks that the element lines of one symbol group draw, in order.
fn parse_marks(elements: &[&str]) -> TestResult<Vec<Mark>> {
    let mut marks = Vec::new();
    for element in elements {
        marks.push(parse_mark(element)?);
    }
    Ok(marks)
}

/// One symbol's `<g>` element in an SVG drawing: its opening tag and the element lines inside it.
struct SymbolBlock<'a> {
    header: &'a str,
    elements: Vec<&'a str>,
}

/// The symbol groups of `svg`, in document order. A symbol group opens with a butt-capped stroke
/// group and closes at the next `</g>`.
fn symbol_blocks(svg: &str) -> Vec<SymbolBlock<'_>> {
    let mut blocks = Vec::new();
    let mut open: Option<SymbolBlock<'_>> = None;
    for line in svg.lines() {
        if line.starts_with(SYMBOL_GROUP_START) && line.ends_with(SYMBOL_GROUP_END) {
            open = Some(SymbolBlock {
                header: line,
                elements: Vec::new(),
            });
        } else if line == "</g>" {
            blocks.extend(open.take());
        } else if let Some(block) = open.as_mut() {
            block.elements.push(line);
        }
    }
    blocks
}

/// Asserts that `actual` and `expected` draw the same marks in the same order within tolerance.
fn assert_marks_close(actual: &[Mark], expected: &[Mark], label: &str) -> TestResult {
    if actual.len() != expected.len() {
        return Err(format!(
            "{label}: expected {} marks, found {}: {actual:?}",
            expected.len(),
            actual.len()
        )
        .into());
    }
    for (found, wanted) in actual.iter().zip(expected) {
        if !found.close_to(*wanted) {
            return Err(format!("{label}: {found:?} should be {wanted:?}").into());
        }
    }
    Ok(())
}

/// The marks of a symbol layout in a `render.scene` reply: its `marks` list, read from JSON.
fn layout_marks(object: &Value) -> TestResult<Vec<Mark>> {
    let marks = object["marks"]
        .as_array()
        .ok_or("a symbol layout has no marks")?;
    let mut found = Vec::new();
    for mark in marks {
        let number = |key: &str| {
            mark[key]
                .as_f64()
                .ok_or_else(|| format!("a symbol mark has no {key}: {mark}"))
        };
        found.push(match mark["shape"].as_str() {
            Some("line") => Mark::Line {
                x1: number("x1")?,
                y1: number("y1")?,
                x2: number("x2")?,
                y2: number("y2")?,
                width: number("width")?,
            },
            Some("circle") => Mark::Ring {
                cx: number("cx")?,
                cy: number("cy")?,
                r: number("r")?,
                width: number("width")?,
            },
            Some("dot") => Mark::Dot {
                cx: number("cx")?,
                cy: number("cy")?,
                r: number("r")?,
            },
            other => return Err(format!("unknown symbol mark shape {other:?}").into()),
        });
    }
    Ok(found)
}

/// The commands of a small molecule, a carbon bonded to an oxygen, followed by `extra`.
fn molecule_then(extra: Vec<Value>) -> Value {
    let mut commands = vec![
        json!({"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}}),
        json!({"op": "add_atom", "element": "O", "position": {"x": 15, "y": 0}}),
        json!({"op": "add_bond", "begin": "$0", "end": "$1", "order": "single"}),
    ];
    commands.extend(extra);
    Value::Array(commands)
}

/// The export parameters of `format` for the molecule in document `id`.
fn export_parameters(format: &str, id: &str) -> Value {
    match format {
        "mol" | "sdf" => json!({"format": format, "records": [{"document_id": id}]}),
        "smiles" => json!({"format": "smiles", "style": "recorded", "document_id": id}),
        other => json!({"format": other, "document_id": id}),
    }
}

/// The loss path that a format reports for the scene object `symbol`: the record path for MOL and
/// SDF, the document path for the others.
fn source_path(format: &str, symbol: &str) -> String {
    match format {
        "mol" | "sdf" => format!("records[1].scene.objects[{symbol}]"),
        _ => format!("document.scene.objects[{symbol}]"),
    }
}

/// Runs a `document.export`, and repeats it with the loss digest of its refusal when that refusal
/// asks the caller to accept the losses it reports.
fn export_accepting_losses(application: &App, parameters: Value) -> TestResult<Value> {
    let first = call(application, "document.export", parameters.clone())?;
    if first["diagnostics"][0]["code"] != "loss_consent_required" {
        return Ok(first);
    }
    let mut accepted = parameters;
    accepted["accepted_losses"] = first["diagnostics"][0]["details"]["loss_digest"].clone();
    call(application, "document.export", accepted)
}

/// Copies the objects `ids` of document `id` through the scene clipboard, which must succeed, and
/// returns the copy's `result`.
fn copy_scene(application: &App, id: &str, ids: &[&str]) -> TestResult<Value> {
    let reply = call(
        application,
        "document.clipboard_scene_copy",
        json!({"document_id": id, "selection": {"objects": ids}}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply["result"].clone())
}

/// The clipboard payload of a copy, parsed from the text that it carries.
fn payload_of(copy: &Value) -> TestResult<Value> {
    let text = copy["payload"]
        .as_str()
        .ok_or("the copy has no payload text")?;
    Ok(serde_json::from_str(text)?)
}

/// The object `id` of a clipboard payload.
fn payload_object(payload: &Value, id: &str) -> TestResult<Value> {
    let objects = payload["objects"]
        .as_array()
        .ok_or("the payload has no objects")?;
    objects
        .iter()
        .find(|object| object["id"] == id)
        .cloned()
        .ok_or_else(|| format!("the payload has no object {id}").into())
}

/// Whether the JSON object `value` has `key`, even when the key's value is null.
fn has_key(value: &Value, key: &str) -> bool {
    value
        .as_object()
        .is_some_and(|fields| fields.contains_key(key))
}

/// The fields of the object `id` in a clipboard payload, so that a test can change one of them.
fn payload_object_fields<'a>(
    payload: &'a mut Value,
    id: &str,
) -> TestResult<&'a mut Map<String, Value>> {
    let objects = payload["objects"]
        .as_array_mut()
        .ok_or("the payload has no objects")?;
    let object = objects
        .iter_mut()
        .find(|object| object["id"] == id)
        .ok_or_else(|| format!("the payload has no object {id}"))?;
    object
        .as_object_mut()
        .ok_or("a payload object is not a JSON object".into())
}

/// A copy of `payload` whose object `id` has `key` set to `value`.
fn with_field(payload: &Value, id: &str, key: &str, value: Value) -> TestResult<Value> {
    let mut changed = payload.clone();
    payload_object_fields(&mut changed, id)?.insert(key.to_owned(), value);
    Ok(changed)
}

/// A copy of `payload` without `key` on its object `id`.
fn without_field(payload: &Value, id: &str, key: &str) -> TestResult<Value> {
    let mut changed = payload.clone();
    payload_object_fields(&mut changed, id)?.remove(key);
    Ok(changed)
}

/// A copy of `payload` at clipboard version `version`.
fn with_version(payload: &Value, version: u64) -> Value {
    let mut changed = payload.clone();
    changed["version"] = json!(version);
    changed
}

/// Pastes the clipboard `payload` into document `id` at its current revision, shifted by `offset`.
fn paste(application: &App, id: &str, payload: &Value, offset: (f64, f64)) -> TestResult<Value> {
    let expected_revision = revision(application, id)?;
    call(
        application,
        "document.clipboard_scene_paste",
        json!({
            "document_id": id,
            "expected_revision": expected_revision,
            "payload": payload.to_string(),
            "offset": {"x": offset.0, "y": offset.1},
        }),
    )
}

/// The bytes of the `format` export of document `id`, which must report `model` as its model id
/// and start with `signature`.
fn picture(
    application: &App,
    id: &str,
    format: &str,
    signature: &[u8],
    model: &str,
) -> TestResult<Vec<u8>> {
    let reply = call(
        application,
        "document.export",
        json!({"format": format, "document_id": id}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{format}: {reply}");
    assert_eq!(reply["model_id"], model, "{format}: {reply}");
    let text = reply["result"]["content"]
        .as_str()
        .ok_or("the export has no content")?;
    let bytes = transport_base64::decode(text)
        .map_err(|error| format!("the content is not base64: {error:?}"))?;
    assert!(
        bytes.starts_with(signature),
        "{format}: {} bytes do not start with the format's signature",
        bytes.len()
    );
    Ok(bytes)
}

#[test]
fn add_symbol_creates_each_glyph_with_its_exact_record() -> TestResult {
    for (name, _) in SYMBOL_KINDS {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = create(&application)?;
        let before = all_ids(&document_snapshot(&application, &id)?)?;
        accept(
            &application,
            &id,
            json!([{"op": "add_symbol", "symbol": name, "position": {"x": 10, "y": 20}}]),
        )?;
        let symbols = ids_of_kind(&application, &id, "symbol")?;
        let symbol = only(&symbols, "symbol")?;
        assert!(
            !before.contains(symbol),
            "{name} takes an id that no object had: {symbol}"
        );
        assert!(is_fresh_id(symbol), "{name} takes an s<n> id: {symbol}");
        let object = scene_object(&application, &id, symbol)?;
        let mut keys: Vec<&str> = object
            .as_object()
            .ok_or("a symbol is not a JSON object")?
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "angle_deg",
                "color",
                "id",
                "kind",
                "parent",
                "position",
                "symbol"
            ],
            "{name}: the snapshot record has exactly these keys: {object}"
        );
        assert_eq!(object["kind"], "symbol", "{name}");
        assert_eq!(object["symbol"], name, "{name}");
        assert_eq!(object["parent"], Value::Null, "{name}: a page root");
        assert_eq!(object["position"], json!({"x": 10.0, "y": 20.0}), "{name}");
        assert_eq!(object["angle_deg"], json!(0.0), "{name}: the default angle");
        assert_eq!(object["color"], Value::Null, "{name}: the default colour");
    }
    Ok(())
}

#[test]
fn add_symbol_takes_a_page_root_a_parent_a_selection_and_undoes_and_replays() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_line((0.0, 0.0), (10.0, 0.0)),
            add_line((0.0, 5.0), (10.0, 5.0))
        ]),
    )?;
    let lines = ids_of_kind(&application, &id, "graphic")?;
    accept(
        &application,
        &id,
        json!([{"op": "group", "objects": lines}]),
    )?;
    let groups = ids_of_kind(&application, &id, "group")?;
    let group = only(&groups, "group")?.clone();

    // With the group selected and no parent, the symbol is a page root, and `$0` names it in the
    // selection after the transaction.
    let current = revision(&application, &id)?;
    let request = json!({
        "document_id": id,
        "expected_revision": current,
        "commands": [add_plain("plus", (30.0, 30.0))],
        "selection_before": {"objects": [group], "atoms": [], "bonds": []},
        "selection_after": {"objects": ["$0"], "atoms": [], "bonds": []},
    });
    let added = send(
        &application,
        "symbol-page-root",
        "document.transaction",
        request.clone(),
    )?;
    assert_eq!(added["outcome"], "ok", "{added}");
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let symbol = only(&symbols, "symbol")?.clone();
    assert_eq!(
        added["result"]["document"]["selection"],
        json!({"objects": [symbol], "atoms": [], "bonds": []}),
        "$0 names the new symbol in the selection after: {added}"
    );
    let snapshot = document_snapshot(&application, &id)?;
    assert_eq!(
        find_object(&snapshot, &symbol)?["parent"],
        Value::Null,
        "without a parent the symbol is a page root"
    );
    let roots = snapshot["document"]["scene"]["roots"]
        .as_array()
        .ok_or("the scene has no roots")?;
    assert!(
        roots.contains(&json!(symbol)),
        "the symbol is among the page roots: {snapshot}"
    );
    let group_children = find_object(&snapshot, &group)?["children"].clone();
    assert!(
        !group_children
            .as_array()
            .is_some_and(|children| children.contains(&json!(symbol))),
        "the selected group does not take the symbol: {group_children}"
    );

    // The same request id replays the stored reply, and adds nothing.
    let replay = send(
        &application,
        "symbol-page-root",
        "document.transaction",
        request,
    )?;
    assert_eq!(replay, added, "a repeated request id replays its reply");
    assert_eq!(
        ids_of_kind(&application, &id, "symbol")?.len(),
        1,
        "a replay adds no second symbol"
    );

    // A symbol with a parent and an index joins that group at the index.
    let nested = accept(
        &application,
        &id,
        json!([{"op": "add_symbol", "symbol": "minus", "position": {"x": 40, "y": 40}, "parent": group, "index": 0}]),
    )?;
    assert_eq!(nested["outcome"], "ok", "{nested}");
    let all_symbols = ids_of_kind(&application, &id, "symbol")?;
    let nested_id = all_symbols
        .iter()
        .find(|candidate| **candidate != symbol)
        .cloned()
        .ok_or("the nested symbol is missing")?;
    let snapshot = document_snapshot(&application, &id)?;
    let children = find_object(&snapshot, &group)?["children"].clone();
    assert_eq!(
        children.as_array().and_then(|list| list.first()),
        Some(&json!(nested_id)),
        "the index puts the nested symbol first in its group: {children}"
    );
    assert_eq!(
        find_object(&snapshot, &nested_id)?["parent"],
        json!(group),
        "the nested symbol's parent is the group"
    );

    // One undo removes only the nested symbol.
    let current = revision(&application, &id)?;
    let undone = history(&application, "history.undo", &id, current)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    assert_eq!(
        ids_of_kind(&application, &id, "symbol")?,
        [symbol],
        "one undo step removes the nested add and nothing else"
    );
    Ok(())
}

#[test]
fn add_symbol_normalises_the_angle_on_input() -> TestResult {
    let rows: [(f64, f64); 6] = [
        (-90.0, 270.0),
        (720.5, 0.5),
        (360.0, 0.0),
        (-0.0, 0.0),
        (-1e-300, 0.0),
        (30.0, 30.0),
    ];
    for (input, expected) in rows {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = create(&application)?;
        accept(
            &application,
            &id,
            json!([add_symbol("plus", (0.0, 0.0), input, Value::Null)]),
        )?;
        let symbols = ids_of_kind(&application, &id, "symbol")?;
        let symbol = only(&symbols, "symbol")?;
        let object = scene_object(&application, &id, symbol)?;
        let angle = angle_of(&object)?;
        assert_eq!(
            angle.to_bits(),
            expected.to_bits(),
            "an input of {input} is stored as {expected}, with no negative zero: {object}"
        );
    }
    Ok(())
}

#[test]
fn update_symbol_replaces_angle_and_colour_together_and_undoes_bit_exactly() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = symbol_document(&application, (10.0, 20.0), 0.0)?;

    accept(
        &application,
        &id,
        json!([update_symbol(&symbol, 0.1, json!("#FF0000"))]),
    )?;
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(angle_of(&object)?.to_bits(), 0.1f64.to_bits(), "{object}");
    assert_eq!(object["color"], "#FF0000", "{object}");
    assert_eq!(object["symbol"], "plus", "the glyph is kept: {object}");
    assert_eq!(position_of(&object)?, (10.0, 20.0), "the centre is kept");

    // Both fields are replaced: a null colour is stored, not merged with the old one.
    accept(
        &application,
        &id,
        json!([update_symbol(&symbol, 45.0, Value::Null)]),
    )?;
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(angle_of(&object)?, 45.0, "{object}");
    assert_eq!(
        object["color"],
        Value::Null,
        "the colour is replaced: {object}"
    );

    let current = revision(&application, &id)?;
    let undone = history(&application, "history.undo", &id, current)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(angle_of(&object)?.to_bits(), 0.1f64.to_bits(), "{object}");
    assert_eq!(object["color"], "#FF0000", "{object}");

    let current = revision(&application, &id)?;
    let undone = history(&application, "history.undo", &id, current)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(angle_of(&object)?.to_bits(), 0.0f64.to_bits(), "{object}");
    assert_eq!(object["color"], Value::Null, "{object}");

    let current = revision(&application, &id)?;
    let redone = history(&application, "history.redo", &id, current)?;
    assert_eq!(redone["outcome"], "ok", "{redone}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(angle_of(&object)?.to_bits(), 0.1f64.to_bits(), "{object}");
    assert_eq!(object["color"], "#FF0000", "{object}");
    Ok(())
}

#[test]
fn identical_updates_are_no_ops_and_keep_the_redo_branch() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = symbol_document(&application, (10.0, 20.0), 0.0)?;
    accept(
        &application,
        &id,
        json!([update_symbol(&symbol, 30.0, Value::Null)]),
    )?;
    let current = revision(&application, &id)?;
    let undone = history(&application, "history.undo", &id, current)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");

    // The stored angle is 0, so 360 is the same state once normalised: the update changes nothing.
    let before = application.document(&id)?;
    let current = revision(&application, &id)?;
    for (angle, label) in [(360.0, "360 on a stored 0"), (0.0, "0 on a stored 0")] {
        let reply = edit(
            &application,
            &id,
            json!([update_symbol(&symbol, angle, Value::Null)]),
        )?;
        assert_eq!(reply["outcome"], "ok", "{label}: {reply}");
        assert_eq!(
            revision(&application, &id)?,
            current,
            "{label} keeps the revision"
        );
        assert_eq!(
            application.document(&id)?,
            before,
            "{label} keeps the document, history and session"
        );
    }

    // The redo branch survives the no-op updates.
    let redone = history(&application, "history.redo", &id, current)?;
    assert_eq!(redone["outcome"], "ok", "{redone}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(
        angle_of(&object)?,
        30.0,
        "redo restores the undone angle: {object}"
    );
    Ok(())
}

#[test]
fn symbol_refusals_roll_back_the_whole_transaction() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([add_line((0.0, 0.0), (10.0, 0.0))]),
    )?;
    accept(
        &application,
        &id,
        json!([add_symbol("plus", (50.0, 50.0), 0.0, Value::Null)]),
    )?;
    let lines = ids_of_kind(&application, &id, "graphic")?;
    let line = only(&lines, "graphic")?.clone();
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let symbol = only(&symbols, "symbol")?.clone();

    // Each row is a command that must be refused, with its code and reason (none for a request
    // that does not parse). The rename before it must be rolled back.
    let cases: Vec<(&str, Value, &str, Option<&str>)> = vec![
        (
            "a colour with six digits in lower case",
            add_symbol("plus", (0.0, 0.0), 0.0, json!("#abcdef")),
            "invalid_command",
            Some("symbol_invalid"),
        ),
        (
            "a colour with eight digits",
            add_symbol("plus", (0.0, 0.0), 0.0, json!("#AABBCCDD")),
            "invalid_command",
            Some("symbol_invalid"),
        ),
        (
            "a colour name",
            add_symbol("plus", (0.0, 0.0), 0.0, json!("black")),
            "invalid_command",
            Some("symbol_invalid"),
        ),
        (
            "a three-digit colour",
            add_symbol("plus", (0.0, 0.0), 0.0, json!("#ABC")),
            "invalid_command",
            Some("symbol_invalid"),
        ),
        (
            "an update to a lower-case colour",
            update_symbol(&symbol, 0.0, json!("#abcdef")),
            "invalid_command",
            Some("symbol_invalid"),
        ),
        (
            "an unknown glyph",
            json!({"op": "add_symbol", "symbol": "arrow", "position": {"x": 0, "y": 0}}),
            "invalid_request",
            None,
        ),
        (
            "an add without its glyph",
            json!({"op": "add_symbol", "position": {"x": 0, "y": 0}}),
            "invalid_request",
            None,
        ),
        (
            "an add without its position",
            json!({"op": "add_symbol", "symbol": "plus"}),
            "invalid_request",
            None,
        ),
        (
            "an add with an extra key",
            json!({"op": "add_symbol", "symbol": "plus", "position": {"x": 0, "y": 0}, "shape": "line"}),
            "invalid_request",
            None,
        ),
        (
            "an update with the glyph as an extra key",
            json!({"op": "update_symbol", "object": symbol, "angle_deg": 0, "color": null, "symbol": "minus"}),
            "invalid_request",
            None,
        ),
        (
            "an update without its colour key",
            json!({"op": "update_symbol", "object": symbol, "angle_deg": 0}),
            "invalid_request",
            None,
        ),
        (
            "an update of a graphic",
            update_symbol(&line, 0.0, Value::Null),
            "invalid_command",
            Some("object_kind_mismatch"),
        ),
        (
            "a graphic style on a symbol",
            set_style(&symbol),
            "invalid_command",
            Some("object_kind_mismatch"),
        ),
        (
            "an update of an unknown object",
            update_symbol("s999", 0.0, Value::Null),
            "invalid_command",
            Some("object_unknown"),
        ),
    ];
    let before = application.document(&id)?;
    for (label, command, code, reason) in cases {
        let reply = edit(&application, &id, json!([rename("rollback"), command]))?;
        assert_eq!(reply["outcome"], "error", "{label}: {reply}");
        assert_eq!(reply["diagnostics"][0]["code"], code, "{label}: {reply}");
        if let Some(reason) = reason {
            assert_refusal(&reply, code, reason);
            assert_eq!(
                reply["diagnostics"][0]["details"]["command_index"], 1,
                "{label}: the refused command is the second one: {reply}"
            );
        }
        assert_eq!(
            application.document(&id)?,
            before,
            "{label}: a refused transaction changes nothing"
        );
    }
    Ok(())
}

#[test]
fn a_symbol_beyond_the_coordinate_bound_is_refused_like_a_graphic() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    let graphic = edit(
        &application,
        &id,
        json!([add_line((100001.0, 0.0), (0.0, 0.0))]),
    )?;
    let symbol = edit(
        &application,
        &id,
        json!([add_plain("plus", (100001.0, 0.0))]),
    )?;
    assert_eq!(graphic["outcome"], "error", "{graphic}");
    assert_eq!(symbol["outcome"], "error", "{symbol}");
    assert_eq!(
        symbol["diagnostics"][0]["code"], graphic["diagnostics"][0]["code"],
        "a symbol at 100001 is refused with the code a graphic gets: {symbol} / {graphic}"
    );
    assert_eq!(
        symbol["diagnostics"][0]["details"], graphic["diagnostics"][0]["details"],
        "and with the same details"
    );

    let edge = accept(
        &application,
        &id,
        json!([add_plain("plus", (100000.0, -100000.0))]),
    )?;
    assert_eq!(
        edge["outcome"], "ok",
        "the bound itself is accepted: {edge}"
    );
    Ok(())
}

#[test]
fn non_finite_angles_are_refused_in_the_domain() -> TestResult {
    let origin = Point::new(0.0, 0.0).map_err(|error| format!("{error:?}"))?;
    for (name, kind) in SYMBOL_KINDS {
        for angle in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let refusal = Symbol::new(kind, origin, angle, None).err();
            assert_eq!(
                refusal,
                Some(EditError::SymbolInvalid),
                "{name} at {angle} is refused"
            );
            let code = refusal
                .as_ref()
                .and_then(EditError::scene_error)
                .map(SceneError::code);
            assert_eq!(
                code,
                Some("symbol_invalid"),
                "{name} at {angle} reports the scene code symbol_invalid"
            );
        }
    }

    let turned =
        Symbol::new(SymbolKind::Plus, origin, 360.0, None).map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        turned.angle_deg.to_bits(),
        0.0f64.to_bits(),
        "360 is stored as positive zero"
    );
    let stored = Symbol {
        symbol: SymbolKind::Plus,
        position: origin,
        angle_deg: 360.0,
        color: None,
    };
    assert_eq!(
        stored.validate(),
        Err(EditError::SymbolInvalid),
        "a stored angle of 360 is refused, not normalised"
    );
    let negative_zero = Symbol {
        symbol: SymbolKind::Plus,
        position: origin,
        angle_deg: -0.0,
        color: None,
    };
    assert_eq!(
        negative_zero.validate(),
        Err(EditError::SymbolInvalid),
        "a stored negative zero is refused"
    );
    assert_eq!(
        Symbol::new(SymbolKind::Dagger, origin, 0.0, Some("#abcdef".to_owned())).err(),
        Some(EditError::SymbolInvalid),
        "a colour that is not canonical is refused"
    );
    Ok(())
}

#[test]
fn transforms_turn_and_mirror_symbols_about_the_pivot() -> TestResult {
    // A quarter turn is exact: (10, 20) about the origin goes to (-20, 10), and its angle to 90.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = symbol_document(&application, (10.0, 20.0), 0.0)?;
    let turned = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [symbol]}),
            json!({"type": "rotate", "degrees": 90})
        )]),
    )?;
    assert_eq!(turned["outcome"], "ok", "{turned}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(angle_of(&object)?, 90.0, "a quarter turn adds 90: {object}");
    assert_eq!(position_of(&object)?, (-20.0, 10.0), "the centre turns too");

    // A free angle is accepted: the angle is 37, and the centre follows the rotation matrix.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = symbol_document(&application, (10.0, 20.0), 0.0)?;
    let rotated = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [symbol]}),
            json!({"type": "rotate", "degrees": 37})
        )]),
    )?;
    assert_eq!(rotated["outcome"], "ok", "rotate 37 is accepted: {rotated}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(angle_of(&object)?, 37.0, "a turn of 37 stores 37: {object}");
    let (sin, cos) = 37f64.to_radians().sin_cos();
    let (x, y) = position_of(&object)?;
    assert!(
        (x - (10.0 * cos - 20.0 * sin)).abs() < 1e-9
            && (y - (10.0 * sin + 20.0 * cos)).abs() < 1e-9,
        "the centre moves by the clockwise rotation of 37 degrees: {object}"
    );

    // A whole turn keeps the angle bit for bit, and the centre does not move.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = symbol_document(&application, (10.0, 20.0), 0.1)?;
    let whole = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [symbol]}),
            json!({"type": "rotate", "degrees": 360})
        )]),
    )?;
    assert_eq!(whole["outcome"], "ok", "{whole}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(
        angle_of(&object)?.to_bits(),
        0.1f64.to_bits(),
        "a turn of 360 leaves 0.1 bit for bit: {object}"
    );
    assert_eq!(position_of(&object)?, (10.0, 20.0), "{object}");

    // Mirrors: across a horizontal axis a becomes 180 - a, across a vertical axis it becomes -a.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = symbol_document(&application, (10.0, 20.0), 30.0)?;
    let horizontal = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [symbol]}),
            json!({"type": "reflect_horizontal"})
        )]),
    )?;
    assert_eq!(horizontal["outcome"], "ok", "{horizontal}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(
        angle_of(&object)?,
        150.0,
        "reflect_horizontal of 30 is 150: {object}"
    );
    assert_eq!(
        position_of(&object)?,
        (10.0, -20.0),
        "the centre mirrors too"
    );

    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = symbol_document(&application, (10.0, 20.0), 30.0)?;
    let vertical = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [symbol]}),
            json!({"type": "reflect_vertical"})
        )]),
    )?;
    assert_eq!(vertical["outcome"], "ok", "{vertical}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(
        angle_of(&object)?,
        330.0,
        "reflect_vertical of 30 is 330: {object}"
    );
    assert_eq!(position_of(&object)?, (-10.0, 20.0), "{object}");

    // The plan lists every symbol in scope, including one that the pivot holds still.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_symbol("plus", (0.0, 0.0), 0.0, Value::Null),
            add_symbol("minus", (10.0, 20.0), 0.0, Value::Null)
        ]),
    )?;
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let [stationary, moved] = symbols.as_slice() else {
        return Err("expected two symbols".into());
    };
    let plan = call(
        &application,
        "document.transform_plan",
        json!({
            "document_id": id,
            "selection": {"objects": [stationary, moved]},
            "pivot": {"x": 0, "y": 0},
            "transform": {"type": "rotate", "degrees": 90},
        }),
    )?;
    assert_eq!(plan["outcome"], "ok", "{plan}");
    let planned = plan["result"]["symbols"]
        .as_array()
        .ok_or("the plan has no symbols list")?;
    assert_eq!(planned.len(), 2, "both symbols are planned: {plan}");
    let entry = |object: &str| -> TestResult<Value> {
        planned
            .iter()
            .find(|candidate| candidate["object"] == object)
            .cloned()
            .ok_or_else(|| format!("the plan has no symbol {object}").into())
    };
    let stationary_entry = entry(stationary.as_str())?;
    assert_eq!(
        stationary_entry["before"]["position"],
        json!({"x": 0.0, "y": 0.0}),
        "{stationary_entry}"
    );
    assert_eq!(
        stationary_entry["after"]["position"],
        json!({"x": 0.0, "y": 0.0}),
        "a symbol at the pivot is listed and stays put: {stationary_entry}"
    );
    assert_eq!(
        stationary_entry["after"]["angle_deg"], 90.0,
        "{stationary_entry}"
    );
    let moved_entry = entry(moved.as_str())?;
    assert_eq!(
        moved_entry["after"]["position"],
        json!({"x": -20.0, "y": 10.0}),
        "{moved_entry}"
    );
    assert_eq!(moved_entry["before"]["angle_deg"], 0.0, "{moved_entry}");
    Ok(())
}

#[test]
fn moves_and_arrangement_translate_symbols_once() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}},
            add_plain("plus", (10.0, 20.0)),
            add_plain("minus", (30.0, 40.0)),
        ]),
    )?;
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let [first, second] = symbols.as_slice() else {
        return Err("expected two symbols".into());
    };

    accept(
        &application,
        &id,
        json!([{"op": "move_objects", "objects": [first], "delta": {"x": 5, "y": -5}}]),
    )?;
    assert_eq!(
        position_of(&scene_object(&application, &id, first)?)?,
        (15.0, 15.0),
        "move_objects translates a symbol by its delta"
    );
    assert_eq!(
        position_of(&scene_object(&application, &id, second)?)?,
        (30.0, 40.0),
        "a symbol outside the move keeps its centre"
    );

    accept(
        &application,
        &id,
        json!([{
            "op": "move_selection",
            "selection": {"objects": [second], "atoms": ["a1"], "bonds": []},
            "instance": "s1",
            "delta": {"x": 2, "y": 3},
        }]),
    )?;
    assert_eq!(
        position_of(&scene_object(&application, &id, second)?)?,
        (32.0, 43.0),
        "a symbol in a union move is translated once, not once per listing"
    );
    let snapshot = document_snapshot(&application, &id)?;
    let positions = snapshot["document"]["scene"]["instances"][0]["positions"]
        .as_array()
        .ok_or("the instance has no positions")?;
    let carbon = positions
        .iter()
        .find(|position| position["atom"] == "a1")
        .ok_or("the atom a1 has no position")?;
    assert_eq!(
        (carbon["x"].as_f64(), carbon["y"].as_f64()),
        (Some(2.0), Some(3.0)),
        "the atom in the same union moves once too"
    );

    // align_left moves each unit's left edge to the leftmost one; a symbol's edge is its centre.
    accept(
        &application,
        &id,
        json!([{"op": "arrange_objects", "objects": [first, second], "mode": "align_left"}]),
    )?;
    assert_eq!(
        position_of(&scene_object(&application, &id, first)?)?,
        (15.0, 15.0),
        "the leftmost symbol stays"
    );
    assert_eq!(
        position_of(&scene_object(&application, &id, second)?)?,
        (15.0, 43.0),
        "align_left moves the other symbol's centre to the same x"
    );
    Ok(())
}

#[test]
fn moves_beyond_the_coordinate_bound_refuse_atomically() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = symbol_document(&application, (99999.0, 0.0), 0.0)?;
    accept(
        &application,
        &id,
        json!([{"op": "move_objects", "objects": [symbol], "delta": {"x": 1, "y": 0}}]),
    )?;
    assert_eq!(
        position_of(&scene_object(&application, &id, &symbol)?)?,
        (100000.0, 0.0),
        "a move to exactly the bound is accepted"
    );

    let before = application.document(&id)?;
    let refused_move = edit(
        &application,
        &id,
        json!([rename("rollback"), {"op": "move_objects", "objects": [symbol], "delta": {"x": 1, "y": 0}}]),
    )?;
    assert_eq!(refused_move["outcome"], "error", "{refused_move}");
    assert_eq!(
        refused_move["diagnostics"][0]["code"], "invalid_command",
        "{refused_move}"
    );
    assert_eq!(
        refused_move["diagnostics"][0]["details"]["command_index"], 1,
        "{refused_move}"
    );
    assert_eq!(
        application.document(&id)?,
        before,
        "a move past the bound changes nothing"
    );

    let refused_selection = edit(
        &application,
        &id,
        json!([rename("rollback"), {"op": "move_selection", "selection": {"objects": [symbol]}, "delta": {"x": 1, "y": 0}}]),
    )?;
    assert_eq!(refused_selection["outcome"], "error", "{refused_selection}");
    assert_eq!(
        refused_selection["diagnostics"][0]["details"]["command_index"], 1,
        "{refused_selection}"
    );
    assert_eq!(
        application.document(&id)?,
        before,
        "a selection move past the bound changes nothing"
    );
    Ok(())
}

#[test]
fn selection_tree_and_references_treat_symbols_as_objects() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_line((0.0, 0.0), (10.0, 0.0)),
            add_plain("plus", (50.0, 50.0))
        ]),
    )?;
    let lines = ids_of_kind(&application, &id, "graphic")?;
    let line = only(&lines, "graphic")?.clone();
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let symbol = only(&symbols, "symbol")?.clone();

    // The scope lists a symbol among the objects and nothing else.
    let scope = call(
        &application,
        "document.selection_scope",
        json!({"document_id": id, "selection": {"objects": [symbol]}}),
    )?;
    assert_eq!(scope["outcome"], "ok", "{scope}");
    assert_eq!(
        scope["result"]["effective"],
        json!({"objects": [symbol], "graphics": [], "positions": []}),
        "a symbol is in objects only: {scope}"
    );

    accept(
        &application,
        &id,
        json!([{"op": "group", "objects": [line, symbol]}]),
    )?;
    let groups = ids_of_kind(&application, &id, "group")?;
    let group = only(&groups, "group")?.clone();
    let snapshot = document_snapshot(&application, &id)?;
    assert_eq!(
        find_object(&snapshot, &symbol)?["parent"],
        json!(group),
        "grouping makes the group the symbol's parent"
    );
    accept(
        &application,
        &id,
        json!([{"op": "ungroup", "group": group}]),
    )?;
    let snapshot = document_snapshot(&application, &id)?;
    assert_eq!(
        find_object(&snapshot, &symbol)?["parent"],
        Value::Null,
        "ungrouping returns the symbol to the page"
    );

    accept(
        &application,
        &id,
        json!([{"op": "reorder", "object": symbol, "index": 0}]),
    )?;
    let snapshot = document_snapshot(&application, &id)?;
    let roots = snapshot["document"]["scene"]["roots"]
        .as_array()
        .ok_or("the scene has no roots")?;
    assert_eq!(
        roots.first(),
        Some(&json!(symbol)),
        "reorder moves the symbol among its siblings: {snapshot}"
    );

    // A surviving reference keeps the symbol: deleting it is refused until the reference goes.
    accept(
        &application,
        &id,
        json!([{"op": "add_reference", "source": line, "target": {"kind": "object", "id": symbol}}]),
    )?;
    let blocked = edit(
        &application,
        &id,
        json!([{"op": "delete_objects", "objects": [symbol], "mode": "object_only"}]),
    )?;
    assert_refusal(&blocked, "invalid_command", "reference_in_use");
    accept(
        &application,
        &id,
        json!([{"op": "remove_reference", "source": line, "target": {"kind": "object", "id": symbol}}]),
    )?;
    accept(
        &application,
        &id,
        json!([{"op": "delete_objects", "objects": [symbol], "mode": "object_only"}]),
    )?;
    assert!(
        ids_of_kind(&application, &id, "symbol")?.is_empty(),
        "a deleted symbol is gone from the scene"
    );
    Ok(())
}

#[test]
fn svg_draws_each_glyph_as_its_geometry_says() -> TestResult {
    for (name, _) in SYMBOL_KINDS {
        for angle in ANGLES {
            for colour in COLOURS {
                let directory = tempfile::tempdir()?;
                let application = app(directory.path());
                let id = create(&application)?;
                let colour_value = colour.map_or(Value::Null, Value::from);
                accept(
                    &application,
                    &id,
                    json!([add_symbol(name, (50.0, 50.0), angle, colour_value)]),
                )?;
                let drawing = export_svg(&application, &id)?;
                let blocks = symbol_blocks(&drawing);
                let label = format!("{name} at {angle} in {colour:?}");
                let [block] = blocks.as_slice() else {
                    return Err(format!(
                        "{label}: expected one symbol group, found {}",
                        blocks.len()
                    )
                    .into());
                };
                let paint = colour.unwrap_or("#000000");
                assert_eq!(
                    block.header,
                    format!(r#"<g fill="none" stroke="{paint}" stroke-linecap="butt">"#),
                    "{label}: the group strokes in the colour with butt caps"
                );
                for element in &block.elements {
                    if element.contains(" fill=") {
                        assert!(
                            element.contains(&format!(" fill=\"{paint}\" ")),
                            "{label}: a dot is filled in the colour: {element}"
                        );
                    }
                }
                let actual = parse_marks(&block.elements)?;
                let expected = glyph_marks(name, (50.0, 50.0), angle)?;
                assert_marks_close(&actual, &expected, &label)?;
            }
        }
    }
    Ok(())
}

#[test]
fn render_scene_lays_out_each_symbol_as_the_svg_draws_it() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    let glyphs = [
        ("plus", 20.0, 0.0, Value::Null),
        ("minus", 50.0, 90.0, json!("#00FF00")),
        ("circled_plus", 80.0, 0.0, json!("#00FF00")),
        ("circled_minus", 110.0, 90.0, Value::Null),
        ("radical", 140.0, 0.0, json!("#00FF00")),
        ("lone_pair", 170.0, 90.0, Value::Null),
        ("dagger", 200.0, 0.0, json!("#00FF00")),
    ];
    let commands: Vec<Value> = glyphs
        .iter()
        .map(|(name, x, angle, colour)| add_symbol(name, (*x, 40.0), *angle, colour.clone()))
        .collect();
    accept(&application, &id, Value::Array(commands))?;

    let reply = render_reply(&application, &id)?;
    let laid_out_objects = reply["result"]["layout"]["objects"]
        .as_array()
        .ok_or("the layout has no objects")?;
    let mut laid_out = Vec::new();
    for object in laid_out_objects {
        if object["kind"] == "symbol" {
            laid_out.push(object.clone());
        }
    }
    assert_eq!(laid_out.len(), 7, "every symbol is laid out: {reply}");
    assert!(
        !not_laid_out(&reply)?.contains(&"scene_object".to_owned()),
        "a symbol is drawn, so it is never listed as not laid out: {reply}"
    );

    let drawing = export_svg(&application, &id)?;
    let blocks = symbol_blocks(&drawing);
    assert_eq!(blocks.len(), 7, "the SVG draws every symbol: {drawing}");
    for (index, (object, block)) in laid_out.iter().zip(&blocks).enumerate() {
        let label = format!("symbol {index}");
        let expected = layout_marks(object)?;
        let actual = parse_marks(&block.elements)?;
        assert_marks_close(&actual, &expected, &label)?;
        let paint = object["color"].as_str().unwrap_or("#000000");
        assert!(
            block.header.contains(&format!("stroke=\"{paint}\"")),
            "{label}: the SVG paints the layout's colour {paint}: {}",
            block.header
        );
    }
    Ok(())
}

#[test]
fn symbol_only_drawings_are_not_empty_and_export_to_png_and_pdf() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_symbol("circled_plus", (50.0, 50.0), 0.0, Value::Null),
            add_symbol("lone_pair", (120.0, 80.0), 90.0, Value::Null),
        ]),
    )?;

    let reply = svg_reply(&application, &id, json!({}))?;
    let features = loss_features(&reply)?;
    assert!(
        !features.contains(&"chemical_graph".to_owned())
            && !features.contains(&"scene_object".to_owned()),
        "a symbol-only drawing reports no chemistry or scene loss: {reply}"
    );
    let content = reply["result"]["content"]
        .as_str()
        .ok_or("the SVG export has no content")?;
    let view_box = svg_view_box(content)?;
    let [_, _, width, height] = view_box;
    assert!(
        width > 0.0 && height > 0.0,
        "the view box is not empty: {view_box:?}"
    );
    let mut marks = glyph_marks("circled_plus", (50.0, 50.0), 0.0)?;
    marks.extend(glyph_marks("lone_pair", (120.0, 80.0), 90.0)?);
    assert_view_box_holds(view_box, ink_box(&marks), "two symbols")?;

    let png = picture(&application, &id, "png", PNG_SIGNATURE, "chemifree-png-1")?;
    assert!(!png.is_empty(), "the PNG has bytes");
    let pdf = picture(&application, &id, "pdf", PDF_SIGNATURE, "chemifree-pdf-1")?;
    assert!(!pdf.is_empty(), "the PDF has bytes");
    Ok(())
}

#[test]
fn a_symbol_region_frames_its_ink() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_symbol("dagger", (50.0, 50.0), 0.0, Value::Null),
            add_symbol("plus", (300.0, 300.0), 0.0, Value::Null),
        ]),
    )?;
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let [near, far] = symbols.as_slice() else {
        return Err("expected two symbols".into());
    };

    let reply = svg_reply(
        &application,
        &id,
        json!({"region": {"kind": "selection", "selection": {"objects": [near]}}}),
    )?;
    assert_eq!(
        reply["result"]["region"],
        json!({"kind": "selection", "selection": {"objects": [near], "atoms": [], "bonds": []}}),
        "the reply echoes the selection with all three lists: {reply}"
    );
    let content = reply["result"]["content"]
        .as_str()
        .ok_or("the region export has no content")?;
    // The selected dagger is drawn first, in scene order, with its own geometry.
    let blocks = symbol_blocks(content);
    let first = blocks
        .first()
        .ok_or_else(|| format!("the region draws no symbol group: {content}"))?;
    assert_marks_close(
        &parse_marks(&first.elements)?,
        &glyph_marks("dagger", (50.0, 50.0), 0.0)?,
        "the selected dagger is drawn",
    )?;

    // The region is the view box, which is exactly the ink of the selected dagger. The drawing still
    // holds the other symbol, which the view box leaves outside.
    let view_box = svg_view_box(content)?;
    let [x, y, width, height] = view_box;
    let (left, top, right, bottom) = ink_box(&glyph_marks("dagger", (50.0, 50.0), 0.0)?);
    assert!(
        (x - left).abs() <= TOLERANCE
            && (y - top).abs() <= TOLERANCE
            && (width - (right - left)).abs() <= TOLERANCE
            && (height - (bottom - top)).abs() <= TOLERANCE,
        "the region is the ink of the selected dagger: {view_box:?} against {left} {top} {right} {bottom}"
    );
    let (far_x, far_y) = position_of(&scene_object(&application, &id, far)?)?;
    assert!(
        far_x > x + width || far_y > y + height,
        "the unselected symbol at ({far_x}, {far_y}) lies outside the region: {view_box:?}"
    );
    Ok(())
}

#[test]
fn clipboard_v9_carries_symbols_and_refuses_what_v9_does_not_allow() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let source = create(&application)?;
    accept(
        &application,
        &source,
        json!([
            add_line((0.0, 0.0), (10.0, 0.0)),
            add_symbol("plus", (10.0, 20.0), 30.0, json!("#FF0000")),
            add_symbol("radical", (30.0, 40.0), 0.0, Value::Null),
        ]),
    )?;
    let graphics = ids_of_kind(&application, &source, "graphic")?;
    let line = only(&graphics, "graphic")?.clone();
    let symbols = ids_of_kind(&application, &source, "symbol")?;
    let [plus, radical] = symbols.as_slice() else {
        return Err("expected two symbols".into());
    };

    let payload = payload_of(&copy_scene(
        &application,
        &source,
        &[plus.as_str(), radical.as_str()],
    )?)?;
    assert_eq!(payload["version"], 9, "{payload}");
    assert_eq!(
        payload["objects"],
        json!([
            {"kind": "symbol", "id": plus, "symbol": "plus", "position": {"x": 10.0, "y": 20.0}, "angle_deg": 30.0, "color": "#FF0000"},
            {"kind": "symbol", "id": radical, "symbol": "radical", "position": {"x": 30.0, "y": 40.0}, "angle_deg": 0.0, "color": null},
        ]),
        "a copy of symbols writes exactly their records: {payload}"
    );

    // A copy that also holds a graphic writes version 9, and every graphic carries its three keys.
    let mixed = payload_of(&copy_scene(
        &application,
        &source,
        &[line.as_str(), plus.as_str()],
    )?)?;
    assert_eq!(mixed["version"], 9, "{mixed}");
    let graphic = payload_object(&mixed, &line)?;
    for key in ["line_width_pt", "arrow", "style"] {
        assert!(
            has_key(&graphic, key),
            "a v9 graphic carries {key}: {graphic}"
        );
        assert_eq!(
            graphic[key],
            Value::Null,
            "{key} is null for an unstyled graphic"
        );
    }

    // A paste takes fresh ids, applies the offset, and reports no losses.
    let target = create(&application)?;
    let pasted = paste(&application, &target, &payload, (100.0, 50.0))?;
    assert_eq!(pasted["outcome"], "ok", "{pasted}");
    assert_eq!(pasted["loss_report"], json!([]), "{pasted}");
    let mapping = pasted["result"]["mapping"]["objects"]
        .as_array()
        .ok_or("the paste maps no objects")?;
    let snapshot = &pasted["result"]["snapshot"];
    for (source_id, position, angle, colour) in [
        (plus, (110.0, 70.0), 30.0, json!("#FF0000")),
        (radical, (130.0, 90.0), 0.0, Value::Null),
    ] {
        let entry = mapping
            .iter()
            .find(|entry| entry["source"] == source_id.as_str())
            .ok_or_else(|| format!("the paste maps no {source_id}"))?;
        let target_id = entry["target"].as_str().ok_or("a mapping has no target")?;
        assert_ne!(target_id, source_id.as_str(), "a paste takes fresh ids");
        let object = find_object(snapshot, target_id)?;
        assert_eq!(object["kind"], "symbol", "{object}");
        assert_eq!(
            position_of(&object)?,
            position,
            "the offset is applied: {object}"
        );
        assert_eq!(angle_of(&object)?, angle, "{object}");
        assert_eq!(object["color"], colour, "{object}");
    }

    // A refused paste changes nothing, and names the rule that it broke.
    let refused = [
        (
            "a colour that is not canonical",
            with_field(&payload, plus, "color", json!("#abcdef"))?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a stored angle of 360",
            with_field(&payload, plus, "angle_deg", json!(360.0))?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a stored negative zero angle",
            with_field(&payload, plus, "angle_deg", json!(-0.0))?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a glyph that is not one",
            with_field(&payload, plus, "symbol", json!("arrow"))?,
            "clipboard_fragment_invalid",
        ),
        (
            "a symbol without its colour key",
            without_field(&payload, plus, "color")?,
            "clipboard_fragment_invalid",
        ),
        (
            "a symbol in a version 8 payload",
            with_version(&payload, 8),
            "clipboard_fragment_invalid",
        ),
        (
            "a version 11 payload",
            with_version(&payload, 11),
            "clipboard_format_unsupported",
        ),
    ];
    for (label, bad, reason) in refused {
        let before = application.document(&target)?;
        let reply = paste(&application, &target, &bad, (0.0, 0.0))?;
        assert_eq!(reply["outcome"], "error", "{label}: {reply}");
        assert_eq!(
            reply["diagnostics"][0]["details"]["reason"], reason,
            "{label}: {reply}"
        );
        assert_eq!(
            application.document(&target)?,
            before,
            "{label}: a refused paste changes the destination"
        );
    }
    Ok(())
}

#[test]
fn graphics_only_clipboards_keep_versions_2_and_8() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_line((0.0, 0.0), (10.0, 0.0)),
            add_line((0.0, 5.0), (10.0, 5.0))
        ]),
    )?;
    let graphics = ids_of_kind(&application, &id, "graphic")?;
    let [plain, styled] = graphics.as_slice() else {
        return Err("expected two graphics".into());
    };
    accept(&application, &id, json!([set_style(styled)]))?;

    let plain_copy = payload_of(&copy_scene(&application, &id, &[plain.as_str()])?)?;
    assert_eq!(plain_copy["version"], 2, "{plain_copy}");
    assert!(
        !has_key(&payload_object(&plain_copy, plain)?, "style"),
        "a version 2 graphic has no style key"
    );

    let styled_copy = payload_of(&copy_scene(&application, &id, &[styled.as_str()])?)?;
    assert_eq!(styled_copy["version"], 8, "{styled_copy}");
    assert!(
        has_key(&payload_object(&styled_copy, styled)?, "style"),
        "a version 8 graphic carries its style key"
    );
    Ok(())
}

/// A page grid of two cells with one `plus` symbol at (100, 100) in the first cell: `(document,
/// symbol)`. The symbol is turned 30 degrees and coloured red, so a copy must keep both.
fn page_with_plus(application: &App) -> TestResult<(String, String)> {
    let id = create(application)?;
    accept(
        application,
        &id,
        json!([
            page_grid(200.0, 200.0, 2, 1),
            add_symbol("plus", (100.0, 100.0), 30.0, json!("#FF0000")),
        ]),
    )?;
    let symbols = ids_of_kind(application, &id, "symbol")?;
    Ok((id, only(&symbols, "symbol")?.clone()))
}

#[test]
fn symbols_are_page_units_in_the_cell_their_ink_overlaps() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            page_grid(200.0, 200.0, 2, 1),
            add_symbol("plus", (100.0, 100.0), 30.0, Value::Null),
            add_symbol("radical", (500.0, 500.0), 0.0, Value::Null),
        ]),
    )?;
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let [inside, outside] = symbols.as_slice() else {
        return Err("expected two symbols".into());
    };
    let reply = render_reply(&application, &id)?;
    let pages = &reply["result"]["pages"];
    assert_eq!(
        cell(pages, 0)?["members"],
        json!([{"object": inside}]),
        "the plus lies inside cell 0's printable rectangle, so it is a member: {reply}"
    );
    assert_eq!(cell(pages, 0)?["crossing"], json!([]), "{reply}");
    assert_eq!(cell(pages, 1)?["members"], json!([]), "{reply}");
    assert_eq!(
        pages["off_grid"],
        json!([{"object": outside}]),
        "the radical's ink lies over no cell, so it is off grid: {reply}"
    );
    Ok(())
}

#[test]
fn page_move_and_duplicate_carry_symbols() -> TestResult {
    // Move: the symbol changes cell and keeps its angle and colour.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = page_with_plus(&application)?;
    let dx = {
        let reply = render_reply(&application, &id)?;
        cell_left(&reply["result"]["pages"], 1)? - cell_left(&reply["result"]["pages"], 0)?
    };
    let expected_revision = revision(&application, &id)?;
    let moved = call(
        &application,
        "document.page_move",
        json!({"document_id": id, "expected_revision": expected_revision, "from": 0, "to": 1}),
    )?;
    assert_eq!(moved["outcome"], "ok", "{moved}");
    let object = scene_object(&application, &id, &symbol)?;
    assert_eq!(
        position_of(&object)?,
        (100.0 + dx, 100.0),
        "page_move translates the symbol by the cell offset: {object}"
    );
    assert_eq!(angle_of(&object)?, 30.0, "{object}");
    assert_eq!(object["color"], "#FF0000", "{object}");

    // Duplicate: the original stays, and a copy with a fresh id lands one cell over.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, symbol) = page_with_plus(&application)?;
    let reply = render_reply(&application, &id)?;
    let dx = cell_left(&reply["result"]["pages"], 1)? - cell_left(&reply["result"]["pages"], 0)?;
    let expected_revision = revision(&application, &id)?;
    let copied = call(
        &application,
        "document.page_duplicate",
        json!({"document_id": id, "expected_revision": expected_revision, "from": 0, "to": 1}),
    )?;
    assert_eq!(copied["outcome"], "ok", "{copied}");
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    assert_eq!(
        symbols.len(),
        2,
        "the duplicate adds one symbol: {symbols:?}"
    );
    let original = scene_object(&application, &id, &symbol)?;
    assert_eq!(
        position_of(&original)?,
        (100.0, 100.0),
        "the original stays: {original}"
    );
    let copy_id = symbols
        .iter()
        .find(|candidate| **candidate != symbol)
        .cloned()
        .ok_or("the duplicate has no id")?;
    let copy = scene_object(&application, &id, &copy_id)?;
    assert_eq!(
        position_of(&copy)?,
        (100.0 + dx, 100.0),
        "the copy lands one cell over: {copy}"
    );
    assert_eq!(copy["symbol"], "plus", "{copy}");
    assert_eq!(angle_of(&copy)?, 30.0, "{copy}");
    assert_eq!(copy["color"], "#FF0000", "{copy}");
    Ok(())
}

#[test]
fn symbols_carry_no_chemistry() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}, "radical": "doublet", "hydrogens": {"mode": "specified", "count": 0}},
            {"op": "add_atom", "element": "O", "position": {"x": 15, "y": 0}},
            {"op": "add_bond", "begin": "$0", "end": "$1", "order": "single"},
            {"op": "update_atom", "atom": "a1", "charge": 1},
        ]),
    )?;

    // The chemistry a symbol could touch: atoms with their charge and radical, the valence
    // inspection, the formula of the molecule, and the layout preview. The carbon's hydrogens are
    // specified, because a charged radical with inferred hydrogens has no formula.
    let chemistry = |application: &App| -> TestResult<Value> {
        let snapshot = document_snapshot(application, &id)?;
        let valence = call(application, "chem.validate", json!({"document_id": id}))?;
        assert_eq!(valence["outcome"], "ok", "{valence}");
        let formula = call(
            application,
            "chem.properties",
            json!({"document_id": id, "scope": "molecule", "property": "formula"}),
        )?;
        assert_eq!(formula["outcome"], "ok", "{formula}");
        let layout = call(
            application,
            "layout.structure",
            json!({"document_id": id, "mode": "preview", "selection": {"atoms": ["a1", "a2"]}}),
        )?;
        assert_eq!(layout["outcome"], "ok", "{layout}");
        Ok(json!({
            "atoms": snapshot["document"]["atoms"],
            "valence": valence["result"]["atoms"],
            "formula": formula["result"]["components"],
            "layout": {
                "positions": layout["result"]["positions"],
                "components": layout["result"]["components"],
            },
        }))
    };
    let before = chemistry(&application)?;
    assert_eq!(
        before["atoms"][0]["charge"], 1,
        "the carbon carries its charge: {before}"
    );

    accept(
        &application,
        &id,
        json!([
            add_symbol("plus", (0.0, 10.0), 0.0, Value::Null),
            add_symbol("radical", (15.0, 10.0), 0.0, Value::Null),
        ]),
    )?;
    let after = chemistry(&application)?;
    assert_eq!(
        after, before,
        "a plus beside an atom and a dot beside another change no charge, radical, valence, formula or layout"
    );

    // A selection of symbols alone holds no atoms, so the formula has nothing to count.
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let refused = call(
        &application,
        "chem.properties",
        json!({
            "document_id": id,
            "scope": "selection",
            "selection": {"objects": symbols, "atoms": [], "bonds": []},
            "property": "formula",
        }),
    )?;
    assert_eq!(
        refused["diagnostics"][0]["code"], "empty_scope",
        "a symbol-only selection gives the no-atoms refusal: {refused}"
    );
    Ok(())
}

#[test]
fn codecs_report_symbols_as_scene_objects_and_write_the_symbol_free_output() -> TestResult {
    for format in ["mol", "sdf", "smiles", "cdxml", "cdx"] {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let plain = create(&application)?;
        accept(&application, &plain, molecule_then(Vec::new()))?;
        let decorated = create(&application)?;
        accept(
            &application,
            &decorated,
            molecule_then(vec![add_symbol("plus", (7.5, 10.0), 0.0, Value::Null)]),
        )?;
        let symbols = ids_of_kind(&application, &decorated, "symbol")?;
        let symbol = only(&symbols, "symbol")?.clone();

        // The symbol-free output is the reference. A format that asks consent for a loss gets its
        // consent; a format that reports the loss without asking gets its reply as it is.
        let reference = export_accepting_losses(&application, export_parameters(format, &plain))?;
        let content = reference["result"]["content"].clone();
        let drawn = export_accepting_losses(&application, export_parameters(format, &decorated))?;
        let path = source_path(format, &symbol);
        let reports_symbol = drawn["loss_report"].as_array().is_some_and(|losses| {
            losses.iter().any(|loss| {
                loss["feature"] == "scene_object" && loss["source_path"] == path.as_str()
            })
        });
        assert!(
            reports_symbol,
            "{format} reports a scene_object loss at {path}: {drawn}"
        );
        assert_eq!(drawn["outcome"], "partial", "{format}: {drawn}");
        assert_eq!(
            drawn["result"]["content"], content,
            "{format}: the symbol changes none of the output"
        );
    }
    Ok(())
}

#[test]
fn catalog_lists_the_symbol_commands_as_executable_rows() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let catalog = serde_json::to_value(application.operation_catalog())?;
    let operations = catalog["operations"]
        .as_array()
        .ok_or("the catalog has no operations")?;
    let transaction = operations
        .iter()
        .find(|entry| entry["id"] == "document.transaction")
        .ok_or("the catalog has no document.transaction row")?;
    let parts = transaction["sub_operations"]
        .as_array()
        .ok_or("the transaction has no parts")?;
    for command in ["add_symbol", "update_symbol"] {
        let part = parts
            .iter()
            .find(|part| part["id"] == command)
            .ok_or_else(|| format!("the catalog has no {command} row"))?;
        assert_eq!(part["representation"], "supported", "{command}: {part}");
        assert_eq!(part["execution"], "executable", "{command}: {part}");
    }
    let scene_tree = parts
        .iter()
        .find(|part| part["id"] == "scene_tree")
        .ok_or("the catalog has no scene_tree capability")?;
    let carried = scene_tree["commands"]
        .as_array()
        .ok_or("scene_tree names no commands")?;
    for command in ["add_symbol", "update_symbol"] {
        assert!(
            carried.contains(&json!(command)),
            "scene_tree is carried out by {command}: {scene_tree}"
        );
    }
    Ok(())
}
