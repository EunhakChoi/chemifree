//! Graphic style (P36 S2a) through the public contract. `set_graphic_style` stores a stroke colour,
//! a dash and a fill as one undoable transaction command on every graphic shape. The snapshot and
//! `render.scene` carry `style` on each graphic, the SVG drawing and the picture exports paint it,
//! the scene clipboard writes it in version 8 only, and a style changes no chemistry or codec
//! output.

use std::error::Error;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::{Application, transport_base64};
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::pdf::KrillaPdfWriter;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::raster::ResvgRasterizer;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec, V2000Codec};
use serde_json::{Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The graphic shapes, in the order `add_shape` creates them as `s2` in a fresh document.
const SHAPES: [&str; 6] = ["line", "arrow", "rectangle", "ellipse", "polygon", "spline"];
/// The shapes whose interior a fill paints.
const CLOSED: [&str; 3] = ["rectangle", "ellipse", "polygon"];
/// Colours that are not canonical opaque `#RRGGBB` with uppercase hex digits.
const NON_CANONICAL_COLOURS: [&str; 7] = [
    "#abcdef",
    "#00ff00",
    "#ABC",
    "#AABBCCDD",
    "black",
    "var(--foreground)",
    "",
];
/// The one-pixel PNG that the image target embeds.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";
/// The bytes that every PNG file starts with.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// The bytes that every PDF file starts with.
const PDF_SIGNATURE: &[u8] = b"%PDF-";
/// The picture formats, each with its signature and the model id that its export reports.
const PICTURES: [(&str, &[u8], &str); 2] = [
    ("png", PNG_SIGNATURE, "chemifree-png-1"),
    ("pdf", PDF_SIGNATURE, "chemifree-pdf-1"),
];
/// The end of a `<line` element that a 2 pt dashed stroke draws: 6 pt dashes, 4 pt gaps, butt caps.
const DASHED_AT_2_PT: &str = r#" stroke-dasharray="6 4" stroke-linecap="butt"/>"#;

/// An application with the codecs, image decoder, rasterizer and PDF writer that the graphic,
/// scene and export operations attach.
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
        &format!("style-{number}"),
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

/// The id of the first scene object of `kind` in document `id`.
fn id_of_kind(application: &App, id: &str, kind: &str) -> TestResult<String> {
    let document = document_snapshot(application, id)?;
    let objects = document["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the scene has no objects")?;
    let found = objects
        .iter()
        .find(|candidate| candidate["kind"] == kind)
        .ok_or_else(|| format!("the scene has no {kind} object"))?;
    Ok(found["id"]
        .as_str()
        .ok_or("the scene object has no id")?
        .to_owned())
}

/// Every coordinate of `points`, an array of `{x, y}` objects, in order.
fn flat_points(points: &Value) -> TestResult<Vec<f64>> {
    let mut numbers = Vec::new();
    for point in points.as_array().ok_or("the points are not an array")? {
        numbers.push(point["x"].as_f64().ok_or("a point has no x")?);
        numbers.push(point["y"].as_f64().ok_or("a point has no y")?);
    }
    Ok(numbers)
}

/// The coordinates of graphic `object` in document `id`, in order.
fn points_of(application: &App, id: &str, object: &str) -> TestResult<Vec<f64>> {
    flat_points(&scene_object(application, id, object)?["points"])
}

/// The add command of a line from (0, 0) to (10, 0).
fn line_command() -> Value {
    json!({"op": "add_graphic", "shape": "line", "points": [{"x": 0, "y": 0}, {"x": 10, "y": 0}]})
}

/// The add command of a straight arrow from `from` to `to`.
fn straight(from: (f64, f64), to: (f64, f64)) -> Value {
    json!({"op": "add_graphic", "shape": "arrow", "points": [{"x": from.0, "y": from.1}, {"x": to.0, "y": to.1}]})
}

/// The add command of a spline through (0, 0), (0, 10), (10, 10) and (10, 0).
fn spline_command() -> Value {
    json!({"op": "add_spline", "points": [{"x": 0, "y": 0}, {"x": 0, "y": 10}, {"x": 10, "y": 10}, {"x": 10, "y": 0}]})
}

/// The add command of one graphic of `shape`, one of `SHAPES`, in a fresh document.
fn add_shape(shape: &str) -> Value {
    match shape {
        "line" => line_command(),
        "arrow" => straight((0.0, 0.0), (20.0, 0.0)),
        "spline" => spline_command(),
        "polygon" => {
            json!({"op": "add_polygon", "vertices": [{"x": 0, "y": 20}, {"x": 10, "y": 20}, {"x": 5, "y": 30}]})
        }
        other => {
            json!({"op": "add_graphic", "shape": other, "points": [{"x": 0, "y": 0}, {"x": 10, "y": 10}]})
        }
    }
}

/// The add command of a one-pixel PNG image with a 10 pt square size.
fn image_command() -> Value {
    json!({"op": "add_image", "mime_type": "image/png", "data_base64": PNG, "origin": {"x": 0, "y": 90}, "size_pt": {"x": 10, "y": 10}})
}

/// The add command of a caption with one plain run.
fn caption_command() -> Value {
    json!({"op": "add_caption", "anchor": {"x": 40, "y": 50}, "alignment": "center", "runs": [{"text": "A", "script": "baseline", "weight": "normal", "style": "normal", "font": "serif", "size_pt": null, "color": null, "underline": false, "shadow": false, "outline": false}]})
}

/// An arrow appearance as the wire writes it.
fn arrow_style(start: &str, end: &str, variant: &str) -> Value {
    json!({"start": start, "end": end, "variant": variant})
}

/// The transaction command that sets `object`'s arrow to `arrow`. `null` restores the default.
fn set_arrow(object: &str, arrow: Value) -> Value {
    json!({"op": "set_graphic_arrow", "object": object, "arrow": arrow})
}

/// The transaction command that sets `object`'s stroke width.
fn set_width(object: &str, width: f64) -> Value {
    json!({"op": "set_graphic_line_width", "object": object, "line_width_pt": width})
}

/// The transaction command that sets `object`'s style. `null` restores the default.
fn set_style(object: &str, wire_style: Value) -> Value {
    json!({"op": "set_graphic_style", "object": object, "style": wire_style})
}

/// A style as the wire writes it: a colour or null, a dash name, and a fill or null.
fn style(color: Value, dash: &str, fill: Value) -> Value {
    json!({"color": color, "dash": dash, "fill": fill})
}

/// The transaction command that renames the document, used to show that a refusal is atomic.
fn rename(title: &str) -> Value {
    json!({"op": "rename", "title": title})
}

/// Asserts that `reply` refuses with diagnostic `code` and, in its details, `reason`.
fn assert_refusal(reply: &Value, code: &str, reason: &str) {
    assert_eq!(reply["diagnostics"][0]["code"], code, "{reply}");
    assert_eq!(
        reply["diagnostics"][0]["details"]["reason"], reason,
        "{reply}"
    );
}

/// Asserts that a transaction which sets `wire_style` on a fresh `shape` is refused as a whole: the
/// rename before the style is rolled back, and the document stays as it was.
fn assert_style_refused(shape: &str, wire_style: Value) -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(&application, &id, json!([add_shape(shape)]))?;
    let before = application.document(&id)?;
    let reply = edit(
        &application,
        &id,
        json!([rename("rollback"), set_style("s2", wire_style.clone())]),
    )?;
    let label = format!("{shape} with {wire_style}");
    assert_refusal(&reply, "invalid_command", "graphic_style_invalid");
    assert_eq!(
        reply["diagnostics"][0]["details"]["command_index"], 1,
        "{label}: {reply}"
    );
    assert_eq!(
        application.document(&id)?,
        before,
        "{label}: a refused transaction changes nothing"
    );
    Ok(())
}

