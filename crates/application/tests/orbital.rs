//! Orbitals (P36 S4a) through the public contract. `add_orbital` and `update_orbital` are transaction
//! commands on a free-floating `orbital` scene object: its shape is fixed, its nucleus moves through
//! the existing move, arrange and transform commands, and its angle turns and mirrors with them. The
//! SVG, PNG and PDF drawings, `render.scene`, the scene clipboard (version 10) and the page grid carry
//! it. No chemistry reads an orbital, and the molecule and drawing codecs report it as a
//! `scene_object` loss. The expected geometry and fills are written out here from the orbital table,
//! not read from the code under test.

use std::error::Error;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::{Application, transport_base64};
use chemifree_domain::document::{EditError, Point};
use chemifree_domain::scene::{Orbital, OrbitalFill, OrbitalKind, SceneError};
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::pdf::KrillaPdfWriter;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::raster::ResvgRasterizer;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec, V2000Codec};
use serde_json::{Map, Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The nine shapes, as their wire names and domain kinds.
const ORBITAL_KINDS: [(&str, OrbitalKind); 9] = [
    ("s", OrbitalKind::S),
    ("oval", OrbitalKind::Oval),
    ("lobe", OrbitalKind::Lobe),
    ("p", OrbitalKind::P),
    ("hybrid_plus", OrbitalKind::HybridPlus),
    ("hybrid_minus", OrbitalKind::HybridMinus),
    ("dz2_plus", OrbitalKind::Dz2Plus),
    ("dz2_minus", OrbitalKind::Dz2Minus),
    ("dxy", OrbitalKind::Dxy),
];
/// The shapes that may be shaded, by wire name.
const SHADED_NAMES: [&str; 4] = ["s", "oval", "lobe", "p"];
/// The angles that the drawing tests turn an orbital to: none, and 30 degrees clockwise.
const ANGLES: [f64; 2] = [0.0, 30.0];
/// The colours that the drawing tests give an orbital, each with the paint of its stroke (the null
/// colour draws #000000) and the tint of a shaded part, which is the paint blended 30% over white.
/// The tints are worked out by hand from `round(255 - 0.3 * (255 - channel))`.
const COLOURS: [(Option<&str>, &str, &str); 4] = [
    (None, "#000000", "#B3B3B3"),
    (Some("#FF0000"), "#FF0000", "#FFB3B3"),
    (Some("#123456"), "#123456", "#B8C2CC"),
    (Some("#00FF00"), "#00FF00", "#B3FFB3"),
];
/// How far a view box may differ from the exact ink box. The ink is exact to the hundredth, so only
/// the decimal reading of a number can differ, and that is far below this.
const TOLERANCE: f64 = 1e-9;
/// The bytes that every PNG file starts with.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// The bytes that every PDF file starts with.
const PDF_SIGNATURE: &[u8] = b"%PDF-";
/// The start and the end of the opening tag of an orbital's group in an SVG drawing: its stroke
/// colour, then round joins.
const ORBITAL_GROUP_START: &str = r#"<g stroke=""#;
const ORBITAL_GROUP_END: &str = r#"stroke-linejoin="round">"#;
/// The k of a cubic arc that approximates a quarter circle, as the orbital geometry gives it.
const ARC: f64 = 0.5522847498;

/// An application with the codecs, image decoder, rasterizer and PDF writer that the orbital,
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
        &format!("orbital-{number}"),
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

/// The `(x, y)` position of an orbital object.
fn position_of(object: &Value) -> TestResult<(f64, f64)> {
    let x = object["position"]["x"]
        .as_f64()
        .ok_or("the orbital has no x position")?;
    let y = object["position"]["y"]
        .as_f64()
        .ok_or("the orbital has no y position")?;
    Ok((x, y))
}

/// The angle, in degrees, of an orbital object.
fn angle_of(object: &Value) -> TestResult<f64> {
    object["angle_deg"]
        .as_f64()
        .ok_or_else(|| format!("the orbital has no angle: {object}").into())
}

/// The lobe length, in pt, of an orbital object.
fn size_of_object(object: &Value) -> TestResult<f64> {
    object["size"]
        .as_f64()
        .ok_or_else(|| format!("the orbital has no size: {object}").into())
}

/// The add command of a symbol glyph at `position`, turned `angle_deg` and coloured `color`.
fn add_symbol(symbol: &str, position: (f64, f64), angle_deg: f64, color: Value) -> Value {
    json!({
        "op": "add_symbol",
        "symbol": symbol,
        "position": {"x": position.0, "y": position.1},
        "angle_deg": angle_deg,
        "color": color,
    })
}

/// The add command of an `orbital` at `position`, with lobe length `size`, turned `angle_deg`,
/// filled as `fill` and coloured `color`.
fn add_orbital(
    orbital: &str,
    position: (f64, f64),
    size: f64,
    angle_deg: f64,
    fill: &str,
    color: Value,
) -> Value {
    json!({
        "op": "add_orbital",
        "orbital": orbital,
        "position": {"x": position.0, "y": position.1},
        "size": size,
        "angle_deg": angle_deg,
        "fill": fill,
        "color": color,
    })
}

/// The add command of an `orbital` at `position` with every default: size 20, angle 0, open, and no
/// colour.
fn add_default_orbital(orbital: &str, position: (f64, f64)) -> Value {
    json!({"op": "add_orbital", "orbital": orbital, "position": {"x": position.0, "y": position.1}})
}

/// The update command that replaces `object`'s size, angle, fill and colour together.
fn update_orbital(object: &str, size: f64, angle_deg: f64, fill: &str, color: Value) -> Value {
    json!({
        "op": "update_orbital",
        "object": object,
        "size": size,
        "angle_deg": angle_deg,
        "fill": fill,
        "color": color,
    })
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

/// The transaction command that transforms the `selection` about the origin.
fn transform_command(selection: Value, transform: Value) -> Value {
    json!({
        "op": "transform_selection",
        "selection": selection,
        "pivot": {"x": 0, "y": 0},
        "transform": transform,
    })
}

/// A document holding the single orbital that `command` adds: `(document, orbital)`.
fn document_with(application: &App, command: Value) -> TestResult<(String, String)> {
    let id = create(application)?;
    accept(application, &id, json!([command]))?;
    let orbitals = ids_of_kind(application, &id, "orbital")?;
    Ok((id, only(&orbitals, "orbital")?.clone()))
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

/// The number that the drawing writes for `value`: rounded to the hundredth, halves up, as
/// JavaScript's `Math.round` rounds the scaled number.
fn hundredth(value: f64) -> f64 {
    (value * 100.0 + 0.5).floor() / 100.0
}

/// The text that the drawing writes for `value`: its hundredth in shortest form, and `0` for zero.
fn drawn(value: f64) -> String {
    let rounded = hundredth(value);
    if rounded == 0.0 {
        "0".to_owned()
    } else {
        format!("{rounded}")
    }
}

/// The text of a point in page points: its two drawn numbers, separated by one space.
fn drawn_point(point: (f64, f64)) -> String {
    format!("{} {}", drawn(point.0), drawn(point.1))
}

/// One closed part of an orbital in local coordinates: +y down, the nucleus at the origin, before the
/// orbital's position and angle are applied. `painted` says whether a filled orbital paints it.
struct Part {
    start: (f64, f64),
    curves: Vec<[(f64, f64); 3]>,
    painted: bool,
}

/// The point turned clockwise on screen by `quarter_turns` quarter turns about the origin. On screen
/// +y points down, so one quarter turn maps (x, y) to (-y, x), and an up point goes to the right.
fn turn_clockwise(point: (f64, f64), quarter_turns: u8) -> (f64, f64) {
    let mut turned = point;
    for _ in 0..quarter_turns {
        turned = (-turned.1, turned.0);
    }
    turned
}

/// A lobe of `length` that leaves the nucleus pointing up, bulges to both sides of its axis and
/// returns to the nucleus, as the primitive `M 0 0 C (-0.55l, -0.3l) (-0.4l, -l) (0, -l) C (0.4l, -l)
/// (0.55l, -0.3l) (0, 0) Z` gives it. `quarter_turns` clockwise quarter turns point it right (1), down
/// (2) or left (3).
fn lobe(length: f64, quarter_turns: u8, painted: bool) -> Part {
    let at = |x: f64, y: f64| turn_clockwise((x, y), quarter_turns);
    Part {
        start: (0.0, 0.0),
        curves: vec![
            [
                at(-0.55 * length, -0.3 * length),
                at(-0.4 * length, -length),
                at(0.0, -length),
            ],
            [
                at(0.4 * length, -length),
                at(0.55 * length, -0.3 * length),
                at(0.0, 0.0),
            ],
        ],
        painted,
    }
}

/// An ellipse centred on the nucleus with semi-axes `rx` along x and `ry` along y: four cubic arcs,
/// from its top point clockwise on screen.
fn ellipse(rx: f64, ry: f64, painted: bool) -> Part {
    Part {
        start: (0.0, -ry),
        curves: vec![
            [(ARC * rx, -ry), (rx, -ARC * ry), (rx, 0.0)],
            [(rx, ARC * ry), (ARC * rx, ry), (0.0, ry)],
            [(-ARC * rx, ry), (-rx, ARC * ry), (-rx, 0.0)],
            [(-rx, -ARC * ry), (-ARC * rx, -ry), (0.0, -ry)],
        ],
        painted,
    }
}

/// The parts of the orbital `name` with lobe length `length`, in paint order. Each `painted` flag is
/// the part that a filled orbital of that shape paints: the policy of the orbital table.
fn parts_of(name: &str, length: f64) -> TestResult<Vec<Part>> {
    let small = 0.35 * length;
    let collar = |painted: bool| ellipse(0.45 * length, 0.15 * length, painted);
    let parts = match name {
        "s" => vec![ellipse(length / 2.0, length / 2.0, true)],
        "oval" => vec![ellipse(length / 3.0, length / 2.0, true)],
        "lobe" => vec![lobe(length, 0, true)],
        "p" => vec![lobe(length, 0, true), lobe(length, 2, false)],
        "hybrid_plus" => vec![lobe(length, 0, true), lobe(small, 2, false)],
        "hybrid_minus" => vec![lobe(length, 0, false), lobe(small, 2, true)],
        "dz2_plus" => vec![lobe(length, 0, true), lobe(length, 2, true), collar(false)],
        "dz2_minus" => vec![lobe(length, 0, false), lobe(length, 2, false), collar(true)],
        "dxy" => vec![
            lobe(length, 0, true),
            lobe(length, 1, false),
            lobe(length, 2, true),
            lobe(length, 3, false),
        ],
        other => return Err(format!("no geometry for the orbital {other}").into()),
    };
    Ok(parts)
}

/// The point that a local point of an orbital at `position` lands on, turned `angle_deg` clockwise on
/// screen: (x, y) goes to (x cos - y sin, x sin + y cos) about the position.
fn place(point: (f64, f64), position: (f64, f64), angle_deg: f64) -> (f64, f64) {
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    (
        position.0 + point.0 * cos - point.1 * sin,
        position.1 + point.0 * sin + point.1 * cos,
    )
}

/// The `d` that the drawing writes for `part` of an orbital at `position` and `angle_deg`: an `M` to
/// the start, a `C` for each curve, and a `Z`, with single spaces.
fn expected_d(part: &Part, position: (f64, f64), angle_deg: f64) -> String {
    let at = |point: (f64, f64)| drawn_point(place(point, position, angle_deg));
    let curves: Vec<String> = part
        .curves
        .iter()
        .map(|[first, second, end]| format!("C {} {} {}", at(*first), at(*second), at(*end)))
        .collect();
    format!("M {} {} Z", at(part.start), curves.join(" "))
}

/// The `(d, fill)` of each part of an orbital, in paint order, for `fill` and the colour whose paint
/// and tint are `(paint, tint)`: an open part, and any part that a filled or shaded orbital does not
/// paint, has no fill; a filled part takes the paint, and a shaded part takes the tint.
fn expected_paths(
    name: &str,
    fill: &str,
    (paint, tint): (&str, &str),
    position: (f64, f64),
    size: f64,
    angle_deg: f64,
) -> TestResult<Vec<(String, String)>> {
    let mut paths = Vec::new();
    for part in parts_of(name, size)? {
        let shown = match (fill, part.painted) {
            (_, false) | ("open", true) => "none",
            ("filled", true) => paint,
            ("shaded", true) => tint,
            (other, true) => return Err(format!("no fill named {other}").into()),
        };
        paths.push((expected_d(&part, position, angle_deg), shown.to_owned()));
    }
    Ok(paths)
}

/// The paint and the tint that `COLOURS` gives the stored colour `colour`.
fn paint_and_tint(colour: Option<&str>) -> TestResult<(&'static str, &'static str)> {
    COLOURS
        .iter()
        .find(|(stored, _, _)| *stored == colour)
        .map(|(_, paint, tint)| (*paint, *tint))
        .ok_or_else(|| format!("no expected paint for {colour:?}").into())
}

/// The fill word that `render.scene` gives a path shown as `shown` in the drawing: `none` for an
/// unfilled part, `solid` for the stroke colour, and `tint` for the shaded tint.
fn layout_fill(shown: &str, paint: &str, tint: &str) -> TestResult<&'static str> {
    match shown {
        "none" => Ok("none"),
        other if other == paint => Ok("solid"),
        other if other == tint => Ok("tint"),
        other => Err(format!("{other} is no path fill").into()),
    }
}

/// The box that the ink of `parts` covers, as (min x, min y, max x, max y) in pt, when the orbital is
/// at `position` and turned `angle_deg`. It is the hull of every drawn control point, grown by half
/// the 1 pt stroke.
fn ink_box(parts: &[Part], position: (f64, f64), angle_deg: f64) -> (f64, f64, f64, f64) {
    let mut edges = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for part in parts {
        let points = std::iter::once(part.start).chain(part.curves.iter().flatten().copied());
        for point in points {
            let (x, y) = place(point, position, angle_deg);
            let (x, y) = (hundredth(x), hundredth(y));
            edges = (
                edges.0.min(x),
                edges.1.min(y),
                edges.2.max(x),
                edges.3.max(y),
            );
        }
    }
    (edges.0 - 0.5, edges.1 - 0.5, edges.2 + 0.5, edges.3 + 0.5)
}

/// The smallest box that holds both `first` and `second`.
fn union_box(first: (f64, f64, f64, f64), second: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    (
        first.0.min(second.0),
        first.1.min(second.1),
        first.2.max(second.2),
        first.3.max(second.3),
    )
}

/// Asserts that the SVG `view_box` is the box `ink` (min x, min y, max x, max y), within `TOLERANCE`.
fn assert_view_box(view_box: [f64; 4], ink: (f64, f64, f64, f64), label: &str) -> TestResult {
    let (left, top, right, bottom) = ink;
    let wanted = [left, top, right - left, bottom - top];
    for (found, expected) in view_box.iter().zip(wanted) {
        if (found - expected).abs() > TOLERANCE {
            return Err(format!(
                "{label}: the view box {view_box:?} should be {wanted:?}, the ink of the orbitals"
            )
            .into());
        }
    }
    Ok(())
}

/// The value of attribute `name` in one SVG element line, such as the `d` of a `<path>`.
fn attribute_text<'a>(element: &'a str, name: &str) -> TestResult<&'a str> {
    let marker = format!(" {name}=\"");
    let (_, rest) = element
        .split_once(marker.as_str())
        .ok_or_else(|| format!("{element} has no {name}"))?;
    let (value, _) = rest.split_once('"').ok_or("an attribute is not closed")?;
    Ok(value)
}

