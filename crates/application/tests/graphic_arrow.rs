//! Graphic arrows (P36 S1a) through the public contract. Every graphic reports its `arrow` key,
//! and `set_graphic_arrow` stores each head and variant as one undoable transaction command. The
//! scene clipboard gates the key by version, `render.scene` and the SVG drawing lay out each mark,
//! and an arrow changes no chemistry or interchange output.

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
/// One laid-out mark: its shape name and its numbers in order.
type Mark = (&'static str, Vec<f64>);
/// A `render.scene` case: its name, the add command of its graphic, the arrow set after the add
/// (when `Some`), and the marks that the layout must list for it, in order.
type Case = (&'static str, Value, Option<Value>, Vec<Mark>);

/// The head kinds that `set_graphic_arrow` takes at either end.
const HEADS: [&str; 5] = ["none", "full", "half_left", "half_right", "open"];
/// The one-pixel PNG that the image tests embed.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";
/// The bytes that every PNG file starts with.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// The bytes that every PDF file starts with.
const PDF_SIGNATURE: &[u8] = b"%PDF-";
/// How far a laid-out number may stray from its expected value, in pt.
const TOLERANCE: f64 = 1e-9;

/// An application with the codecs, decoder and PNG and PDF writers that the export operations
/// attach, so that `document.export` runs for each format these tests read.
fn app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
        .with_image_decoder(EmbeddedPngDecoder)
}

/// `app` with the PNG rasterizer and the bundled-font PDF writer, which the picture exports need.
fn picture_app(directory: &Path) -> App {
    app(directory)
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
        &format!("arrow-{number}"),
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

/// The parts of document `id` that an arrow edit must leave as they are: the chemical graph, the
/// settings, and the scene's roots, instances and references.
fn retained_content(application: &App, id: &str) -> TestResult<Value> {
    let view = serde_json::to_value(application.document(id)?)?;
    let document = &view["document"];
    Ok(json!({
        "atoms": document["atoms"],
        "bonds": document["bonds"],
        "stereo": document["stereo"],
        "settings": document["settings"],
        "roots": document["scene"]["roots"],
        "instances": document["scene"]["instances"],
        "references": document["scene"]["references"],
    }))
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

/// Points as the wire writes them: an array of `{x, y}` objects.
fn points_json(points: &[(f64, f64)]) -> Value {
    Value::Array(
        points
            .iter()
            .map(|(x, y)| json!({"x": x, "y": y}))
            .collect(),
    )
}

/// The add command of a straight arrow from `from` to `to`.
fn straight(from: (f64, f64), to: (f64, f64)) -> Value {
    json!({"op": "add_graphic", "shape": "arrow", "points": points_json(&[from, to])})
}

/// The add command of a spline through four points.
fn spline(points: &[(f64, f64)]) -> Value {
    json!({"op": "add_spline", "points": points_json(points)})
}

/// The add command of the spline that most tests use: (0, 0), (0, 10), (10, 10) and (10, 0).
fn spline_command() -> Value {
    spline(&[(0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0)])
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

/// Asserts that `actual` holds the `expected` numbers, each within `TOLERANCE`.
fn assert_close(actual: &[f64], expected: &[f64], name: &str) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "{name}: {actual:?} against {expected:?}"
    );
    for (left, right) in actual.iter().zip(expected) {
        assert!(
            (left - right).abs() <= TOLERANCE,
            "{name}: {actual:?} against {expected:?}"
        );
    }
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

/// The v7 clipboard copy of a resonance arrow (s2) and an open-headed spline (s3).
fn arrowed_payload(application: &App) -> TestResult<Value> {
    payload_after(
        application,
        json!([
            straight((0.0, 0.0), (20.0, 0.0)),
            spline_command(),
            set_arrow("s2", arrow_style("none", "none", "resonance")),
            set_arrow("s3", arrow_style("open", "open", "single"))
        ]),
        &["s2", "s3"],
    )
}

/// The graphic objects of a clipboard payload.
fn graphic_payloads(payload: &Value) -> TestResult<Vec<&Value>> {
    let objects = payload["objects"]
        .as_array()
        .ok_or("the payload has no objects")?;
    Ok(objects
        .iter()
        .filter(|object| object["kind"] == "graphic")
        .collect())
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

/// The `layout` that `render.scene` returns for document `id`, with the view box beside it.
fn render_scene(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(application, "render.scene", json!({"document_id": id}))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply["result"].clone())
}

/// One laid-out mark as its shape name and its numbers: a line's two end points, or each point of
/// the other marks in order.
fn mark_numbers(mark: &Value) -> TestResult<Mark> {
    let shape = mark["shape"].as_str().ok_or("a mark has no shape")?;
    let numbers = if shape == "line" {
        let mut ends = Vec::new();
        for key in ["x1", "y1", "x2", "y2"] {
            ends.push(mark[key].as_f64().ok_or("a line has no end")?);
        }
        ends
    } else {
        flat_points(&mark["points"])?
    };
    let name = match shape {
        "line" => "line",
        "head" => "head",
        "open_head" => "open_head",
        "cubic" => "cubic",
        other => return Err(format!("an unknown mark shape {other}").into()),
    };
    Ok((name, numbers))
}

/// The marks that `render.scene` lays out for the graphic `object` of document `id`.
fn graphic_marks(application: &App, id: &str, object: &str) -> TestResult<Vec<Mark>> {
    let scene = render_scene(application, id)?;
    let objects = scene["layout"]["objects"]
        .as_array()
        .ok_or("the layout has no objects")?;
    let graphic = objects
        .iter()
        .find(|candidate| candidate["kind"] == "graphic" && candidate["id"] == object)
        .ok_or_else(|| format!("the layout has no graphic {object}"))?;
    let marks = graphic["marks"]
        .as_array()
        .ok_or("the graphic has no marks")?;
    marks.iter().map(mark_numbers).collect()
}

/// Asserts that `actual` lists the `expected` marks in order, with every number within tolerance.
fn assert_marks(name: &str, actual: &[Mark], expected: &[Mark]) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "{name}: the marks are {actual:?}"
    );
    for ((shape, numbers), (expected_shape, expected_numbers)) in actual.iter().zip(expected) {
        assert_eq!(shape, expected_shape, "{name}: the mark shapes differ");
        assert_close(numbers, expected_numbers, name);
    }
}

/// The SVG drawing of document `id`, which `document.export` must accept.
fn export_svg(application: &App, id: &str) -> TestResult<String> {
    let reply = call(
        application,
        "document.export",
        json!({"format": "svg", "document_id": id}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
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

/// Every chemistry and interchange output that an arrow could reach, as its format, outcome,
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

/// The formula components of document `id`, as `chem.properties` reports them.
fn formula_components(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(
        application,
        "chem.properties",
        json!({"document_id": id, "scope": "molecule", "property": "formula"}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply["result"]["components"].clone())
}

/// The geometry table of `render.scene`: each head and variant on a straight arrow from (0, 0) to
/// (20, 0), the zero-length arrow, and the spline tangents and their fallbacks.
fn geometry_cases() -> Vec<Case> {
    vec![
        (
            "null arrow",
            straight((0.0, 0.0), (20.0, 0.0)),
            None,
            vec![
                ("line", vec![0.0, 0.0, 20.0, 0.0]),
                ("head", vec![20.0, 0.0, 14.0, 3.0, 14.0, -3.0]),
            ],
        ),
        (
            "full head at the end",
            straight((0.0, 0.0), (20.0, 0.0)),
            Some(arrow_style("none", "full", "single")),
            vec![
                ("line", vec![0.0, 0.0, 20.0, 0.0]),
                ("head", vec![20.0, 0.0, 14.0, 3.0, 14.0, -3.0]),
            ],
        ),
        (
            "half left head at the end",
            straight((0.0, 0.0), (20.0, 0.0)),
            Some(arrow_style("none", "half_left", "single")),
            vec![
                ("line", vec![0.0, 0.0, 20.0, 0.0]),
                ("head", vec![20.0, 0.0, 14.0, -3.0, 14.0, 0.0]),
            ],
        ),
        (
            "half right head at the end",
            straight((0.0, 0.0), (20.0, 0.0)),
            Some(arrow_style("none", "half_right", "single")),
            vec![
                ("line", vec![0.0, 0.0, 20.0, 0.0]),
                ("head", vec![20.0, 0.0, 14.0, 3.0, 14.0, 0.0]),
            ],
        ),
        (
            "open head at the end",
            straight((0.0, 0.0), (20.0, 0.0)),
            Some(arrow_style("none", "open", "single")),
            vec![
                ("line", vec![0.0, 0.0, 20.0, 0.0]),
                ("open_head", vec![14.0, 3.0, 20.0, 0.0, 14.0, -3.0]),
            ],
        ),
        (
            "full head at the start",
            straight((0.0, 0.0), (20.0, 0.0)),
            Some(arrow_style("full", "none", "single")),
            vec![
                ("line", vec![0.0, 0.0, 20.0, 0.0]),
                ("head", vec![0.0, 0.0, 6.0, -3.0, 6.0, 3.0]),
            ],
        ),
        (
            "no heads",
            straight((0.0, 0.0), (20.0, 0.0)),
            Some(arrow_style("none", "none", "single")),
            vec![("line", vec![0.0, 0.0, 20.0, 0.0])],
        ),
        (
            "resonance",
            straight((0.0, 0.0), (20.0, 0.0)),
            Some(arrow_style("none", "none", "resonance")),
            vec![
                ("line", vec![0.0, 0.0, 20.0, 0.0]),
                ("head", vec![0.0, 0.0, 6.0, -3.0, 6.0, 3.0]),
                ("head", vec![20.0, 0.0, 14.0, 3.0, 14.0, -3.0]),
            ],
        ),
        (
            "equilibrium",
            straight((0.0, 0.0), (20.0, 0.0)),
            Some(arrow_style("none", "none", "equilibrium")),
            vec![
                ("line", vec![0.0, -1.5, 20.0, -1.5]),
                ("head", vec![20.0, -1.5, 14.0, -4.5, 14.0, -1.5]),
                ("line", vec![0.0, 1.5, 20.0, 1.5]),
                ("head", vec![0.0, 1.5, 6.0, 4.5, 6.0, 1.5]),
            ],
        ),
        (
            "retrosynthetic",
            straight((0.0, 0.0), (20.0, 0.0)),
            Some(arrow_style("none", "none", "retrosynthetic")),
            vec![
                ("line", vec![0.0, -2.0, 17.6, -2.0]),
                ("line", vec![0.0, 2.0, 17.6, 2.0]),
                ("open_head", vec![14.0, 5.0, 20.0, 0.0, 14.0, -5.0]),
            ],
        ),
        (
            "zero-length equilibrium",
            straight((5.0, 5.0), (5.0, 5.0)),
            Some(arrow_style("none", "none", "equilibrium")),
            vec![("line", vec![5.0, 5.0, 5.0, 5.0])],
        ),
        (
            "zero-length full heads",
            straight((5.0, 5.0), (5.0, 5.0)),
            Some(arrow_style("full", "full", "single")),
            vec![("line", vec![5.0, 5.0, 5.0, 5.0])],
        ),
        (
            "spline with full heads at both ends",
            spline(&[(0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0)]),
            Some(arrow_style("full", "full", "single")),
            vec![
                ("cubic", vec![0.0, 0.0, 0.0, 10.0, 10.0, 10.0, 10.0, 0.0]),
                ("head", vec![0.0, 0.0, 3.0, 6.0, -3.0, 6.0]),
                ("head", vec![10.0, 0.0, 13.0, 6.0, 7.0, 6.0]),
            ],
        ),
        (
            "spline start falls back to the second control",
            spline(&[(0.0, 0.0), (0.0, 0.0), (0.0, 10.0), (10.0, 10.0)]),
            Some(arrow_style("open", "open", "single")),
            vec![
                ("cubic", vec![0.0, 0.0, 0.0, 0.0, 0.0, 10.0, 10.0, 10.0]),
                ("open_head", vec![3.0, 6.0, 0.0, 0.0, -3.0, 6.0]),
                ("open_head", vec![4.0, 13.0, 10.0, 10.0, 4.0, 7.0]),
            ],
        ),
        (
            "spline end falls back to the first control",
            spline(&[(0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (10.0, 0.0)]),
            Some(arrow_style("full", "full", "single")),
            vec![
                ("cubic", vec![0.0, 0.0, 5.0, 0.0, 10.0, 0.0, 10.0, 0.0]),
                ("head", vec![0.0, 0.0, 6.0, -3.0, 6.0, 3.0]),
                ("head", vec![10.0, 0.0, 4.0, 3.0, 4.0, -3.0]),
            ],
        ),
        (
            "spline with coincident points has no direction",
            spline(&[(3.0, 3.0); 4]),
            Some(arrow_style("full", "full", "single")),
            vec![("cubic", vec![3.0; 8])],
        ),
        (
            "spline with a null arrow",
            spline(&[(0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0)]),
            None,
            vec![("cubic", vec![0.0, 0.0, 0.0, 10.0, 10.0, 10.0, 10.0, 0.0])],
        ),
    ]
}

#[test]
fn new_graphics_report_a_null_arrow() -> TestResult {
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
    let document = document_snapshot(&application, &id)?;
    let objects = document["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the scene has no objects")?;
    let graphics: Vec<&Value> = objects
        .iter()
        .filter(|object| object["kind"] == "graphic")
        .collect();
    let shapes: Vec<&str> = graphics
        .iter()
        .filter_map(|object| object["shape"].as_str())
        .collect();
    assert_eq!(
        shapes,
        ["line", "rectangle", "ellipse", "arrow", "polygon", "spline"]
    );
    for object in graphics {
        assert!(
            has_key(object, "arrow"),
            "the graphic has no arrow key: {object}"
        );
        assert_eq!(object["arrow"], Value::Null, "{object}");
    }
    Ok(())
}

#[test]
fn each_head_on_each_end_is_stored_for_arrows_and_splines() -> TestResult {
    let shapes = [
        ("arrow", straight((0.0, 0.0), (20.0, 0.0))),
        ("spline", spline_command()),
    ];
    for (shape, add) in shapes {
        for end in ["start", "end"] {
            for head in HEADS {
                let directory = tempfile::tempdir()?;
                let application = app(directory.path());
                let id = create(&application)?;
                accept(
                    &application,
                    &id,
                    json!([
                        add.clone(),
                        {"op": "add_graphic", "shape": "line", "points": [{"x": 0, "y": 20}, {"x": 10, "y": 20}]},
                        {"op": "group", "objects": ["s2", "s3"]},
                        {"op": "add_reference", "source": "s2", "target": {"kind": "object", "id": "s3"}}
                    ]),
                )?;
                let before = scene_object(&application, &id, "s2")?;
                assert_eq!(before["parent"], "s4", "the group is the graphic's parent");
                let retained_before = retained_content(&application, &id)?;
                let revision_before = revision(&application, &id)?;
                let arrow = if end == "start" {
                    arrow_style(head, "none", "single")
                } else {
                    arrow_style("none", head, "single")
                };
                accept(&application, &id, json!([set_arrow("s2", arrow.clone())]))?;
                let after = scene_object(&application, &id, "s2")?;
                let label = format!("{shape} with {head} at its {end}");
                assert_eq!(after["arrow"], arrow, "{label}");
                assert_eq!(
                    retained_content(&application, &id)?,
                    retained_before,
                    "{label}: the chemical graph, settings, roots, instances and references are retained"
                );
                assert_eq!(
                    revision(&application, &id)?,
                    revision_before + 1,
                    "{label}: one revision"
                );
                for field in ["shape", "points", "parent", "line_width_pt"] {
                    assert_eq!(after[field], before[field], "{label}: {field} changed");
                }
            }
        }
    }
    Ok(())
}

#[test]
fn straight_variants_are_stored_with_none_heads() -> TestResult {
    for variant in ["equilibrium", "retrosynthetic", "resonance"] {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = create(&application)?;
        accept(
            &application,
            &id,
            json!([straight((0.0, 0.0), (20.0, 0.0))]),
        )?;
        let style = arrow_style("none", "none", variant);
        accept(&application, &id, json!([set_arrow("s2", style.clone())]))?;
        assert_eq!(
            scene_object(&application, &id, "s2")?["arrow"],
            style,
            "{variant}"
        );
    }
    Ok(())
}

#[test]
fn invalid_arrow_combinations_refuse_atomically() -> TestResult {
    let cases = [
        (
            "spline",
            spline_command(),
            arrow_style("none", "none", "equilibrium"),
        ),
        (
            "spline",
            spline_command(),
            arrow_style("none", "none", "resonance"),
        ),
        (
            "spline",
            spline_command(),
            arrow_style("none", "none", "retrosynthetic"),
        ),
        (
            "arrow",
            straight((0.0, 0.0), (20.0, 0.0)),
            arrow_style("full", "none", "equilibrium"),
        ),
        (
            "arrow",
            straight((0.0, 0.0), (20.0, 0.0)),
            arrow_style("none", "open", "retrosynthetic"),
        ),
        (
            "arrow",
            straight((0.0, 0.0), (20.0, 0.0)),
            arrow_style("none", "full", "resonance"),
        ),
    ];
    for (shape, add, arrow) in cases {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = create(&application)?;
        accept(&application, &id, json!([add]))?;
        let before = application.document(&id)?;
        let reply = edit(
            &application,
            &id,
            json!([rename("rollback"), set_arrow("s2", arrow.clone())]),
        )?;
        let label = format!("{shape} with {arrow}");
        assert_refusal(&reply, "invalid_command", "graphic_arrow_invalid");
        assert_eq!(
            application.document(&id)?,
            before,
            "{label}: a refused transaction changes nothing"
        );
    }
    Ok(())
}

#[test]
fn other_targets_keep_their_refusals() -> TestResult {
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
            {"op": "add_polygon", "vertices": [{"x": 0, "y": 70}, {"x": 10, "y": 70}, {"x": 5, "y": 80}]},
            straight((0.0, 60.0), (20.0, 60.0)),
            image_command(),
            caption_command()
        ]),
    )?;
    let image = id_of_kind(&application, &id, "image")?;
    let caption = id_of_kind(&application, &id, "caption")?;
    let full = arrow_style("none", "full", "single");
    let cases = [
        ("s2", "graphic_command_mismatch", full.clone()),
        ("s2", "graphic_command_mismatch", Value::Null),
        ("s3", "graphic_command_mismatch", full.clone()),
        ("s3", "graphic_command_mismatch", Value::Null),
        ("s4", "graphic_command_mismatch", full.clone()),
        ("s4", "graphic_command_mismatch", Value::Null),
        ("s5", "graphic_command_mismatch", full.clone()),
        ("s5", "graphic_command_mismatch", Value::Null),
        ("s1", "object_kind_mismatch", full.clone()),
        (image.as_str(), "object_kind_mismatch", full.clone()),
        (caption.as_str(), "object_kind_mismatch", full.clone()),
        ("s99", "object_unknown", full.clone()),
    ];
    let before = application.document(&id)?;
    for (target, reason, arrow) in cases {
        let reply = edit(
            &application,
            &id,
            json!([rename("rollback"), set_arrow(target, arrow.clone())]),
        )?;
        assert_refusal(&reply, "invalid_command", reason);
        assert_eq!(
            application.document(&id)?,
            before,
            "{target} with {arrow}: a refused transaction changes nothing"
        );
    }
    Ok(())
}

#[test]
fn unchanged_value_is_a_no_op_and_history_round_trips() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([straight((0.0, 0.0), (20.0, 0.0)), spline_command()]),
    )?;
    let equilibrium = arrow_style("none", "none", "equilibrium");
    accept(
        &application,
        &id,
        json!([set_arrow("s2", equilibrium.clone())]),
    )?;
    let edited = revision(&application, &id)?;
    let edited_document = application.document(&id)?.document;

    let repeated = edit(
        &application,
        &id,
        json!([set_arrow("s2", equilibrium.clone())]),
    )?;
    assert_eq!(repeated["outcome"], "ok", "{repeated}");
    let null_on_null = edit(&application, &id, json!([set_arrow("s3", Value::Null)]))?;
    assert_eq!(null_on_null["outcome"], "ok", "{null_on_null}");
    assert_eq!(
        revision(&application, &id)?,
        edited,
        "an unchanged value creates no revision"
    );
    assert_eq!(
        application.document(&id)?.document,
        edited_document,
        "an unchanged value changes no document content"
    );

    application.undo(&id, None, edited)?;
    assert_eq!(
        scene_object(&application, &id, "s2")?["arrow"],
        Value::Null,
        "undo restores the null arrow"
    );
    let undone = revision(&application, &id)?;
    assert_eq!(undone, edited + 1, "undo is one revision");
    application.redo(&id, None, undone)?;
    assert_eq!(
        scene_object(&application, &id, "s2")?["arrow"],
        equilibrium,
        "redo restores the equilibrium arrow"
    );
    assert_eq!(
        revision(&application, &id)?,
        edited + 2,
        "redo is one revision"
    );

    let resonance = arrow_style("none", "none", "resonance");
    let current = revision(&application, &id)?;
    let parameters = json!({
        "document_id": id,
        "expected_revision": current,
        "commands": [set_arrow("s2", resonance.clone())],
    });
    let first = send(
        &application,
        "replayed",
        "document.transaction",
        parameters.clone(),
    )?;
    assert_eq!(first["outcome"], "ok", "{first}");
    let replay = send(&application, "replayed", "document.transaction", parameters)?;
    assert_eq!(
        replay, first,
        "a repeated request id replays its first reply"
    );
    assert_eq!(
        revision(&application, &id)?,
        current + 1,
        "a replayed request creates no revision"
    );
    assert_eq!(scene_object(&application, &id, "s2")?["arrow"], resonance);
    Ok(())
}

#[test]
fn geometry_edits_keep_the_arrow() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([straight((0.0, 0.0), (20.0, 0.0)), spline_command()]),
    )?;
    let arrow = arrow_style("half_left", "open", "single");
    let spline_arrow = arrow_style("full", "half_right", "single");
    accept(
        &application,
        &id,
        json!([
            set_arrow("s2", arrow.clone()),
            set_arrow("s3", spline_arrow.clone())
        ]),
    )?;

    accept(
        &application,
        &id,
        json!([{"op": "update_graphic_points", "object": "s2", "points": [{"x": 0, "y": 5}, {"x": 30, "y": 5}]}]),
    )?;
    let line = scene_object(&application, &id, "s2")?;
    assert_eq!(flat_points(&line["points"])?, [0.0, 5.0, 30.0, 5.0]);
    assert_eq!(
        line["arrow"], arrow,
        "update_graphic_points keeps the arrow"
    );

    accept(
        &application,
        &id,
        json!([{"op": "move_objects", "objects": ["s2", "s3"], "delta": {"x": 3, "y": 4}}]),
    )?;
    let moved = scene_object(&application, &id, "s2")?;
    assert_eq!(flat_points(&moved["points"])?, [3.0, 9.0, 33.0, 9.0]);
    assert_eq!(moved["arrow"], arrow, "move_objects keeps the arrow");
    let moved_spline = scene_object(&application, &id, "s3")?;
    assert_eq!(
        flat_points(&moved_spline["points"])?,
        [3.0, 4.0, 3.0, 14.0, 13.0, 14.0, 13.0, 4.0]
    );
    assert_eq!(
        moved_spline["arrow"], spline_arrow,
        "move_objects keeps the spline arrow"
    );

    let before_rotation = flat_points(&moved["points"])?;
    accept(
        &application,
        &id,
        json!([{"op": "transform_selection", "selection": {"objects": ["s2"]}, "pivot": {"x": 0, "y": 0}, "transform": {"type": "rotate", "degrees": 90}}]),
    )?;
    let rotated = scene_object(&application, &id, "s2")?;
    assert_ne!(
        flat_points(&rotated["points"])?,
        before_rotation,
        "the rotation moves the arrow"
    );
    assert_eq!(
        rotated["arrow"], arrow,
        "transform_selection (rotate) keeps the arrow"
    );

    let before_reflection = flat_points(&rotated["points"])?;
    accept(
        &application,
        &id,
        json!([{"op": "transform_selection", "selection": {"objects": ["s2"]}, "pivot": {"x": 0, "y": 0}, "transform": {"type": "reflect_horizontal"}}]),
    )?;
    let reflected = scene_object(&application, &id, "s2")?;
    assert_ne!(
        flat_points(&reflected["points"])?,
        before_reflection,
        "the reflection moves the arrow"
    );
    assert_eq!(
        reflected["arrow"], arrow,
        "transform_selection (reflect) keeps the arrow"
    );

    accept(
        &application,
        &id,
        json!([{"op": "update_spline_points", "object": "s3", "points": [{"x": 0, "y": 30}, {"x": 5, "y": 40}, {"x": 15, "y": 40}, {"x": 20, "y": 30}]}]),
    )?;
    let reshaped = scene_object(&application, &id, "s3")?;
    assert_eq!(
        flat_points(&reshaped["points"])?,
        [0.0, 30.0, 5.0, 40.0, 15.0, 40.0, 20.0, 30.0]
    );
    assert_eq!(
        reshaped["arrow"], spline_arrow,
        "update_spline_points keeps the spline arrow"
    );
    Ok(())
}