/// Asserts that each graphic in `expected` stores its style, as the snapshot of document `id`
/// reports it.
fn assert_styles(application: &App, id: &str, expected: &[(&str, Value)]) -> TestResult {
    for (object, expected_style) in expected {
        assert_eq!(
            scene_object(application, id, object)?["style"],
            *expected_style,
            "{object} keeps its style"
        );
    }
    Ok(())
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

/// Creates a document, applies `commands` to it, copies `ids`, and returns the clipboard payload.
fn payload_after(application: &App, commands: Value, ids: &[&str]) -> TestResult<Value> {
    let id = create(application)?;
    accept(application, &id, commands)?;
    payload_of(&copy_scene(application, &id, ids)?)
}

/// The graphic objects of `objects`, an array of scene or layout objects.
fn graphics(objects: &Value) -> TestResult<Vec<&Value>> {
    let objects = objects.as_array().ok_or("the objects are not an array")?;
    Ok(objects
        .iter()
        .filter(|object| object["kind"] == "graphic")
        .collect())
}

/// The graphic objects of a clipboard payload.
fn graphic_payloads(payload: &Value) -> TestResult<Vec<&Value>> {
    graphics(&payload["objects"])
}

/// The graphic `id` of a clipboard payload.
fn payload_graphic(payload: &Value, id: &str) -> TestResult<Value> {
    let graphic = graphic_payloads(payload)?
        .into_iter()
        .find(|object| object["id"] == id)
        .ok_or_else(|| format!("the payload has no graphic {id}"))?;
    Ok(graphic.clone())
}

/// Whether the JSON object `value` has `key`, even when the key's value is null.
fn has_key(value: &Value, key: &str) -> bool {
    value
        .as_object()
        .is_some_and(|fields| fields.contains_key(key))
}

/// A copy of `payload` whose graphic `id` has `key` set to `value`.
fn with_field(payload: &Value, id: &str, key: &str, value: Value) -> TestResult<Value> {
    let mut changed = payload.clone();
    payload_graphic_fields(&mut changed, id)?.insert(key.to_owned(), value);
    Ok(changed)
}

/// A copy of `payload` without `key` on its graphic `id`.
fn without_field(payload: &Value, id: &str, key: &str) -> TestResult<Value> {
    let mut changed = payload.clone();
    payload_graphic_fields(&mut changed, id)?.remove(key);
    Ok(changed)
}

/// A copy of `payload` at clipboard version `version`.
fn with_version(payload: &Value, version: u64) -> Value {
    let mut changed = payload.clone();
    changed["version"] = json!(version);
    changed
}

/// The fields of the graphic `id` in a clipboard payload, so that a test can change one of them.
fn payload_graphic_fields<'a>(
    payload: &'a mut Value,
    id: &str,
) -> TestResult<&'a mut serde_json::Map<String, Value>> {
    let objects = payload["objects"]
        .as_array_mut()
        .ok_or("the payload has no objects")?;
    let object = objects
        .iter_mut()
        .find(|object| object["id"] == id)
        .ok_or_else(|| format!("the payload has no graphic {id}"))?;
    object
        .as_object_mut()
        .ok_or("a payload object is not a JSON object".into())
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

