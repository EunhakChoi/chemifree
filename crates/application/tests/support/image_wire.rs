//! The wire helpers that `image_crop.rs` and `image_lifecycle.rs` share: one request through
//! `Application::execute`, the application with its codecs, document, snapshot, transaction, history
//! and export calls, and the commands and constants of the 4 x 2 test PNG.
#![allow(dead_code, reason = "each test target uses a different subset")]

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

pub type App = Application<LocalCapabilities, FileDocumentRepository>;
pub type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// A 4 x 2 opaque RGBA PNG: columns 0 and 1 are red, columns 2 and 3 are blue. The decoder reports it
/// as 4 by 2 pixels, which the snapshots check.
pub const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAYAAAB/qH1jAAAAFElEQVR42mP4z8DwH4Sh1H8GdAEABykP8SfadKYAAAAASUVORK5CYII=";
/// The first eight bytes of every PNG file.
pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// The slack allowed when a computed point is compared with a stored or drawn one.
pub const EPSILON: f64 = 1e-9;
/// The format version of a file that this build writes (v37).
pub const FORMAT_VERSION: u64 = 37;
/// The feature of the notice that an SVG or PDF export lists for a cropped image.
pub const NOTICE: &str = "image_crop_hidden_pixels";

/// One request through `Application::execute`, as its JSON reply. Each request gets its own id, so no
/// two requests of a test repeat each other.
pub fn call(application: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let request_id = format!("image-{}", NEXT.fetch_add(1, Ordering::Relaxed));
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

/// An application with every codec, decoder, rasterizer and PDF writer that these tests use.
pub fn app(root: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(root))
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
        .with_image_decoder(EmbeddedPngDecoder)
        .with_rasterizer(ResvgRasterizer::new())
        .with_pdf_writer(KrillaPdfWriter::new())
}

/// A new document, and its id.
pub fn create(application: &App) -> TestResult<String> {
    let created = call(application, "document.create", json!({}))?;
    Ok(created["result"]["document"]["id"]
        .as_str()
        .ok_or_else(|| format!("document.create replied without an id: {created}"))?
        .to_owned())
}

/// The `result` of `document.snapshot` for document `id`.
pub fn snapshot(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(application, "document.snapshot", json!({"document_id": id}))?;
    Ok(reply["result"].clone())
}

/// The revision that a snapshot reports.
pub fn revision_of(snapshot: &Value) -> TestResult<u64> {
    snapshot["document"]["revision"]
        .as_u64()
        .ok_or_else(|| format!("the snapshot has no revision: {snapshot}").into())
}

/// One transaction of `commands` at document `id`'s current revision, and its reply.
pub fn transact(application: &App, id: &str, commands: Value) -> TestResult<Value> {
    let revision = revision_of(&snapshot(application, id)?)?;
    call(
        application,
        "document.transaction",
        json!({"document_id": id, "expected_revision": revision, "commands": commands}),
    )
}

/// The text content of an export reply.
pub fn content_of(reply: &Value) -> TestResult<&str> {
    reply["result"]["content"]
        .as_str()
        .ok_or_else(|| format!("the reply has no content: {reply}").into())
}

/// The bytes of a PNG or PDF export, which its reply carries as canonical base64 text.
pub fn content_bytes(reply: &Value) -> TestResult<Vec<u8>> {
    let text = content_of(reply)?;
    transport_base64::decode(text)
        .map_err(|error| format!("the content is not canonical base64: {error:?}").into())
}

/// The id of a scene object.
pub fn id_of(object: &Value) -> TestResult<String> {
    Ok(object["id"]
        .as_str()
        .ok_or_else(|| format!("a scene object has no id: {object}"))?
        .to_owned())
}

/// The `x` and `y` of a JSON point, as numbers.
pub fn point_of(value: &Value) -> TestResult<(f64, f64)> {
    let x = value["x"]
        .as_f64()
        .ok_or_else(|| format!("a point has no x: {value}"))?;
    let y = value["y"]
        .as_f64()
        .ok_or_else(|| format!("a point has no y: {value}"))?;
    Ok((x, y))
}

/// Asserts that `actual` and `expected` agree within `EPSILON` in both coordinates.
pub fn assert_point(label: &str, actual: (f64, f64), expected: (f64, f64)) {
    assert!(
        (actual.0 - expected.0).abs() <= EPSILON && (actual.1 - expected.1).abs() <= EPSILON,
        "{label}: {actual:?} is not {expected:?}"
    );
}

/// The `add_image` command for the test PNG, with its box at `origin` and of `size` pt.
pub fn add_image_command(origin: (f64, f64), size: (f64, f64)) -> Value {
    json!({
        "op": "add_image",
        "mime_type": "image/png",
        "data_base64": PNG,
        "origin": {"x": origin.0, "y": origin.1},
        "size_pt": {"x": size.0, "y": size.1},
    })
}

/// The `add_graphic` command for a line from `start` to `end`, in pt.
pub fn line_command(start: (f64, f64), end: (f64, f64)) -> Value {
    json!({
        "op": "add_graphic",
        "shape": "line",
        "points": [{"x": start.0, "y": start.1}, {"x": end.0, "y": end.1}],
    })
}

/// `history.undo` or `history.redo` at document `id`'s current revision, which must be applied.
pub fn history(application: &App, id: &str, operation: &str) -> TestResult<Value> {
    let revision = revision_of(&snapshot(application, id)?)?;
    let reply = call(
        application,
        operation,
        json!({"document_id": id, "expected_revision": revision}),
    )?;
    if reply["outcome"] != "ok" {
        return Err(format!("{operation} was refused: {reply}").into());
    }
    Ok(reply)
}

/// `document.export` of `format` for document `id`, drawing `region` when one is given.
pub fn export(
    application: &App,
    id: &str,
    format: &str,
    region: Option<Value>,
) -> TestResult<Value> {
    let mut parameters = json!({"format": format, "document_id": id});
    if let Some(region) = region {
        parameters["region"] = region;
    }
    call(application, "document.export", parameters)
}

/// The `set_image_crop` command for image `object`; `crop` is JSON, and null removes the crop.
pub fn crop_command(object: &str, crop: Value) -> Value {
    json!({"op": "set_image_crop", "object": object, "crop": crop})
}