#[test]
fn malformed_arrow_objects_are_refused_on_the_wire() -> TestResult {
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
        json!({"op": "set_graphic_arrow", "object": "s2"}),
        json!({"op": "set_graphic_arrow", "object": "s2", "arrow": {"start": "double", "end": "none", "variant": "single"}}),
        json!({"op": "set_graphic_arrow", "object": "s2", "arrow": {"start": "none", "end": "full"}}),
        json!({"op": "set_graphic_arrow", "object": "s2", "arrow": {"start": "none", "end": "full", "variant": "single", "role": "electron_pushing"}}),
    ];
    for command in malformed {
        let reply = edit(
            &application,
            &id,
            json!([rename("rollback"), command.clone()]),
        )?;
        assert_eq!(
            reply["diagnostics"][0]["code"], "invalid_request",
            "{command}: {reply}"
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
fn clipboard_version_is_the_smallest_canonical() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([
            {"op": "add_graphic", "shape": "line", "points": [{"x": 0, "y": 0}, {"x": 10, "y": 0}]},
            straight((20.0, 0.0), (30.0, 0.0)),
            {"op": "group", "objects": ["s2", "s3"]}
        ]),
    )?;
    let plain = payload_of(&copy_scene(&application, &id, &["s4"])?)?;
    assert_eq!(plain["version"], 2, "{plain}");
    for object in graphic_payloads(&plain)? {
        assert!(
            !has_key(object, "arrow") && !has_key(object, "line_width_pt"),
            "a version 2 graphic has neither key: {object}"
        );
    }

    accept(&application, &id, json!([spline_command()]))?;
    let spline = payload_of(&copy_scene(&application, &id, &["s5"])?)?;
    assert_eq!(spline["version"], 6, "{spline}");
    for object in graphic_payloads(&spline)? {
        assert!(
            !has_key(object, "arrow"),
            "a version 6 graphic has no arrow key: {object}"
        );
    }

    accept(
        &application,
        &id,
        json!([set_arrow("s3", arrow_style("none", "none", "equilibrium"))]),
    )?;
    let arrowed = payload_of(&copy_scene(&application, &id, &["s4"])?)?;
    assert_eq!(arrowed["version"], 7, "{arrowed}");
    for object in graphic_payloads(&arrowed)? {
        assert!(
            has_key(object, "arrow") && has_key(object, "line_width_pt"),
            "every version 7 graphic carries both keys: {object}"
        );
    }
    assert_eq!(payload_graphic(&arrowed, "s2")?["arrow"], Value::Null);
    assert_eq!(
        payload_graphic(&arrowed, "s3")?["arrow"],
        arrow_style("none", "none", "equilibrium")
    );
    Ok(())
}