/// The `render.scene` reply of document `id`, which must be ok.
fn render_reply(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(application, "render.scene", json!({"document_id": id}))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply)
}

/// The laid-out graphic `object` of a `render.scene` reply.
fn layout_graphic<'a>(reply: &'a Value, object: &str) -> TestResult<&'a Value> {
    let objects = reply["result"]["layout"]["objects"]
        .as_array()
        .ok_or("the layout has no objects")?;
    objects
        .iter()
        .find(|candidate| candidate["kind"] == "graphic" && candidate["id"] == object)
        .ok_or_else(|| format!("the layout has no graphic {object}").into())
}

/// The SVG export reply of document `id`, which must be ok.
fn svg_reply(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(
        application,
        "document.export",
        json!({"format": "svg", "document_id": id}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply)
}

/// The SVG drawing of document `id`, which `document.export` must accept.
fn export_svg(application: &App, id: &str) -> TestResult<String> {
    let reply = svg_reply(application, id)?;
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

/// The lines of `svg` that start with `element`, such as `<line`. Each SVG element is one line.
fn elements<'a>(svg: &'a str, element: &str) -> Vec<&'a str> {
    svg.lines()
        .filter(|line| line.starts_with(element))
        .collect()
}

/// The only element of `found`, which must hold exactly one.
fn sole(found: Vec<&str>) -> TestResult<&str> {
    match found.as_slice() {
        [only] => Ok(*only),
        other => Err(format!("expected one element, found {other:?}").into()),
    }
}

/// The group that `graphic_block` writes around a graphic stroked in `colour` at `width` pt.
fn group_line(colour: &str, width: &str) -> String {
    format!(
        r#"<g fill="none" stroke="{colour}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round">"#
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

/// Whether an export reply lists a `scene_object` loss, which is how the graphic is reported.
fn has_scene_object_loss(reply: &Value) -> bool {
    reply["loss_report"]
        .as_array()
        .is_some_and(|losses| losses.iter().any(|loss| loss["feature"] == "scene_object"))
}

/// Every chemistry and interchange output that a graphic could reach, as its format, outcome,
/// content and loss report. Each must still report the graphic as a `scene_object` loss.
fn chemistry_outputs(application: &App, id: &str) -> TestResult<Vec<(&'static str, Value)>> {
    let requests = [
        (
            "smiles",
            json!({"format": "smiles", "document_id": id, "style": "recorded"}),
        ),
        (
            "mol",
            json!({"format": "mol", "records": [{"document_id": id}]}),
        ),
        (
            "sdf",
            json!({"format": "sdf", "records": [{"document_id": id}]}),
        ),
        ("cdxml", json!({"format": "cdxml", "document_id": id})),
        ("cdx", json!({"format": "cdx", "document_id": id})),
    ];
    let mut outputs = Vec::new();
    for (format, parameters) in requests {
        let reply = export_accepting_losses(application, parameters)?;
        assert!(
            has_scene_object_loss(&reply),
            "{format} must still report the graphic as a scene_object loss: {reply}"
        );
        outputs.push((
            format,
            json!({
                "outcome": reply["outcome"],
                "content": reply["result"]["content"],
                "loss_report": reply["loss_report"],
            }),
        ));
    }
    Ok(outputs)
}

#[test]
fn new_graphics_report_a_null_style() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            {"op": "add_graphic", "shape": "line", "points": [{"x": 0, "y": 0}, {"x": 10, "y": 0}]},
            {"op": "add_graphic", "shape": "rectangle", "points": [{"x": 0, "y": 20}, {"x": 10, "y": 30}]},
            {"op": "add_graphic", "shape": "ellipse", "points": [{"x": 0, "y": 40}, {"x": 10, "y": 50}]},
            straight((0.0, 60.0), (20.0, 60.0)),
            {"op": "add_polygon", "vertices": [{"x": 0, "y": 70}, {"x": 10, "y": 70}, {"x": 5, "y": 80}]},
            spline_command()
        ]),
    )?;
    let snapshot = document_snapshot(&application, &id)?;
    let objects = graphics(&snapshot["document"]["scene"]["objects"])?;
    let shapes: Vec<&str> = objects
        .iter()
        .filter_map(|object| object["shape"].as_str())
        .collect();
    assert_eq!(
        shapes,
        ["line", "rectangle", "ellipse", "arrow", "polygon", "spline"]
    );
    for object in &objects {
        assert!(
            has_key(object, "style"),
            "the graphic has no style key: {object}"
        );
        assert_eq!(object["style"], Value::Null, "{object}");
    }

    let reply = render_reply(&application, &id)?;
    let laid_out = graphics(&reply["result"]["layout"]["objects"])?;
    assert_eq!(
        laid_out.len(),
        shapes.len(),
        "every graphic is laid out: {reply}"
    );
    for object in &laid_out {
        assert!(
            has_key(object, "style"),
            "the layout graphic has no style key: {object}"
        );
        assert_eq!(object["style"], Value::Null, "{object}");
    }
    Ok(())
}

#[test]
fn each_shape_stores_its_style() -> TestResult {
    for shape in SHAPES {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = create(&application)?;
        accept(&application, &id, json!([add_shape(shape)]))?;
        let mut stored = vec![style(json!("#1A2B3C"), "dashed", Value::Null)];
        if CLOSED.contains(&shape) {
            stored.push(style(Value::Null, "dotted", json!("#00FF00")));
        }
        stored.push(style(json!("#000000"), "solid", Value::Null));
        for expected in stored {
            accept(
                &application,
                &id,
                json!([set_style("s2", expected.clone())]),
            )?;
            let object = scene_object(&application, &id, "s2")?;
            assert_eq!(object["style"], expected, "{shape} stores {expected}");
        }
    }
    Ok(())
}