/// One orbital's `<g>` element in an SVG drawing: its opening tag and the element lines inside it.
struct OrbitalBlock<'a> {
    header: &'a str,
    elements: Vec<&'a str>,
}

/// The orbital groups of `svg`, in document order. An orbital group opens with its stroke colour and
/// round joins, and closes at the next `</g>`.
fn orbital_blocks(svg: &str) -> Vec<OrbitalBlock<'_>> {
    let mut blocks = Vec::new();
    let mut open: Option<OrbitalBlock<'_>> = None;
    for line in svg.lines() {
        if line.starts_with(ORBITAL_GROUP_START) && line.ends_with(ORBITAL_GROUP_END) {
            open = Some(OrbitalBlock {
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

/// Asserts that one orbital group is stroked in `paint` with round joins, and that its parts are the
/// `expected` paths in order: each a path with that data and fill, stroked 1 pt wide.
fn assert_orbital_block(
    block: &OrbitalBlock<'_>,
    paint: &str,
    expected: &[(String, String)],
    label: &str,
) -> TestResult {
    assert_eq!(
        block.header,
        format!(r#"<g stroke="{paint}" stroke-linejoin="round">"#),
        "{label}: the group strokes in the colour with round joins"
    );
    if block.elements.len() != expected.len() {
        return Err(format!(
            "{label}: expected {} parts, found {}: {:?}",
            expected.len(),
            block.elements.len(),
            block.elements
        )
        .into());
    }
    for (element, (d, fill)) in block.elements.iter().zip(expected) {
        assert!(
            element.starts_with("<path "),
            "{label}: a part is a path: {element}"
        );
        assert_eq!(
            attribute_text(element, "d")?,
            d.as_str(),
            "{label}: the path data of {element}"
        );
        assert_eq!(
            attribute_text(element, "fill")?,
            fill.as_str(),
            "{label}: the fill of {element}"
        );
        assert_eq!(
            attribute_text(element, "stroke-width")?,
            "1",
            "{label}: a 1 pt stroke: {element}"
        );
    }
    Ok(())
}

/// The paths of an orbital layout in a `render.scene` reply, as (d, fill, width), in paint order.
fn layout_paths(object: &Value) -> TestResult<Vec<(String, String, f64)>> {
    let marks = object["marks"]
        .as_array()
        .ok_or("an orbital layout has no marks")?;
    let mut found = Vec::new();
    for mark in marks {
        if mark["shape"] != "path" {
            return Err(format!("an orbital mark is not a path: {mark}").into());
        }
        let text = |key: &str| {
            mark[key]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("a path mark has no {key}: {mark}"))
        };
        let width = mark["width"]
            .as_f64()
            .ok_or_else(|| format!("a path mark has no width: {mark}"))?;
        found.push((text("d")?, text("fill")?, width));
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

/// The loss path that a format reports for the scene object `orbital`: the record path for MOL and
/// SDF, the document path for the others.
fn source_path(format: &str, orbital: &str) -> String {
    match format {
        "mol" | "sdf" => format!("records[1].scene.objects[{orbital}]"),
        _ => format!("document.scene.objects[{orbital}]"),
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
    with_fields(payload, id, &[(key, value)])
}

/// A copy of `payload` whose object `id` has each of `fields` set.
fn with_fields(payload: &Value, id: &str, fields: &[(&str, Value)]) -> TestResult<Value> {
    let mut changed = payload.clone();
    let object = payload_object_fields(&mut changed, id)?;
    for (key, value) in fields {
        object.insert((*key).to_owned(), value.clone());
    }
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

/// A page grid of two cells with one `lobe` orbital at (100, 100) in the first cell: `(document,
/// orbital)`. The orbital is 20 pt, turned 30 degrees, filled and coloured red, so a copy must keep
/// all of them.
fn page_with_orbital(application: &App) -> TestResult<(String, String)> {
    let id = create(application)?;
    accept(
        application,
        &id,
        json!([
            page_grid(200.0, 200.0, 2, 1),
            add_orbital(
                "lobe",
                (100.0, 100.0),
                20.0,
                30.0,
                "filled",
                json!("#FF0000")
            ),
        ]),
    )?;
    let orbitals = ids_of_kind(application, &id, "orbital")?;
    Ok((id, only(&orbitals, "orbital")?.clone()))
}

#[test]
fn add_orbital_creates_each_kind_with_its_exact_record() -> TestResult {
    for (name, _) in ORBITAL_KINDS {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = create(&application)?;
        let before = all_ids(&document_snapshot(&application, &id)?)?;
        accept(
            &application,
            &id,
            json!([add_default_orbital(name, (10.0, 20.0))]),
        )?;
        let orbitals = ids_of_kind(&application, &id, "orbital")?;
        let orbital = only(&orbitals, "orbital")?;
        assert!(
            !before.contains(orbital),
            "{name} takes an id that no object had: {orbital}"
        );
        assert!(is_fresh_id(orbital), "{name} takes an s<n> id: {orbital}");
        let object = scene_object(&application, &id, orbital)?;
        let mut keys: Vec<&str> = object
            .as_object()
            .ok_or("an orbital is not a JSON object")?
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "angle_deg",
                "color",
                "fill",
                "id",
                "kind",
                "orbital",
                "parent",
                "position",
                "size"
            ],
            "{name}: the snapshot record has exactly these keys: {object}"
        );
        assert_eq!(object["kind"], "orbital", "{name}");
        assert_eq!(object["orbital"], name, "{name}");
        assert_eq!(object["parent"], Value::Null, "{name}: a page root");
        assert_eq!(object["position"], json!({"x": 10.0, "y": 20.0}), "{name}");
        assert_eq!(object["size"], json!(20.0), "{name}: the default size");
        assert_eq!(object["angle_deg"], json!(0.0), "{name}: the default angle");
        assert_eq!(object["fill"], "open", "{name}: the default fill");
        assert_eq!(object["color"], Value::Null, "{name}: the default colour");
    }
    Ok(())
}

#[test]
fn add_orbital_takes_a_page_root_a_parent_a_selection_and_undoes_and_replays() -> TestResult {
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

    // With the group selected and no parent, the orbital is a page root, and `$0` names it in the
    // selection after the transaction.
    let current = revision(&application, &id)?;
    let request = json!({
        "document_id": id,
        "expected_revision": current,
        "commands": [add_default_orbital("lobe", (30.0, 30.0))],
        "selection_before": {"objects": [group], "atoms": [], "bonds": []},
        "selection_after": {"objects": ["$0"], "atoms": [], "bonds": []},
    });
    let added = send(
        &application,
        "orbital-page-root",
        "document.transaction",
        request.clone(),
    )?;
    assert_eq!(added["outcome"], "ok", "{added}");
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    let orbital = only(&orbitals, "orbital")?.clone();
    assert_eq!(
        added["result"]["document"]["selection"],
        json!({"objects": [orbital], "atoms": [], "bonds": []}),
        "$0 names the new orbital in the selection after: {added}"
    );
    let snapshot = document_snapshot(&application, &id)?;
    assert_eq!(
        find_object(&snapshot, &orbital)?["parent"],
        Value::Null,
        "without a parent the orbital is a page root"
    );
    let roots = snapshot["document"]["scene"]["roots"]
        .as_array()
        .ok_or("the scene has no roots")?;
    assert!(
        roots.contains(&json!(orbital)),
        "the orbital is among the page roots: {snapshot}"
    );
    let group_children = find_object(&snapshot, &group)?["children"].clone();
    assert!(
        !group_children
            .as_array()
            .is_some_and(|children| children.contains(&json!(orbital))),
        "the selected group does not take the orbital: {group_children}"
    );

    // The same request id replays the stored reply, and adds nothing.
    let replay = send(
        &application,
        "orbital-page-root",
        "document.transaction",
        request,
    )?;
    assert_eq!(replay, added, "a repeated request id replays its reply");
    assert_eq!(
        ids_of_kind(&application, &id, "orbital")?.len(),
        1,
        "a replay adds no second orbital"
    );

    // An orbital with a parent and an index joins that group at the index.
    let nested = accept(
        &application,
        &id,
        json!([{"op": "add_orbital", "orbital": "p", "position": {"x": 40, "y": 40}, "parent": group, "index": 0}]),
    )?;
    assert_eq!(nested["outcome"], "ok", "{nested}");
    let all_orbitals = ids_of_kind(&application, &id, "orbital")?;
    let nested_id = all_orbitals
        .iter()
        .find(|candidate| **candidate != orbital)
        .cloned()
        .ok_or("the nested orbital is missing")?;
    let snapshot = document_snapshot(&application, &id)?;
    let children = find_object(&snapshot, &group)?["children"].clone();
    assert_eq!(
        children.as_array().and_then(|list| list.first()),
        Some(&json!(nested_id)),
        "the index puts the nested orbital first in its group: {children}"
    );
    assert_eq!(
        find_object(&snapshot, &nested_id)?["parent"],
        json!(group),
        "the nested orbital's parent is the group"
    );

    // One undo removes only the nested orbital.
    let current = revision(&application, &id)?;
    let undone = history(&application, "history.undo", &id, current)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    assert_eq!(
        ids_of_kind(&application, &id, "orbital")?,
        [orbital],
        "one undo step removes the nested add and nothing else"
    );
    Ok(())
}

#[test]
fn add_orbital_normalises_the_angle_on_input() -> TestResult {
    let rows: [(f64, f64); 6] = [
        (-90.0, 270.0),
        (405.0, 45.0),
        (360.0, 0.0),
        (-0.0, 0.0),
        (720.5, 0.5),
        (30.0, 30.0),
    ];
    for (input, expected) in rows {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = create(&application)?;
        accept(
            &application,
            &id,
            json!([add_orbital(
                "oval",
                (0.0, 0.0),
                20.0,
                input,
                "open",
                Value::Null
            )]),
        )?;
        let orbitals = ids_of_kind(&application, &id, "orbital")?;
        let orbital = only(&orbitals, "orbital")?;
        let object = scene_object(&application, &id, orbital)?;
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
fn update_orbital_replaces_all_four_and_undoes_bit_exactly() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, orbital) = document_with(&application, add_default_orbital("lobe", (10.0, 20.0)))?;

    accept(
        &application,
        &id,
        json!([update_orbital(
            &orbital,
            33.3,
            0.1,
            "filled",
            json!("#FF0000")
        )]),
    )?;
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        size_of_object(&object)?.to_bits(),
        33.3f64.to_bits(),
        "{object}"
    );
    assert_eq!(angle_of(&object)?.to_bits(), 0.1f64.to_bits(), "{object}");
    assert_eq!(object["fill"], "filled", "{object}");
    assert_eq!(object["color"], "#FF0000", "{object}");
    assert_eq!(object["orbital"], "lobe", "the shape is kept: {object}");
    assert_eq!(position_of(&object)?, (10.0, 20.0), "the nucleus is kept");

    // All four fields are replaced: a null colour is stored, not merged with the old one.
    accept(
        &application,
        &id,
        json!([update_orbital(&orbital, 45.0, 45.0, "open", Value::Null)]),
    )?;
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(size_of_object(&object)?, 45.0, "{object}");
    assert_eq!(angle_of(&object)?, 45.0, "{object}");
    assert_eq!(object["fill"], "open", "{object}");
    assert_eq!(
        object["color"],
        Value::Null,
        "the colour is replaced: {object}"
    );

    let current = revision(&application, &id)?;
    let undone = history(&application, "history.undo", &id, current)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        size_of_object(&object)?.to_bits(),
        33.3f64.to_bits(),
        "{object}"
    );
    assert_eq!(angle_of(&object)?.to_bits(), 0.1f64.to_bits(), "{object}");
    assert_eq!(object["fill"], "filled", "{object}");
    assert_eq!(object["color"], "#FF0000", "{object}");

    let current = revision(&application, &id)?;
    let undone = history(&application, "history.undo", &id, current)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        size_of_object(&object)?.to_bits(),
        20.0f64.to_bits(),
        "{object}"
    );
    assert_eq!(angle_of(&object)?.to_bits(), 0.0f64.to_bits(), "{object}");
    assert_eq!(object["fill"], "open", "{object}");
    assert_eq!(object["color"], Value::Null, "{object}");

    let current = revision(&application, &id)?;
    let redone = history(&application, "history.redo", &id, current)?;
    assert_eq!(redone["outcome"], "ok", "{redone}");
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        size_of_object(&object)?.to_bits(),
        33.3f64.to_bits(),
        "{object}"
    );
    assert_eq!(angle_of(&object)?.to_bits(), 0.1f64.to_bits(), "{object}");
    assert_eq!(object["color"], "#FF0000", "{object}");
    Ok(())
}

#[test]
fn identical_updates_are_no_ops_and_keep_the_redo_branch() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, orbital) = document_with(&application, add_default_orbital("dxy", (10.0, 20.0)))?;
    accept(
        &application,
        &id,
        json!([update_orbital(&orbital, 20.0, 30.0, "open", Value::Null)]),
    )?;
    let current = revision(&application, &id)?;
    let undone = history(&application, "history.undo", &id, current)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");

    // The stored angle is 0 and the rest matches the creation, so 360 and 0 are the same state once
    // normalised: the update changes nothing.
    let before = application.document(&id)?;
    let current = revision(&application, &id)?;
    for (angle, label) in [(360.0, "360 on a stored 0"), (0.0, "0 on a stored 0")] {
        let reply = edit(
            &application,
            &id,
            json!([update_orbital(&orbital, 20.0, angle, "open", Value::Null)]),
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
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        angle_of(&object)?,
        30.0,
        "redo restores the undone angle: {object}"
    );
    Ok(())
}

#[test]
fn orbital_refusals_roll_back_the_whole_transaction() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_line((0.0, 0.0), (10.0, 0.0)),
            add_symbol("plus", (50.0, 50.0), 0.0, Value::Null)
        ]),
    )?;
    let lines = ids_of_kind(&application, &id, "graphic")?;
    let line = only(&lines, "graphic")?.clone();
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let symbol = only(&symbols, "symbol")?.clone();

    // One stored orbital of each shape that an update may not shade, and a lobe for the other update
    // rows. The scene keeps them in creation order.
    let stored_names = [
        "lobe",
        "hybrid_plus",
        "hybrid_minus",
        "dz2_plus",
        "dz2_minus",
        "dxy",
    ];
    accept(
        &application,
        &id,
        Value::Array(
            stored_names
                .iter()
                .map(|name| add_default_orbital(name, (100.0, 100.0)))
                .collect(),
        ),
    )?;
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    for (orbital, name) in orbitals.iter().zip(stored_names) {
        assert_eq!(
            scene_object(&application, &id, orbital)?["orbital"],
            name,
            "the stored orbital {orbital} has the shape {name}"
        );
    }
    let [
        lobe_id,
        hybrid_plus_id,
        hybrid_minus_id,
        dz2_plus_id,
        dz2_minus_id,
        dxy_id,
    ] = orbitals.as_slice()
    else {
        return Err("expected six stored orbitals".into());
    };

    // Each row is a command that must be refused, with its code and reason (none for a request that
    // does not parse). The rename before it must be rolled back.
    let mut refused: Vec<(String, Value, &str, Option<&str>)> = Vec::new();
    refused.extend([
        (
            "a size of 3.99".to_owned(),
            add_orbital("s", (0.0, 0.0), 3.99, 0.0, "open", Value::Null),
            "invalid_command",
            Some("orbital_invalid"),
        ),
        (
            "a size of 200.01".to_owned(),
            add_orbital("s", (0.0, 0.0), 200.01, 0.0, "open", Value::Null),
            "invalid_command",
            Some("orbital_invalid"),
        ),
        (
            "a size of 1e308".to_owned(),
            add_orbital("s", (0.0, 0.0), 1e308, 0.0, "open", Value::Null),
            "invalid_command",
            Some("orbital_invalid"),
        ),
        (
            "a colour with a lower-case hex digit".to_owned(),
            add_orbital("s", (0.0, 0.0), 20.0, 0.0, "open", json!("#ff0000")),
            "invalid_command",
            Some("orbital_invalid"),
        ),
        (
            "a colour name".to_owned(),
            add_orbital("s", (0.0, 0.0), 20.0, 0.0, "open", json!("red")),
            "invalid_command",
            Some("orbital_invalid"),
        ),
        (
            "an update to a size of 3.99".to_owned(),
            update_orbital(lobe_id, 3.99, 0.0, "open", Value::Null),
            "invalid_command",
            Some("orbital_invalid"),
        ),
        (
            "an update to a lower-case colour".to_owned(),
            update_orbital(lobe_id, 20.0, 0.0, "open", json!("#ff0000")),
            "invalid_command",
            Some("orbital_invalid"),
        ),
        (
            "an unknown shape".to_owned(),
            json!({"op": "add_orbital", "orbital": "d", "position": {"x": 0, "y": 0}}),
            "invalid_request",
            None,
        ),
        (
            "a fill that is not one".to_owned(),
            json!({"op": "add_orbital", "orbital": "s", "position": {"x": 0, "y": 0}, "fill": "hatched"}),
            "invalid_request",
            None,
        ),
        (
            "an update without its size".to_owned(),
            json!({"op": "update_orbital", "object": lobe_id, "angle_deg": 0, "fill": "open", "color": null}),
            "invalid_request",
            None,
        ),
        (
            "an update with the shape as an extra key".to_owned(),
            json!({"op": "update_orbital", "object": lobe_id, "size": 20, "angle_deg": 0, "fill": "open", "color": null, "orbital": "s"}),
            "invalid_request",
            None,
        ),
        (
            "an add with an extra key".to_owned(),
            json!({"op": "add_orbital", "orbital": "s", "position": {"x": 0, "y": 0}, "width": 4}),
            "invalid_request",
            None,
        ),
        (
            "an update of a graphic".to_owned(),
            update_orbital(&line, 20.0, 0.0, "open", Value::Null),
            "invalid_command",
            Some("object_kind_mismatch"),
        ),
        (
            "an update of a symbol".to_owned(),
            update_orbital(&symbol, 20.0, 0.0, "open", Value::Null),
            "invalid_command",
            Some("object_kind_mismatch"),
        ),
    ]);
    for (name, stored) in [
        ("hybrid_plus", hybrid_plus_id),
        ("hybrid_minus", hybrid_minus_id),
        ("dz2_plus", dz2_plus_id),
        ("dz2_minus", dz2_minus_id),
        ("dxy", dxy_id),
    ] {
        refused.push((
            format!("a shaded {name}"),
            add_orbital(name, (0.0, 0.0), 20.0, 0.0, "shaded", Value::Null),
            "invalid_command",
            Some("orbital_invalid"),
        ));
        refused.push((
            format!("an update to a shaded {name}"),
            update_orbital(stored, 20.0, 0.0, "shaded", Value::Null),
            "invalid_command",
            Some("orbital_invalid"),
        ));
    }

    let before = application.document(&id)?;
    for (label, command, code, reason) in refused {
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

    // Sizes of exactly 4 and 200 pt are accepted.
    let edge = accept(
        &application,
        &id,
        json!([
            add_orbital("s", (0.0, 0.0), 4.0, 0.0, "open", Value::Null),
            add_orbital("s", (0.0, 0.0), 200.0, 0.0, "open", Value::Null),
        ]),
    )?;
    assert_eq!(edge["outcome"], "ok", "the bounds are accepted: {edge}");
    Ok(())
}