#[test]
fn clipboard_v7_paste_restores_arrows() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let payload = arrowed_payload(&application)?;
    let target = create(&application)?;
    let reply = paste(&application, &target, &payload, (100.0, 50.0))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_pasted(
        &reply,
        "s2",
        arrow_style("none", "none", "resonance"),
        &[100.0, 50.0, 120.0, 50.0],
    )?;
    assert_pasted(
        &reply,
        "s3",
        arrow_style("open", "open", "single"),
        &[100.0, 50.0, 100.0, 60.0, 110.0, 60.0, 110.0, 50.0],
    )?;
    Ok(())
}

/// Asserts that the object pasted from `source` carries `arrow` and the `expected` coordinates.
fn assert_pasted(reply: &Value, source: &str, arrow: Value, expected: &[f64]) -> TestResult {
    let mapping = reply["result"]["mapping"]["objects"]
        .as_array()
        .ok_or("the paste maps no objects")?;
    let entry = mapping
        .iter()
        .find(|entry| entry["source"] == source)
        .ok_or_else(|| format!("the paste maps no {source}"))?;
    let target = entry["target"].as_str().ok_or("a mapping has no target")?;
    let object = find_object(&reply["result"]["snapshot"], target)?;
    assert_eq!(object["arrow"], arrow, "{source} pasted as {target}");
    assert_close(&flat_points(&object["points"])?, expected, target);
    Ok(())
}