#[test]
fn invalid_styles_refuse_atomically() -> TestResult {
    for shape in SHAPES {
        for colour in NON_CANONICAL_COLOURS {
            assert_style_refused(shape, style(json!(colour), "solid", Value::Null))?;
        }
    }
    let fills = [
        ("rectangle", "#abcdef"),
        ("ellipse", "#abcdef"),
        ("polygon", "#abcdef"),
        ("line", "#00FF00"),
        ("arrow", "#00FF00"),
        ("spline", "#00FF00"),
    ];
    for (shape, fill) in fills {
        assert_style_refused(shape, style(Value::Null, "solid", json!(fill)))?;
    }
    Ok(())
}

#[test]
fn targets_keep_their_refusals() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            line_command(),
            {"op": "add_polygon", "vertices": [{"x": 0, "y": 20}, {"x": 10, "y": 20}, {"x": 5, "y": 30}]},
            image_command(),
            caption_command(),
            {"op": "group", "objects": ["s2", "s3"]}
        ]),
    )?;
    let image = id_of_kind(&application, &id, "image")?;
    let caption = id_of_kind(&application, &id, "caption")?;
    let group = id_of_kind(&application, &id, "group")?;
    let fill = style(Value::Null, "dashed", json!("#00FF00"));
    let cases = [
        ("s1", "object_kind_mismatch"),
        (group.as_str(), "object_kind_mismatch"),
        (image.as_str(), "object_kind_mismatch"),
        (caption.as_str(), "object_kind_mismatch"),
        ("s999", "object_unknown"),
    ];
    let before = application.document(&id)?;
    for (target, reason) in cases {
        let reply = edit(
            &application,
            &id,
            json!([rename("rollback"), set_style(target, fill.clone())]),
        )?;
        assert_refusal(&reply, "invalid_command", reason);
        assert_eq!(
            application.document(&id)?,
            before,
            "{target} with {reason}: a refused transaction changes nothing"
        );
    }
    Ok(())
}

#[test]
fn malformed_style_objects_are_refused_on_the_wire() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([straight((0.0, 0.0), (20.0, 0.0))]),
    )?;
    let before = application.document(&id)?;
    let malformed = [
        json!({"op": "set_graphic_style", "object": "s2"}),
        json!({"op": "set_graphic_style", "object": "s2", "style": {"dash": "solid", "fill": null}}),
        json!({"op": "set_graphic_style", "object": "s2", "style": {"color": null, "fill": null}}),
        json!({"op": "set_graphic_style", "object": "s2", "style": {"color": null, "dash": "solid"}}),
        json!({"op": "set_graphic_style", "object": "s2", "style": {"color": null, "dash": "solid", "fill": null, "opacity": 0.5}}),
        json!({"op": "set_graphic_style", "object": "s2", "style": {"color": null, "dash": "dash_dot", "fill": null}}),
        json!({"op": "set_graphic_style", "object": "s2", "style": {"color": 255, "dash": "solid", "fill": null}}),
    ];
    for command in malformed {
        let reply = edit(
            &application,
            &id,
            json!([rename("rollback"), command.clone()]),
        )?;
        assert_eq!(reply["outcome"], "error", "{command}: {reply}");
        assert_eq!(
            reply["diagnostics"][0]["code"], "invalid_request",
            "{command}: {reply}"
        );
        assert!(
            reply["diagnostics"][0]["details"]["reason"].is_null(),
            "{command}: a wire refusal has no reason: {reply}"
        );
        assert_eq!(
            application.document(&id)?,
            before,
            "{command}: a refused request changes nothing"
        );
    }
    Ok(())
}

#[test]
fn replacement_normalisation_and_no_op() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            {"op": "add_graphic", "shape": "rectangle", "points": [{"x": 0, "y": 0}, {"x": 10, "y": 10}]},
            straight((0.0, 20.0), (20.0, 20.0))
        ]),
    )?;
    accept(
        &application,
        &id,
        json!([set_style(
            "s2",
            style(json!("#FF0000"), "dashed", json!("#00FF00"))
        )]),
    )?;
    let replacement = style(Value::Null, "dotted", Value::Null);
    accept(
        &application,
        &id,
        json!([set_style("s2", replacement.clone())]),
    )?;
    assert_eq!(
        scene_object(&application, &id, "s2")?["style"],
        replacement,
        "a whole replacement keeps none of the old style"
    );

    let current = revision(&application, &id)?;
    let repeated = edit(
        &application,
        &id,
        json!([set_style("s2", replacement.clone())]),
    )?;
    assert_eq!(repeated["outcome"], "ok", "{repeated}");
    assert_eq!(
        revision(&application, &id)?,
        current,
        "an unchanged style creates no revision"
    );

    let explicit_default = style(Value::Null, "solid", Value::Null);
    let fresh = edit(
        &application,
        &id,
        json!([set_style("s3", explicit_default.clone())]),
    )?;
    assert_eq!(fresh["outcome"], "ok", "{fresh}");
    assert_eq!(
        revision(&application, &id)?,
        current,
        "the explicit default over a null style is a no-op"
    );
    assert_eq!(
        scene_object(&application, &id, "s3")?["style"],
        Value::Null,
        "the explicit default is stored as null"
    );

    accept(
        &application,
        &id,
        json!([set_style("s2", explicit_default.clone())]),
    )?;
    assert_eq!(
        revision(&application, &id)?,
        current + 1,
        "the explicit default over a styled graphic is one change"
    );
    assert_eq!(
        scene_object(&application, &id, "s2")?["style"],
        Value::Null,
        "the explicit default over a styled graphic stores null"
    );

    accept(
        &application,
        &id,
        json!([set_style(
            "s2",
            style(json!("#0000FF"), "solid", Value::Null)
        )]),
    )?;
    accept(&application, &id, json!([set_style("s2", Value::Null)]))?;
    assert_eq!(
        scene_object(&application, &id, "s2")?["style"],
        Value::Null,
        "a null style over a styled graphic stores null"
    );
    assert_eq!(
        revision(&application, &id)?,
        current + 3,
        "each accepted change is one revision"
    );
    Ok(())
}