#[test]
fn an_orbital_beyond_the_coordinate_bound_is_refused_like_a_graphic() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    let graphic = edit(
        &application,
        &id,
        json!([add_line((100001.0, 0.0), (0.0, 0.0))]),
    )?;
    let orbital = edit(
        &application,
        &id,
        json!([add_default_orbital("s", (100001.0, 0.0))]),
    )?;
    assert_eq!(graphic["outcome"], "error", "{graphic}");
    assert_eq!(orbital["outcome"], "error", "{orbital}");
    assert_eq!(
        orbital["diagnostics"][0]["code"], graphic["diagnostics"][0]["code"],
        "an orbital at 100001 is refused with the code a graphic gets: {orbital} / {graphic}"
    );
    assert_eq!(
        orbital["diagnostics"][0]["details"], graphic["diagnostics"][0]["details"],
        "and with the same details"
    );

    let edge = accept(
        &application,
        &id,
        json!([add_default_orbital("s", (100000.0, -100000.0))]),
    )?;
    assert_eq!(
        edge["outcome"], "ok",
        "the bound itself is accepted: {edge}"
    );
    Ok(())
}

#[test]
fn non_finite_values_are_refused_in_the_domain() -> TestResult {
    let origin = Point::new(0.0, 0.0).map_err(|error| format!("{error:?}"))?;
    // A lobe of the given size, angle, fill and colour, at the origin, as the domain stores it.
    let stored = |size: f64, angle_deg: f64, fill: OrbitalFill, color: Option<&str>| Orbital {
        orbital: OrbitalKind::Lobe,
        position: origin,
        size,
        angle_deg,
        fill,
        color: color.map(str::to_owned),
    };
    for (name, kind) in ORBITAL_KINDS {
        for angle in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let refusal = Orbital::new(kind, origin, 20.0, angle, OrbitalFill::Open, None).err();
            assert_eq!(
                refusal,
                Some(EditError::OrbitalInvalid),
                "{name} at {angle} is refused"
            );
            let code = refusal
                .as_ref()
                .and_then(EditError::scene_error)
                .map(SceneError::code);
            assert_eq!(
                code,
                Some("orbital_invalid"),
                "{name} at {angle} reports the scene code orbital_invalid"
            );
        }
        for size in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 3.99, 200.01] {
            let refusal = Orbital::new(kind, origin, size, 0.0, OrbitalFill::Open, None).err();
            assert_eq!(
                refusal,
                Some(EditError::OrbitalInvalid),
                "{name} with size {size} is refused"
            );
        }
    }

    let turned = Orbital::new(
        OrbitalKind::Lobe,
        origin,
        20.0,
        360.0,
        OrbitalFill::Open,
        None,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        turned.angle_deg.to_bits(),
        0.0f64.to_bits(),
        "360 is stored as positive zero"
    );
    assert_eq!(
        stored(20.0, 360.0, OrbitalFill::Open, None).validate(),
        Err(EditError::OrbitalInvalid),
        "a stored angle of 360 is refused, not normalised"
    );
    assert_eq!(
        stored(20.0, -0.0, OrbitalFill::Open, None).validate(),
        Err(EditError::OrbitalInvalid),
        "a stored negative zero is refused"
    );
    assert_eq!(
        Orbital::new(
            OrbitalKind::Dxy,
            origin,
            20.0,
            0.0,
            OrbitalFill::Shaded,
            None
        )
        .err(),
        Some(EditError::OrbitalInvalid),
        "a shaded dxy is refused"
    );
    assert_eq!(
        Orbital::new(
            OrbitalKind::Lobe,
            origin,
            20.0,
            0.0,
            OrbitalFill::Shaded,
            None
        )
        .map(|orbital| orbital.fill),
        Ok(OrbitalFill::Shaded),
        "a shaded lobe is allowed"
    );
    assert_eq!(
        stored(20.0, 0.0, OrbitalFill::Open, Some("#abcdef")).validate(),
        Err(EditError::OrbitalInvalid),
        "a colour that is not canonical is refused"
    );
    assert_eq!(
        stored(4.0, 0.0, OrbitalFill::Open, None).validate(),
        Ok(()),
        "the smallest size is accepted"
    );
    assert_eq!(
        stored(200.0, 0.0, OrbitalFill::Open, None).validate(),
        Ok(()),
        "the largest size is accepted"
    );
    Ok(())
}