#[test]
fn clipboard_arrow_key_is_version_gated() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let plain_line = payload_after(
        &application,
        json!([straight((0.0, 0.0), (10.0, 0.0))]),
        &["s2"],
    )?;
    let styled_line = payload_after(
        &application,
        json!([straight((0.0, 0.0), (10.0, 0.0)), set_width("s2", 2.0)]),
        &["s2"],
    )?;
    let plain_spline = payload_after(&application, json!([spline_command()]), &["s2"])?;
    let arrowed = arrowed_payload(&application)?;
    assert_eq!(plain_line["version"], 2, "{plain_line}");
    assert_eq!(styled_line["version"], 3, "{styled_line}");
    assert_eq!(plain_spline["version"], 6, "{plain_spline}");
    assert_eq!(arrowed["version"], 7, "{arrowed}");

    let refused = [
        (
            "a version 2 line with an arrow key",
            with_field(&plain_line, "s2", "arrow", Value::Null)?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 6 spline with a null arrow key",
            with_field(&plain_spline, "s2", "arrow", Value::Null)?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 6 spline with an arrow",
            with_field(
                &plain_spline,
                "s2",
                "arrow",
                arrow_style("open", "open", "single"),
            )?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 7 arrow without its key",
            without_field(&arrowed, "s2", "arrow")?,
            "clipboard_fragment_invalid",
        ),
        (
            "a version 7 arrow on a line",
            with_field(&arrowed, "s2", "shape", json!("line"))?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a version 7 spline with a straight variant",
            with_field(
                &arrowed,
                "s3",
                "arrow",
                arrow_style("open", "open", "resonance"),
            )?,
            "clipboard_scene_fragment_invalid",
        ),
        (
            "a version 10 payload",
            with_version(&arrowed, 10),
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
        ("a version 3 payload", styled_line),
        ("a version 6 payload", plain_spline),
    ] {
        let reply = paste(&application, &target, &payload, (0.0, 0.0))?;
        assert_eq!(reply["outcome"], "ok", "{name} still pastes: {reply}");
    }
    Ok(())
}