#[test]
fn history_and_replay() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([straight((0.0, 0.0), (20.0, 0.0))]),
    )?;
    let edited = style(json!("#FF0000"), "dashed", Value::Null);
    accept(&application, &id, json!([set_style("s2", edited.clone())]))?;
    let after_edit = revision(&application, &id)?;

    let undone = history(&application, "history.undo", &id, after_edit)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    assert_eq!(
        scene_object(&application, &id, "s2")?["style"],
        Value::Null,
        "undo restores the previous null style"
    );
    assert_eq!(
        revision(&application, &id)?,
        after_edit + 1,
        "undo is one revision"
    );

    let redone = history(&application, "history.redo", &id, after_edit + 1)?;
    assert_eq!(redone["outcome"], "ok", "{redone}");
    assert_eq!(
        scene_object(&application, &id, "s2")?["style"],
        edited,
        "redo restores the edited style"
    );
    assert_eq!(
        revision(&application, &id)?,
        after_edit + 2,
        "redo is one revision"
    );

    let current = after_edit + 2;
    let replayed = style(json!("#00FF00"), "dotted", Value::Null);
    let parameters = json!({
        "document_id": id,
        "expected_revision": current,
        "commands": [set_style("s2", replayed.clone())],
    });
    let first = send(
        &application,
        "style-replayed",
        "document.transaction",
        parameters.clone(),
    )?;
    assert_eq!(first["outcome"], "ok", "{first}");
    let replay = send(
        &application,
        "style-replayed",
        "document.transaction",
        parameters,
    )?;
    assert_eq!(
        replay, first,
        "a repeated request id replays its first reply"
    );
    assert_eq!(
        revision(&application, &id)?,
        current + 1,
        "a replayed request creates no revision"
    );
    assert_eq!(scene_object(&application, &id, "s2")?["style"], replayed);

    let other = json!({
        "document_id": id,
        "expected_revision": current,
        "commands": [set_style("s2", style(json!("#0000FF"), "solid", Value::Null))],
    });
    let reused = send(
        &application,
        "style-replayed",
        "document.transaction",
        other,
    )?;
    assert_eq!(reused["outcome"], "error", "{reused}");
    assert_eq!(
        reused["diagnostics"][0]["code"], "request_id_reused",
        "{reused}"
    );
    assert_eq!(
        scene_object(&application, &id, "s2")?["style"],
        replayed,
        "a reused request id changes nothing"
    );
    assert_eq!(revision(&application, &id)?, current + 1);
    Ok(())
}

#[test]
fn geometry_edits_keep_the_style() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            line_command(),
            spline_command(),
            {"op": "add_polygon", "vertices": [{"x": 0, "y": 20}, {"x": 10, "y": 20}, {"x": 5, "y": 30}]},
            {"op": "add_graphic", "shape": "rectangle", "points": [{"x": 0, "y": 40}, {"x": 10, "y": 50}]}
        ]),
    )?;
    let styles = [
        ("s2", style(json!("#FF0000"), "dashed", Value::Null)),
        ("s3", style(json!("#0000FF"), "dotted", Value::Null)),
        ("s4", style(Value::Null, "dashed", json!("#00FF00"))),
        ("s5", style(json!("#1A2B3C"), "solid", json!("#ABCDEF"))),
    ];
    let commands: Vec<Value> = styles
        .iter()
        .map(|(object, value)| set_style(object, value.clone()))
        .collect();
    accept(&application, &id, Value::Array(commands))?;
    assert_styles(&application, &id, &styles)?;

    let steps = [
        (
            json!([{"op": "update_graphic_points", "object": "s2", "points": [{"x": 0, "y": 5}, {"x": 30, "y": 5}]}]),
            vec!["s2"],
        ),
        (
            json!([{"op": "update_spline_points", "object": "s3", "points": [{"x": 0, "y": 60}, {"x": 5, "y": 70}, {"x": 15, "y": 70}, {"x": 20, "y": 60}]}]),
            vec!["s3"],
        ),
        (
            json!([{"op": "update_polygon_vertices", "object": "s4", "vertices": [{"x": 0, "y": 80}, {"x": 12, "y": 80}, {"x": 6, "y": 92}]}]),
            vec!["s4"],
        ),
        (
            json!([{"op": "move_objects", "objects": ["s2", "s3", "s4", "s5"], "delta": {"x": 3, "y": 4}}]),
            vec!["s2", "s3", "s4", "s5"],
        ),
        (
            json!([{"op": "transform_selection", "selection": {"objects": ["s5"]}, "pivot": {"x": 0, "y": 0}, "transform": {"type": "rotate", "degrees": 90}}]),
            vec!["s5"],
        ),
    ];
    for (commands, moved) in steps {
        let mut before = Vec::new();
        for object in &moved {
            before.push(points_of(&application, &id, object)?);
        }
        accept(&application, &id, commands)?;
        for (object, original) in moved.iter().zip(&before) {
            assert_ne!(
                &points_of(&application, &id, object)?,
                original,
                "{object} must move for the edit to be a geometry edit"
            );
        }
        assert_styles(&application, &id, &styles)?;
    }

    accept(
        &application,
        &id,
        json!([{"op": "group", "objects": ["s2", "s3"]}]),
    )?;
    assert_styles(&application, &id, &styles)?;
    let group = id_of_kind(&application, &id, "group")?;
    accept(
        &application,
        &id,
        json!([{"op": "ungroup", "group": group}]),
    )?;
    assert_styles(&application, &id, &styles)?;
    accept(
        &application,
        &id,
        json!([{"op": "reorder", "object": "s5", "index": 0}]),
    )?;
    assert_styles(&application, &id, &styles)?;
    Ok(())
}