#[test]
fn transforms_turn_and_mirror_orbitals_about_the_pivot() -> TestResult {
    // A quarter turn is exact: (10, 20) about the origin goes to (-20, 10), and its angle to 90. The
    // size is kept.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, orbital) = document_with(
        &application,
        add_orbital("lobe", (10.0, 20.0), 30.0, 0.0, "open", Value::Null),
    )?;
    let turned = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [orbital]}),
            json!({"type": "rotate", "degrees": 90})
        )]),
    )?;
    assert_eq!(turned["outcome"], "ok", "{turned}");
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(angle_of(&object)?, 90.0, "a quarter turn adds 90: {object}");
    assert_eq!(
        position_of(&object)?,
        (-20.0, 10.0),
        "the nucleus turns too"
    );
    assert_eq!(
        size_of_object(&object)?,
        30.0,
        "the size never changes: {object}"
    );

    // A free angle is accepted: the angle is 37, and the nucleus follows the rotation matrix.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, orbital) = document_with(
        &application,
        add_orbital("lobe", (10.0, 20.0), 30.0, 0.0, "open", Value::Null),
    )?;
    let rotated = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [orbital]}),
            json!({"type": "rotate", "degrees": 37})
        )]),
    )?;
    assert_eq!(rotated["outcome"], "ok", "rotate 37 is accepted: {rotated}");
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(angle_of(&object)?, 37.0, "a turn of 37 stores 37: {object}");
    let (sin, cos) = 37f64.to_radians().sin_cos();
    let (x, y) = position_of(&object)?;
    assert!(
        (x - (10.0 * cos - 20.0 * sin)).abs() < 1e-9
            && (y - (10.0 * sin + 20.0 * cos)).abs() < 1e-9,
        "the nucleus moves by the clockwise rotation of 37 degrees: {object}"
    );

    // A whole turn keeps the angle bit for bit, and the nucleus does not move.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, orbital) = document_with(
        &application,
        add_orbital("lobe", (10.0, 20.0), 30.0, 0.1, "open", Value::Null),
    )?;
    let whole = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [orbital]}),
            json!({"type": "rotate", "degrees": 360})
        )]),
    )?;
    assert_eq!(whole["outcome"], "ok", "{whole}");
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        angle_of(&object)?.to_bits(),
        0.1f64.to_bits(),
        "a turn of 360 leaves 0.1 bit for bit: {object}"
    );
    assert_eq!(position_of(&object)?, (10.0, 20.0), "{object}");

    // Mirrors: across a horizontal axis a becomes 180 - a, across a vertical axis it becomes -a.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, orbital) = document_with(
        &application,
        add_orbital("lobe", (10.0, 20.0), 30.0, 30.0, "open", Value::Null),
    )?;
    let horizontal = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [orbital]}),
            json!({"type": "reflect_horizontal"})
        )]),
    )?;
    assert_eq!(horizontal["outcome"], "ok", "{horizontal}");
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        angle_of(&object)?,
        150.0,
        "reflect_horizontal of 30 is 150: {object}"
    );
    assert_eq!(
        position_of(&object)?,
        (10.0, -20.0),
        "the nucleus mirrors too"
    );

    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, orbital) = document_with(
        &application,
        add_orbital("lobe", (10.0, 20.0), 30.0, 30.0, "open", Value::Null),
    )?;
    let vertical = edit(
        &application,
        &id,
        json!([transform_command(
            json!({"objects": [orbital]}),
            json!({"type": "reflect_vertical"})
        )]),
    )?;
    assert_eq!(vertical["outcome"], "ok", "{vertical}");
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        angle_of(&object)?,
        330.0,
        "reflect_vertical of 30 is 330: {object}"
    );
    assert_eq!(position_of(&object)?, (-10.0, 20.0), "{object}");

    // The plan lists every orbital in scope, in ID order, after the symbols, including one that the
    // pivot holds still.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_orbital("lobe", (0.0, 0.0), 20.0, 0.0, "open", Value::Null),
            add_orbital("p", (10.0, 20.0), 20.0, 0.0, "open", Value::Null),
            add_symbol("plus", (5.0, 5.0), 0.0, Value::Null),
        ]),
    )?;
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    let [stationary, moved] = orbitals.as_slice() else {
        return Err("expected two orbitals".into());
    };
    let symbols = ids_of_kind(&application, &id, "symbol")?;
    let symbol = only(&symbols, "symbol")?.clone();
    let plan = call(
        &application,
        "document.transform_plan",
        json!({
            "document_id": id,
            "selection": {"objects": [stationary, moved, symbol]},
            "pivot": {"x": 0, "y": 0},
            "transform": {"type": "rotate", "degrees": 90},
        }),
    )?;
    assert_eq!(plan["outcome"], "ok", "{plan}");
    let planned = plan["result"]["orbitals"]
        .as_array()
        .ok_or("the plan has no orbitals list")?;
    let [first, second] = planned.as_slice() else {
        return Err(format!("both orbitals are planned, the stationary one too: {plan}").into());
    };
    assert_eq!(
        first["object"],
        stationary.as_str(),
        "the stationary orbital is listed first, in ID order: {plan}"
    );
    assert_eq!(
        first["before"]["position"],
        json!({"x": 0.0, "y": 0.0}),
        "{first}"
    );
    assert_eq!(
        first["after"]["position"],
        json!({"x": 0.0, "y": 0.0}),
        "an orbital at the pivot is listed and stays put: {first}"
    );
    assert_eq!(first["after"]["angle_deg"], 90.0, "{first}");
    assert_eq!(second["object"], moved.as_str(), "{plan}");
    assert_eq!(
        second["after"]["position"],
        json!({"x": -20.0, "y": 10.0}),
        "{second}"
    );
    assert_eq!(second["before"]["angle_deg"], 0.0, "{second}");
    assert_eq!(
        plan["result"]["symbols"].as_array().map(Vec::len),
        Some(1),
        "the symbol is planned beside the orbitals: {plan}"
    );

    // An orbital-only transform never changes the stereo of the drawing.
    let orbital_only = call(
        &application,
        "document.transform_plan",
        json!({
            "document_id": id,
            "selection": {"objects": [stationary, moved]},
            "pivot": {"x": 0, "y": 0},
            "transform": {"type": "rotate", "degrees": 90},
        }),
    )?;
    assert_eq!(orbital_only["outcome"], "ok", "{orbital_only}");
    assert_eq!(
        orbital_only["result"]["drawing_stereo_may_change"], false,
        "an orbital-only rotation keeps the stereo of the drawing: {orbital_only}"
    );
    Ok(())
}