#[test]
fn render_scene_marks_follow_the_arrow_geometry() -> TestResult {
    for (name, add, arrow, expected) in geometry_cases() {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = create(&application)?;
        accept(&application, &id, json!([add]))?;
        if let Some(arrow) = arrow {
            accept(&application, &id, json!([set_arrow("s2", arrow)]))?;
        }
        let marks = graphic_marks(&application, &id, "s2")?;
        assert_marks(name, &marks, &expected);
    }
    Ok(())
}

#[test]
fn view_box_holds_every_mark() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([straight((0.0, 0.0), (20.0, 0.0)), set_width("s2", 2.0)]),
    )?;
    accept(
        &application,
        &id,
        json!([set_arrow(
            "s2",
            arrow_style("none", "none", "retrosynthetic")
        )]),
    )?;
    // The retrosynthetic chevron reaches 5 pt from the line, and the stroke adds half of 2 pt.
    let reach = 5.0 + 1.0;
    let scene = render_scene(&application, &id)?;
    let view = &scene["view_box"];
    let top = view["y"].as_f64().ok_or("the view box has no y")?;
    let height = view["height"]
        .as_f64()
        .ok_or("the view box has no height")?;
    assert!(
        top <= -reach,
        "the render.scene view box top {top} must reach {}",
        -reach
    );
    assert!(
        top + height >= reach,
        "the render.scene view box bottom {} must reach {reach}",
        top + height
    );
    let svg = export_svg(&application, &id)?;
    let [_, svg_top, _, svg_height] = svg_view_box(&svg)?;
    assert!(
        svg_top <= -reach,
        "the SVG viewBox top {svg_top} must reach {}",
        -reach
    );
    assert!(
        svg_top + svg_height >= reach,
        "the SVG viewBox bottom {} must reach {reach}",
        svg_top + svg_height
    );
    Ok(())
}