#[test]
fn svg_paints_the_style() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([straight((0.0, 0.0), (20.0, 0.0)), set_width("s2", 2.0)]),
    )?;
    let plain = export_svg(&application, &id)?;
    assert!(
        plain.contains(&group_line("#000000", "2")),
        "a null style draws its stroke in #000000: {plain}"
    );
    let plain_head = sole(elements(&plain, "<polygon"))?;
    assert!(
        plain_head.ends_with(r##" fill="#000000"/>"##),
        "a null style fills its head in #000000: {plain_head}"
    );

    accept(
        &application,
        &id,
        json!([set_style(
            "s2",
            style(json!("#FF0000"), "dashed", Value::Null)
        )]),
    )?;
    let styled = export_svg(&application, &id)?;
    assert!(
        styled.contains(&group_line("#FF0000", "2")),
        "the stored colour replaces the group stroke: {styled}"
    );
    assert!(
        sole(elements(&styled, "<line"))?.ends_with(DASHED_AT_2_PT),
        "the shaft is dashed with butt caps: {styled}"
    );
    let head = sole(elements(&styled, "<polygon"))?;
    assert!(
        head.ends_with(r##" fill="#FF0000"/>"##) && !head.contains("stroke-dasharray"),
        "a head takes the colour as its fill and stays solid: {head}"
    );
    assert_eq!(
        svg_view_box(&styled)?,
        svg_view_box(&plain)?,
        "a style leaves the view box as it was"
    );

    accept(&application, &id, json!([set_style("s2", Value::Null)]))?;
    assert_eq!(
        export_svg(&application, &id)?,
        plain,
        "a null style draws the plain drawing again"
    );

    for (width, dash, suffix) in [
        (
            0.1,
            "dashed",
            r#" stroke-dasharray="0.5 0.5" stroke-linecap="butt"/>"#,
        ),
        (0.1, "dotted", r#" stroke-dasharray="0 0.5"/>"#),
        (
            1.234,
            "dashed",
            r#" stroke-dasharray="3.7 2.47" stroke-linecap="butt"/>"#,
        ),
    ] {
        accept(
            &application,
            &id,
            json!([
                set_width("s2", width),
                set_style("s2", style(Value::Null, dash, Value::Null))
            ]),
        )?;
        let drawing = export_svg(&application, &id)?;
        let shaft = sole(elements(&drawing, "<line"))?;
        assert!(
            shaft.ends_with(suffix),
            "{dash} at {width} pt uses the floored lengths: {shaft}"
        );
    }

    let retro = create(&application)?;
    accept(
        &application,
        &retro,
        json!([
            straight((0.0, 0.0), (20.0, 0.0)),
            set_width("s2", 2.0),
            set_arrow("s2", arrow_style("none", "none", "retrosynthetic")),
            set_style("s2", style(Value::Null, "dashed", Value::Null))
        ]),
    )?;
    let retro_drawing = export_svg(&application, &retro)?;
    let shafts = elements(&retro_drawing, "<line");
    assert_eq!(
        shafts.len(),
        2,
        "a retrosynthetic arrow has two shafts: {retro_drawing}"
    );
    for shaft in shafts {
        assert!(shaft.ends_with(DASHED_AT_2_PT), "{shaft} is dashed");
    }
    let chevron = sole(elements(&retro_drawing, "<polyline"))?;
    assert!(
        !chevron.contains("stroke-dasharray"),
        "the open chevron stays solid: {chevron}"
    );

    let spline_doc = create(&application)?;
    accept(
        &application,
        &spline_doc,
        json!([
            spline_command(),
            set_width("s2", 1.0),
            set_style("s2", style(Value::Null, "dotted", Value::Null))
        ]),
    )?;
    let spline_drawing = export_svg(&application, &spline_doc)?;
    let path = sole(elements(&spline_drawing, "<path"))?;
    assert!(
        path.ends_with(r#" stroke-dasharray="0 2"/>"#),
        "a dot of a 1 pt spline is 0 pt long with a 2 pt gap: {path}"
    );
    assert!(
        !path.contains("stroke-linecap"),
        "a dot keeps the group's round caps: {path}"
    );

    for (shape, element) in [
        ("rectangle", "<rect"),
        ("ellipse", "<ellipse"),
        ("polygon", "<polygon"),
    ] {
        let closed = create(&application)?;
        accept(
            &application,
            &closed,
            json!([
                add_shape(shape),
                set_style("s2", style(Value::Null, "solid", json!("#00FF00")))
            ]),
        )?;
        let drawing = export_svg(&application, &closed)?;
        let filled = sole(elements(&drawing, element))?;
        assert!(
            filled.ends_with(r##" fill="#00FF00"/>"##),
            "a {shape} paints its fill: {filled}"
        );
    }
    Ok(())
}

#[test]
fn render_scene_carries_the_style() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([straight((0.0, 0.0), (20.0, 0.0)), spline_command()]),
    )?;
    accept(
        &application,
        &id,
        json!([set_arrow("s2", arrow_style("none", "none", "equilibrium"))]),
    )?;

    let before = render_reply(&application, &id)?;
    assert_eq!(before["model_id"], "chemifree-scene-10", "{before}");
    assert_eq!(before["result"]["model"], "chemifree-scene-10", "{before}");
    let marks = layout_graphic(&before, "s2")?["marks"].clone();
    let svg = svg_reply(&application, &id)?;
    assert_eq!(svg["model_id"], "chemifree-svg-11", "{svg}");
    let mut plain = Vec::new();
    for (format, signature, model) in PICTURES {
        plain.push(picture(&application, &id, format, signature, model)?);
    }

    let styled = style(json!("#FF0000"), "dashed", Value::Null);
    accept(&application, &id, json!([set_style("s2", styled.clone())]))?;
    let after = render_reply(&application, &id)?;
    let graphic = layout_graphic(&after, "s2")?;
    assert_eq!(
        graphic["style"], styled,
        "the layout carries the stored style"
    );
    assert_eq!(
        scene_object(&application, &id, "s2")?["style"],
        styled,
        "the snapshot carries the same style"
    );
    assert_eq!(
        graphic["marks"], marks,
        "a style leaves the marks of the graphic as they were"
    );
    let styled_svg = svg_reply(&application, &id)?;
    assert_eq!(styled_svg["model_id"], "chemifree-svg-11", "{styled_svg}");

    for ((format, signature, model), before_bytes) in PICTURES.into_iter().zip(plain) {
        let bytes = picture(&application, &id, format, signature, model)?;
        assert_ne!(
            bytes, before_bytes,
            "{format}: the styled picture differs from the null-style one"
        );
    }
    Ok(())
}

#[test]
fn clipboard_version_follows_the_style() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let plain = payload_after(&application, json!([line_command()]), &["s2"])?;
    let arrowed = payload_after(
        &application,
        json!([
            straight((0.0, 0.0), (20.0, 0.0)),
            set_arrow("s2", arrow_style("none", "full", "single"))
        ]),
        &["s2"],
    )?;
    let styled = payload_after(
        &application,
        json!([
            line_command(),
            set_style("s2", style(json!("#FF0000"), "dashed", Value::Null))
        ]),
        &["s2"],
    )?;
    let mixed = payload_after(
        &application,
        json!([
            line_command(),
            straight((20.0, 0.0), (40.0, 0.0)),
            set_style("s2", style(json!("#FF0000"), "dashed", Value::Null)),
            set_arrow("s3", arrow_style("none", "full", "single"))
        ]),
        &["s2", "s3"],
    )?;
    assert_eq!(plain["version"], 2, "{plain}");
    assert_eq!(arrowed["version"], 7, "{arrowed}");
    assert_eq!(styled["version"], 8, "{styled}");
    assert_eq!(mixed["version"], 8, "{mixed}");

    for payload in [&plain, &arrowed] {
        for object in graphic_payloads(payload)? {
            assert!(
                !has_key(object, "style"),
                "a payload before version 8 has no style key: {object}"
            );
        }
    }
    for object in graphic_payloads(&mixed)? {
        assert!(
            has_key(object, "line_width_pt")
                && has_key(object, "arrow")
                && has_key(object, "style"),
            "every version 8 graphic carries all three keys: {object}"
        );
    }
    assert_eq!(
        payload_graphic(&mixed, "s2")?["style"],
        style(json!("#FF0000"), "dashed", Value::Null),
        "the styled line keeps its style"
    );
    assert_eq!(
        payload_graphic(&mixed, "s2")?["arrow"],
        Value::Null,
        "an unarrowed sibling carries a null arrow"
    );
    assert_eq!(
        payload_graphic(&mixed, "s3")?["style"],
        Value::Null,
        "an unstyled sibling carries a null style"
    );
    assert_eq!(
        payload_graphic(&mixed, "s3")?["arrow"],
        arrow_style("none", "full", "single"),
        "the arrowed sibling keeps its arrow"
    );
    Ok(())
}

#[test]
fn clipboard_v8_paste_restores_styles() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let source = create(&application)?;
    accept(
        &application,
        &source,
        json!([
            {"op": "add_graphic", "shape": "rectangle", "points": [{"x": 0, "y": 0}, {"x": 10, "y": 10}]},
            {"op": "add_graphic", "shape": "ellipse", "points": [{"x": 20, "y": 0}, {"x": 30, "y": 10}]},
            {"op": "add_polygon", "vertices": [{"x": 40, "y": 0}, {"x": 50, "y": 0}, {"x": 45, "y": 10}]},
            spline_command()
        ]),
    )?;
    let styles = [
        ("s2", style(json!("#1A2B3C"), "dotted", json!("#00FF00"))),
        ("s3", style(Value::Null, "dashed", json!("#ABCDEF"))),
        ("s4", style(json!("#FF0000"), "solid", json!("#00FF00"))),
        ("s5", style(json!("#0000FF"), "dashed", Value::Null)),
    ];
    let commands: Vec<Value> = styles
        .iter()
        .map(|(object, value)| set_style(object, value.clone()))
        .collect();
    accept(&application, &source, Value::Array(commands))?;
    let before = document_snapshot(&application, &source)?["document"]["scene"]["objects"].clone();

    let payload = payload_of(&copy_scene(
        &application,
        &source,
        &["s2", "s3", "s4", "s5"],
    )?)?;
    assert_eq!(payload["version"], 8, "{payload}");
    let reply = paste(&application, &source, &payload, (100.0, 50.0))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let mapping = reply["result"]["mapping"]["objects"]
        .as_array()
        .ok_or("the paste maps no objects")?;
    assert_eq!(mapping.len(), styles.len(), "{reply}");
    for (object, expected) in &styles {
        let entry = mapping
            .iter()
            .find(|entry| entry["source"] == *object)
            .ok_or_else(|| format!("the paste maps no {object}"))?;
        let target = entry["target"].as_str().ok_or("a mapping has no target")?;
        assert_ne!(target, *object, "a paste takes fresh ids");
        let pasted = find_object(&reply["result"]["snapshot"], target)?;
        assert_eq!(
            pasted["style"], *expected,
            "{object} pasted as {target} keeps its style"
        );
    }

    let pasted_revision = revision(&application, &source)?;
    let undone = history(&application, "history.undo", &source, pasted_revision)?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    assert_eq!(
        document_snapshot(&application, &source)?["document"]["scene"]["objects"],
        before,
        "one undo removes the paste"
    );
    Ok(())
}