#[test]
fn moves_and_arrangement_translate_orbitals_once() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}},
            add_orbital("lobe", (10.0, 20.0), 20.0, 0.0, "open", Value::Null),
            add_orbital("p", (30.0, 40.0), 20.0, 0.0, "open", Value::Null),
        ]),
    )?;
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    let [first, second] = orbitals.as_slice() else {
        return Err("expected two orbitals".into());
    };

    accept(
        &application,
        &id,
        json!([{"op": "move_objects", "objects": [first], "delta": {"x": 5, "y": -5}}]),
    )?;
    assert_eq!(
        position_of(&scene_object(&application, &id, first)?)?,
        (15.0, 15.0),
        "move_objects translates an orbital by its delta"
    );
    assert_eq!(
        position_of(&scene_object(&application, &id, second)?)?,
        (30.0, 40.0),
        "an orbital outside the move keeps its nucleus"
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
        "an orbital in a union move is translated once, not once per listing"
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

    // align_left moves each unit's left edge to the leftmost one; an orbital's edge is its nucleus.
    accept(
        &application,
        &id,
        json!([{"op": "arrange_objects", "objects": [first, second], "mode": "align_left"}]),
    )?;
    assert_eq!(
        position_of(&scene_object(&application, &id, first)?)?,
        (15.0, 15.0),
        "the leftmost orbital stays"
    );
    assert_eq!(
        position_of(&scene_object(&application, &id, second)?)?,
        (15.0, 43.0),
        "align_left moves the other orbital's nucleus to the same x"
    );

    // align_right: an orbital's edge is its nucleus whatever its size, so the other nucleus moves to
    // the rightmost one, and both end at x 100.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_orbital("s", (0.0, 0.0), 10.0, 0.0, "open", Value::Null),
            add_orbital("s", (100.0, 0.0), 40.0, 0.0, "open", Value::Null),
        ]),
    )?;
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    let [left, right] = orbitals.as_slice() else {
        return Err("expected two orbitals".into());
    };
    accept(
        &application,
        &id,
        json!([{"op": "arrange_objects", "objects": [left, right], "mode": "align_right"}]),
    )?;
    assert_eq!(
        position_of(&scene_object(&application, &id, left)?)?,
        (100.0, 0.0),
        "the smaller orbital moves to the rightmost nucleus, whatever its size"
    );
    assert_eq!(
        position_of(&scene_object(&application, &id, right)?)?,
        (100.0, 0.0),
        "the rightmost orbital stays"
    );
    Ok(())
}