#[test]
fn svg_draws_open_heads_as_polylines_and_half_heads_as_filled_polygons() -> TestResult {
    let cases = [
        (
            arrow_style("none", "open", "single"),
            r#"<polyline points="14,3 20,0 14,-3"/>"#,
        ),
        (
            arrow_style("none", "half_left", "single"),
            r##"<polygon points="20,0 14,-3 14,0" fill="#000000"/>"##,
        ),
    ];
    for (arrow, markup) in cases {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = create(&application)?;
        accept(
            &application,
            &id,
            json!([straight((0.0, 0.0), (20.0, 0.0))]),
        )?;
        accept(&application, &id, json!([set_arrow("s2", arrow.clone())]))?;
        let svg = export_svg(&application, &id)?;
        assert!(
            svg.contains(markup),
            "the drawing for {arrow} lacks {markup}: {svg}"
        );
    }
    Ok(())
}

#[test]
fn explicit_default_equals_null() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([straight((0.0, 0.0), (20.0, 0.0))]),
    )?;
    let null_svg = export_svg(&application, &id)?;
    let null_layout = render_scene(&application, &id)?["layout"].clone();
    accept(
        &application,
        &id,
        json!([set_arrow("s2", arrow_style("none", "full", "single"))]),
    )?;
    assert_eq!(
        export_svg(&application, &id)?,
        null_svg,
        "an explicit default arrow draws the same SVG as a null arrow"
    );
    assert_eq!(
        render_scene(&application, &id)?["layout"],
        null_layout,
        "an explicit default arrow lays out the same marks as a null arrow"
    );
    Ok(())
}