#[test]
fn clipboard_style_key_is_version_gated() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let plain_line = payload_after(&application, json!([line_command()]), &["s2"])?;
    let width_only = payload_after(
        &application,
        json!([line_command(), set_width("s2", 2.0)]),
        &["s2"],
    )?;
    let arrowed = payload_after(
        &application,
        json!([
            straight((0.0, 0.0), (20.0, 0.0)),
            set_arrow("s2", arrow_style("none", "full", "single"))
        ]),
        &["s2"],
    )?;
    let styled = payload_after(
        &application,
        json!([
            line_command(),
            set_style("s2", style(json!("#FF0000"), "dashed", Value::Null))
        ]),
        &["s2"],
    )?;
    assert_eq!(plain_line["version"], 2, "{plain_line}");
    assert_eq!(width_only["version"], 3, "{width_only}");
    assert_eq!(arrowed["version"], 7, "{arrowed}");
    assert_eq!(styled["version"], 8, "{styled}");

    let refused = [
        (
            "a version 2 line with a style key",
            with_field(&plain_line, "s2", "style", Value::Null)?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 7 arrow with a null style key",
            with_field(&arrowed, "s2", "style", Value::Null)?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 8 graphic without its style key",
            without_field(&styled, "s2", "style")?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 8 graphic without its arrow key",
            without_field(&styled, "s2", "arrow")?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 8 style with dash dash_dot",
            with_field(
                &styled,
                "s2",
                "style",
                style(Value::Null, "dash_dot", Value::Null),
            )?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 8 style with colour #ff0000",
            with_field(
                &styled,
                "s2",
                "style",
                style(json!("#ff0000"), "dashed", Value::Null),
            )?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a version 8 fill on a line",
            with_field(
                &styled,
                "s2",
                "style",
                style(Value::Null, "solid", json!("#00FF00")),
            )?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a version 8 all-default style",
            with_field(
                &styled,
                "s2",
                "style",
                style(Value::Null, "solid", Value::Null),
            )?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a version 11 payload",
            with_version(&styled, 11),
            "clipboard_format_unsupported",
        ),
    ];
    let target = create(&application)?;
    let before = application.document(&target)?;
    for (name, payload, reason) in refused {
        let reply = paste(&application, &target, &payload, (0.0, 0.0))?;
        assert_eq!(reply["outcome"], "error", "{name}: {reply}");
        assert_eq!(
            reply["diagnostics"][0]["details"]["reason"], reason,
            "{name}: {reply}"
        );
        assert_eq!(
            application.document(&target)?,
            before,
            "{name}: a refused paste changes the destination"
        );
    }
    for (name, payload) in [
        ("a version 3 payload", width_only),
        ("a version 7 payload", arrowed),
    ] {
        let reply = paste(&application, &target, &payload, (0.0, 0.0))?;
        assert_eq!(reply["outcome"], "ok", "{name} still pastes: {reply}");
    }
    Ok(())
}

#[test]
fn a_style_changes_no_chemistry_or_codec_output() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}},
            {"op": "add_atom", "element": "C", "position": {"x": 26, "y": -15}, "bond_to": {"atom": "a1", "order": "single"}},
            {"op": "add_atom", "element": "O", "position": {"x": 100, "y": 0}},
            straight((40.0, 0.0), (80.0, 0.0)),
            {"op": "add_polygon", "vertices": [{"x": 0, "y": 70}, {"x": 10, "y": 70}, {"x": 5, "y": 80}]},
            spline_command()
        ]),
    )?;
    let outputs = chemistry_outputs(&application, &id)?;
    accept(
        &application,
        &id,
        json!([
            set_style("s2", style(json!("#FF0000"), "dashed", Value::Null)),
            set_style("s3", style(Value::Null, "dotted", json!("#00FF00"))),
            set_style("s4", style(json!("#0000FF"), "solid", Value::Null))
        ]),
    )?;
    assert_eq!(
        chemistry_outputs(&application, &id)?,
        outputs,
        "a style changes no export"
    );
    Ok(())
}