#[test]
fn selection_tree_and_references_treat_orbitals_as_objects() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_line((0.0, 0.0), (10.0, 0.0)),
            add_default_orbital("s", (50.0, 50.0))
        ]),
    )?;
    let lines = ids_of_kind(&application, &id, "graphic")?;
    let line = only(&lines, "graphic")?.clone();
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    let orbital = only(&orbitals, "orbital")?.clone();

    // The scope lists an orbital among the objects and nothing else.
    let scope = call(
        &application,
        "document.selection_scope",
        json!({"document_id": id, "selection": {"objects": [orbital]}}),
    )?;
    assert_eq!(scope["outcome"], "ok", "{scope}");
    assert_eq!(
        scope["result"]["effective"],
        json!({"objects": [orbital], "graphics": [], "positions": []}),
        "an orbital is in objects only: {scope}"
    );

    accept(
        &application,
        &id,
        json!([{"op": "group", "objects": [line, orbital]}]),
    )?;
    let groups = ids_of_kind(&application, &id, "group")?;
    let group = only(&groups, "group")?.clone();
    let snapshot = document_snapshot(&application, &id)?;
    assert_eq!(
        find_object(&snapshot, &orbital)?["parent"],
        json!(group),
        "grouping makes the group the orbital's parent"
    );
    accept(
        &application,
        &id,
        json!([{"op": "ungroup", "group": group}]),
    )?;
    let snapshot = document_snapshot(&application, &id)?;
    assert_eq!(
        find_object(&snapshot, &orbital)?["parent"],
        Value::Null,
        "ungrouping returns the orbital to the page"
    );

    accept(
        &application,
        &id,
        json!([{"op": "reorder", "object": orbital, "index": 0}]),
    )?;
    let snapshot = document_snapshot(&application, &id)?;
    let roots = snapshot["document"]["scene"]["roots"]
        .as_array()
        .ok_or("the scene has no roots")?;
    assert_eq!(
        roots.first(),
        Some(&json!(orbital)),
        "reorder moves the orbital among its siblings: {snapshot}"
    );

    // A surviving reference keeps the orbital: deleting it is refused until the reference goes.
    accept(
        &application,
        &id,
        json!([{"op": "add_reference", "source": line, "target": {"kind": "object", "id": orbital}}]),
    )?;
    let blocked = edit(
        &application,
        &id,
        json!([{"op": "delete_objects", "objects": [orbital], "mode": "object_only"}]),
    )?;
    assert_refusal(&blocked, "invalid_command", "reference_in_use");
    accept(
        &application,
        &id,
        json!([{"op": "remove_reference", "source": line, "target": {"kind": "object", "id": orbital}}]),
    )?;
    accept(
        &application,
        &id,
        json!([{"op": "delete_objects", "objects": [orbital], "mode": "object_only"}]),
    )?;
    assert!(
        ids_of_kind(&application, &id, "orbital")?.is_empty(),
        "a deleted orbital is gone from the scene"
    );
    Ok(())
}

#[test]
fn svg_draws_each_kind_as_its_geometry_says() -> TestResult {
    for (name, _) in ORBITAL_KINDS {
        for angle in ANGLES {
            for (colour, paint, tint) in COLOURS {
                let directory = tempfile::tempdir()?;
                let application = app(directory.path());
                let colour_value = colour.map_or(Value::Null, Value::from);
                let (id, _) = document_with(
                    &application,
                    add_orbital(name, (100.0, 200.0), 20.0, angle, "filled", colour_value),
                )?;
                let drawing = export_svg(&application, &id)?;
                let label = format!("{name} at {angle} in {colour:?}");
                let blocks = orbital_blocks(&drawing);
                let [block] = blocks.as_slice() else {
                    return Err(format!(
                        "{label}: expected one orbital group, found {}",
                        blocks.len()
                    )
                    .into());
                };
                let expected =
                    expected_paths(name, "filled", (paint, tint), (100.0, 200.0), 20.0, angle)?;
                assert_orbital_block(block, paint, &expected, &label)?;
            }
        }
    }
    Ok(())
}

#[test]
fn fill_matrix_paints_parts_as_lead_3_says() -> TestResult {
    for (name, _) in ORBITAL_KINDS {
        for fill in ["open", "filled", "shaded"] {
            if fill == "shaded" && !SHADED_NAMES.contains(&name) {
                continue;
            }
            for (colour, paint, tint) in COLOURS {
                let directory = tempfile::tempdir()?;
                let application = app(directory.path());
                let colour_value = colour.map_or(Value::Null, Value::from);
                let (id, _) = document_with(
                    &application,
                    add_orbital(name, (100.0, 200.0), 20.0, 0.0, fill, colour_value),
                )?;
                let drawing = export_svg(&application, &id)?;
                let label = format!("{name} {fill} in {colour:?}");
                let blocks = orbital_blocks(&drawing);
                let [block] = blocks.as_slice() else {
                    return Err(format!(
                        "{label}: expected one orbital group, found {}",
                        blocks.len()
                    )
                    .into());
                };
                let expected =
                    expected_paths(name, fill, (paint, tint), (100.0, 200.0), 20.0, 0.0)?;
                assert_orbital_block(block, paint, &expected, &label)?;
            }
        }
    }
    Ok(())
}