#[test]
fn png_and_pdf_export_arrows() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = picture_app(directory.path());
    let id = create(&application)?;
    accept(
        &application,
        &id,
        json!([straight((0.0, 0.0), (20.0, 0.0)), spline_command()]),
    )?;
    accept(
        &application,
        &id,
        json!([
            set_arrow("s2", arrow_style("none", "none", "equilibrium")),
            set_arrow("s3", arrow_style("open", "open", "single"))
        ]),
    )?;
    for (format, signature) in [("png", PNG_SIGNATURE), ("pdf", PDF_SIGNATURE)] {
        let reply = call(
            &application,
            "document.export",
            json!({"format": format, "document_id": id}),
        )?;
        assert_eq!(reply["outcome"], "ok", "{format}: {reply}");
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
    }
    Ok(())
}

#[test]
fn an_arrow_changes_no_chemistry_or_codec_output() -> TestResult {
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
            straight((40.0, 0.0), (80.0, 0.0))
        ]),
    )?;
    let outputs = chemistry_outputs(&application, &id)?;
    let components = formula_components(&application, &id)?;
    // Ethane (C2H6, two carbons bonded) and water (H2O, the unbonded oxygen) together.
    assert_eq!(
        components[0]["formula"], "C2H8O",
        "the carbon pair and the oxygen: {components}"
    );
    accept(
        &application,
        &id,
        json!([set_arrow("s2", arrow_style("none", "none", "equilibrium"))]),
    )?;
    assert_eq!(
        chemistry_outputs(&application, &id)?,
        outputs,
        "an equilibrium arrow changes no export"
    );
    assert_eq!(
        formula_components(&application, &id)?,
        components,
        "an equilibrium arrow changes no formula"
    );
    Ok(())
}