#[test]
fn render_scene_lays_out_each_orbital_as_the_svg_draws_it() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    let specs = [
        ("s", 20.0, 0.0, "open", Value::Null),
        ("oval", 60.0, 30.0, "filled", json!("#00FF00")),
        ("lobe", 100.0, 0.0, "shaded", Value::Null),
        ("p", 140.0, 90.0, "shaded", json!("#FF0000")),
        ("hybrid_plus", 180.0, 0.0, "filled", json!("#123456")),
        ("hybrid_minus", 220.0, 90.0, "open", Value::Null),
        ("dz2_plus", 260.0, 0.0, "filled", Value::Null),
        ("dz2_minus", 300.0, 30.0, "filled", json!("#00FF00")),
        ("dxy", 340.0, 45.0, "open", json!("#FF0000")),
    ];
    let commands: Vec<Value> = specs
        .iter()
        .map(|(name, x, angle, fill, colour)| {
            add_orbital(name, (*x, 40.0), 20.0, *angle, fill, colour.clone())
        })
        .collect();
    accept(&application, &id, Value::Array(commands))?;

    let reply = render_reply(&application, &id)?;
    let mut laid_out = Vec::new();
    let objects = reply["result"]["layout"]["objects"]
        .as_array()
        .ok_or("the layout has no objects")?;
    for object in objects {
        if object["kind"] == "orbital" {
            laid_out.push(object);
        }
    }
    assert_eq!(laid_out.len(), 9, "every orbital is laid out: {reply}");
    assert!(
        !not_laid_out(&reply)?.contains(&"scene_object".to_owned()),
        "an orbital is drawn, so it is never listed as not laid out: {reply}"
    );

    let drawing = export_svg(&application, &id)?;
    let blocks = orbital_blocks(&drawing);
    assert_eq!(blocks.len(), 9, "the SVG draws every orbital: {drawing}");
    for ((object, block), (name, x, angle, fill, colour)) in
        laid_out.iter().zip(&blocks).zip(&specs)
    {
        let label = format!("the {name} orbital at {x}");
        assert_eq!(
            object["color"], *colour,
            "{label}: the layout keeps the stored colour"
        );
        let (paint, tint) = paint_and_tint(colour.as_str())?;
        let expected = expected_paths(name, fill, (paint, tint), (*x, 40.0), 20.0, *angle)?;
        let mut wanted = Vec::new();
        for (d, shown) in &expected {
            wanted.push((d.clone(), layout_fill(shown, paint, tint)?.to_owned(), 1.0));
        }
        assert_eq!(layout_paths(object)?, wanted, "{label}: the layout's paths");
        assert_orbital_block(block, paint, &expected, &label)?;
    }
    Ok(())
}

#[test]
fn orbital_view_box_holds_the_hull_plus_half_a_point() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, _) = document_with(
        &application,
        add_orbital("lobe", (100.0, 200.0), 20.0, 0.0, "open", Value::Null),
    )?;
    let drawing = export_svg(&application, &id)?;

    // The lobe's curves reach x 89 to 111 and y 180 to 200 in page points, so the view box is that box
    // grown by half the 1 pt stroke. The path data is the exact text the geometry gives.
    assert_eq!(
        svg_view_box(&drawing)?,
        [88.5, 179.5, 23.0, 21.0],
        "{drawing}"
    );
    let blocks = orbital_blocks(&drawing);
    let [block] = blocks.as_slice() else {
        return Err(format!("expected one orbital group, found {}", blocks.len()).into());
    };
    let [path] = block.elements.as_slice() else {
        return Err("a lobe is one path".into());
    };
    assert_eq!(
        attribute_text(path, "d")?,
        "M 100 200 C 89 194 92 180 100 180 C 108 180 111 194 100 200 Z",
        "the lobe's path data"
    );
    assert_eq!(attribute_text(path, "fill")?, "none", "{path}");
    Ok(())
}

#[test]
fn orbital_only_drawings_are_not_empty_and_export_to_png_and_pdf() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_orbital("s", (50.0, 50.0), 20.0, 0.0, "open", Value::Null),
            add_orbital(
                "lobe",
                (120.0, 80.0),
                20.0,
                90.0,
                "filled",
                json!("#00FF00")
            ),
        ]),
    )?;

    let reply = svg_reply(&application, &id, json!({}))?;
    assert_eq!(
        reply["loss_report"],
        json!([]),
        "an orbital-only drawing reports no loss: {reply}"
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
    let ink = union_box(
        ink_box(&parts_of("s", 20.0)?, (50.0, 50.0), 0.0),
        ink_box(&parts_of("lobe", 20.0)?, (120.0, 80.0), 90.0),
    );
    assert_view_box(view_box, ink, "two orbitals")?;

    let png = picture(&application, &id, "png", PNG_SIGNATURE, "chemifree-png-1")?;
    assert!(!png.is_empty(), "the PNG has bytes");
    let pdf = picture(&application, &id, "pdf", PDF_SIGNATURE, "chemifree-pdf-1")?;
    assert!(!pdf.is_empty(), "the PDF has bytes");
    Ok(())
}

#[test]
fn an_orbital_region_frames_its_ink() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            add_orbital("dz2_minus", (50.0, 50.0), 20.0, 0.0, "open", Value::Null),
            add_orbital("s", (300.0, 300.0), 20.0, 0.0, "open", Value::Null),
        ]),
    )?;
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    let [near, far] = orbitals.as_slice() else {
        return Err("expected two orbitals".into());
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
    // The drawing still holds both orbitals in scene order, and the view box leaves the other outside.
    let blocks = orbital_blocks(content);
    let [block, _other] = blocks.as_slice() else {
        return Err(format!(
            "the region draws {} orbital groups, not two: {content}",
            blocks.len()
        )
        .into());
    };
    let expected = expected_paths(
        "dz2_minus",
        "open",
        ("#000000", "#B3B3B3"),
        (50.0, 50.0),
        20.0,
        0.0,
    )?;
    assert_orbital_block(block, "#000000", &expected, "the selected orbital is drawn")?;

    // The region is the view box, which is exactly the ink of the selected orbital.
    let view_box = svg_view_box(content)?;
    assert_view_box(
        view_box,
        ink_box(&parts_of("dz2_minus", 20.0)?, (50.0, 50.0), 0.0),
        "the region",
    )?;
    let [x, y, width, height] = view_box;
    let (far_x, far_y) = position_of(&scene_object(&application, &id, far)?)?;
    assert!(
        far_x > x + width || far_y > y + height,
        "the unselected orbital at ({far_x}, {far_y}) lies outside the region: {view_box:?}"
    );
    Ok(())
}

#[test]
fn orbitals_are_page_units_in_the_cell_their_ink_overlaps() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            page_grid(200.0, 200.0, 2, 1),
            add_orbital("s", (100.0, 100.0), 20.0, 0.0, "open", Value::Null),
            // The nucleus lies inside cell 0's printable rectangle, but the ring reaches past its
            // right edge at 180, so this orbital is not a member: its ink decides, not its nucleus.
            add_orbital("s", (178.0, 100.0), 20.0, 0.0, "open", Value::Null),
            add_orbital("s", (500.0, 500.0), 20.0, 0.0, "open", Value::Null),
        ]),
    )?;
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    let [inside, crossing, outside] = orbitals.as_slice() else {
        return Err("expected three orbitals".into());
    };
    let reply = render_reply(&application, &id)?;
    let pages = &reply["result"]["pages"];
    assert_eq!(
        cell(pages, 0)?["members"],
        json!([{"object": inside}]),
        "the orbital whose ink lies inside cell 0's printable rectangle is a member: {reply}"
    );
    assert_eq!(
        cell(pages, 0)?["crossing"],
        json!([{"object": crossing}]),
        "the orbital whose ink crosses the printable edge is crossing: {reply}"
    );
    assert_eq!(cell(pages, 1)?["members"], json!([]), "{reply}");
    assert_eq!(cell(pages, 1)?["crossing"], json!([]), "{reply}");
    assert_eq!(
        pages["off_grid"],
        json!([{"object": outside}]),
        "the orbital whose ink lies over no cell is off grid: {reply}"
    );
    Ok(())
}

#[test]
fn page_move_and_duplicate_carry_orbitals() -> TestResult {
    // Move: the orbital changes cell and keeps its size, angle, fill and colour.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, orbital) = page_with_orbital(&application)?;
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
    let object = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        position_of(&object)?,
        (100.0 + dx, 100.0),
        "page_move translates the orbital by the cell offset: {object}"
    );
    assert_eq!(size_of_object(&object)?, 20.0, "{object}");
    assert_eq!(angle_of(&object)?, 30.0, "{object}");
    assert_eq!(object["fill"], "filled", "{object}");
    assert_eq!(object["color"], "#FF0000", "{object}");

    // Duplicate: the original stays, and a copy with a fresh id lands one cell over.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, orbital) = page_with_orbital(&application)?;
    let reply = render_reply(&application, &id)?;
    let dx = cell_left(&reply["result"]["pages"], 1)? - cell_left(&reply["result"]["pages"], 0)?;
    let expected_revision = revision(&application, &id)?;
    let copied = call(
        &application,
        "document.page_duplicate",
        json!({"document_id": id, "expected_revision": expected_revision, "from": 0, "to": 1}),
    )?;
    assert_eq!(copied["outcome"], "ok", "{copied}");
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    assert_eq!(
        orbitals.len(),
        2,
        "the duplicate adds one orbital: {orbitals:?}"
    );
    let original = scene_object(&application, &id, &orbital)?;
    assert_eq!(
        position_of(&original)?,
        (100.0, 100.0),
        "the original stays: {original}"
    );
    let copy_id = orbitals
        .iter()
        .find(|candidate| **candidate != orbital)
        .cloned()
        .ok_or("the duplicate has no id")?;
    let copy = scene_object(&application, &id, &copy_id)?;
    assert_eq!(
        position_of(&copy)?,
        (100.0 + dx, 100.0),
        "the copy lands one cell over: {copy}"
    );
    assert_eq!(copy["orbital"], "lobe", "{copy}");
    assert_eq!(size_of_object(&copy)?, 20.0, "{copy}");
    assert_eq!(angle_of(&copy)?, 30.0, "{copy}");
    assert_eq!(copy["fill"], "filled", "{copy}");
    assert_eq!(copy["color"], "#FF0000", "{copy}");
    Ok(())
}

#[test]
fn clipboard_v10_carries_orbitals_and_refuses_what_v10_does_not_allow() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let source = create(&application)?;
    accept(
        &application,
        &source,
        json!([
            add_line((0.0, 0.0), (10.0, 0.0)),
            add_orbital("lobe", (10.0, 20.0), 30.0, 30.0, "filled", json!("#FF0000")),
            add_symbol("radical", (30.0, 40.0), 0.0, Value::Null),
        ]),
    )?;
    let graphics = ids_of_kind(&application, &source, "graphic")?;
    let line = only(&graphics, "graphic")?.clone();
    let orbitals = ids_of_kind(&application, &source, "orbital")?;
    let orbital = only(&orbitals, "orbital")?.clone();
    let symbols = ids_of_kind(&application, &source, "symbol")?;
    let radical = only(&symbols, "symbol")?.clone();

    // A copy of an orbital writes version 10 and exactly its record.
    let copy = payload_of(&copy_scene(&application, &source, &[orbital.as_str()])?)?;
    assert_eq!(copy["version"], 10, "{copy}");
    assert_eq!(
        copy["objects"],
        json!([{
            "kind": "orbital",
            "id": orbital,
            "orbital": "lobe",
            "position": {"x": 10.0, "y": 20.0},
            "size": 30.0,
            "angle_deg": 30.0,
            "fill": "filled",
            "color": "#FF0000",
        }]),
        "a copy of an orbital writes exactly its record: {copy}"
    );

    // A copy with a graphic writes version 10 too, and the graphic carries its three keys.
    let mixed = payload_of(&copy_scene(
        &application,
        &source,
        &[line.as_str(), orbital.as_str()],
    )?)?;
    assert_eq!(mixed["version"], 10, "{mixed}");
    let graphic = payload_object(&mixed, &line)?;
    for key in ["line_width_pt", "arrow", "style"] {
        assert!(
            has_key(&graphic, key),
            "a v10 graphic carries {key}: {graphic}"
        );
        assert_eq!(
            graphic[key],
            Value::Null,
            "{key} is null for an unstyled graphic"
        );
    }

    // A copy of symbols alone still writes version 9.
    let symbol_copy = payload_of(&copy_scene(&application, &source, &[radical.as_str()])?)?;
    assert_eq!(symbol_copy["version"], 9, "{symbol_copy}");

    // A paste takes fresh ids, applies the offset, and reports no losses.
    let target = create(&application)?;
    let pasted = paste(&application, &target, &copy, (100.0, 50.0))?;
    assert_eq!(pasted["outcome"], "ok", "{pasted}");
    assert_eq!(pasted["loss_report"], json!([]), "{pasted}");
    let mapping = pasted["result"]["mapping"]["objects"]
        .as_array()
        .ok_or("the paste maps no objects")?;
    let entry = mapping
        .iter()
        .find(|entry| entry["source"] == orbital.as_str())
        .ok_or("the paste maps no orbital")?;
    let target_id = entry["target"].as_str().ok_or("a mapping has no target")?;
    assert_ne!(target_id, orbital.as_str(), "a paste takes fresh ids");
    let object = find_object(&pasted["result"]["snapshot"], target_id)?;
    assert_eq!(object["kind"], "orbital", "{object}");
    assert_eq!(
        position_of(&object)?,
        (110.0, 70.0),
        "the offset is applied: {object}"
    );
    assert_eq!(size_of_object(&object)?, 30.0, "{object}");
    assert_eq!(angle_of(&object)?, 30.0, "{object}");
    assert_eq!(object["fill"], "filled", "{object}");
    assert_eq!(object["color"], "#FF0000", "{object}");

    // A refused paste changes nothing, and names the rule that it broke.
    let refused = [
        (
            "an orbital in a version 9 payload",
            with_version(&copy, 9),
            "clipboard_fragment_invalid",
        ),
        (
            "a size of 300",
            with_field(&copy, &orbital, "size", json!(300.0))?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a shaded dxy",
            with_fields(
                &copy,
                &orbital,
                &[("orbital", json!("dxy")), ("fill", json!("shaded"))],
            )?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "an angle of 360",
            with_field(&copy, &orbital, "angle_deg", json!(360.0))?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a colour that is not canonical",
            with_field(&copy, &orbital, "color", json!("#abcdef"))?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "an orbital without its fill",
            without_field(&copy, &orbital, "fill")?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 11 payload",
            with_version(&copy, 11),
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
    let version_nine = paste(&application, &target, &with_version(&copy, 9), (0.0, 0.0))?;
    assert_eq!(
        version_nine["diagnostics"][0]["message"], "Orbitals require clipboard v10.",
        "the version 9 refusal names its rule: {version_nine}"
    );
    Ok(())
}

#[test]
fn orbitals_carry_no_chemistry() -> TestResult {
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

    // The chemistry an orbital could touch: atoms with their charge and radical, the valence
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
            add_orbital("p", (0.0, 10.0), 20.0, 0.0, "shaded", Value::Null),
            add_orbital(
                "dz2_plus",
                (15.0, 10.0),
                20.0,
                0.0,
                "filled",
                json!("#FF0000")
            ),
        ]),
    )?;
    let after = chemistry(&application)?;
    assert_eq!(
        after, before,
        "a p orbital beside an atom and a dz2 orbital beside another change no charge, radical, valence, formula or layout"
    );

    // A selection of orbitals alone holds no atoms, so the formula has nothing to count.
    let orbitals = ids_of_kind(&application, &id, "orbital")?;
    let refused = call(
        &application,
        "chem.properties",
        json!({
            "document_id": id,
            "scope": "selection",
            "selection": {"objects": orbitals, "atoms": [], "bonds": []},
            "property": "formula",
        }),
    )?;
    assert_eq!(
        refused["diagnostics"][0]["code"], "empty_scope",
        "an orbital-only selection gives the no-atoms refusal: {refused}"
    );
    Ok(())
}

#[test]
fn codecs_report_orbitals_as_scene_objects_and_write_the_orbital_free_output() -> TestResult {
    for format in ["mol", "sdf", "smiles", "cdxml", "cdx"] {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let plain = create(&application)?;
        accept(&application, &plain, molecule_then(Vec::new()))?;
        let decorated = create(&application)?;
        accept(
            &application,
            &decorated,
            molecule_then(vec![add_orbital(
                "s",
                (7.5, 10.0),
                20.0,
                0.0,
                "open",
                Value::Null,
            )]),
        )?;
        let orbitals = ids_of_kind(&application, &decorated, "orbital")?;
        let orbital = only(&orbitals, "orbital")?.clone();

        // The orbital-free output is the reference. A format that asks consent for a loss gets its
        // consent; a format that reports the loss without asking gets its reply as it is.
        let reference = export_accepting_losses(&application, export_parameters(format, &plain))?;
        let content = reference["result"]["content"].clone();
        let decorated_export =
            export_accepting_losses(&application, export_parameters(format, &decorated))?;
        let path = source_path(format, &orbital);
        let reports_orbital = decorated_export["loss_report"]
            .as_array()
            .is_some_and(|losses| {
                losses.iter().any(|loss| {
                    loss["feature"] == "scene_object" && loss["source_path"] == path.as_str()
                })
            });
        assert!(
            reports_orbital,
            "{format} reports a scene_object loss at {path}: {decorated_export}"
        );
        assert_eq!(
            decorated_export["outcome"], "partial",
            "{format}: {decorated_export}"
        );
        assert_eq!(
            decorated_export["result"]["content"], content,
            "{format}: the orbital changes none of the output"
        );
    }
    Ok(())
}

#[test]
fn catalog_lists_the_orbital_commands_as_executable_rows() -> TestResult {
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
    for command in ["add_orbital", "update_orbital"] {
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
    for command in ["add_orbital", "update_orbital"] {
        assert!(
            carried.contains(&json!(command)),
            "scene_tree is carried out by {command}: {scene_tree}"
        );
    }
    Ok(())
}
