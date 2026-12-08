//! The PNG picture export through `document.export` with `format: "png"` (P39 S1). The pictures are
//! drawn by the real `ResvgRasterizer`, except where a fake counts the calls or stands in for the
//! rasterizer. The expected pixel sizes come from the SVG export's view box, the expected losses
//! from the SVG export, and the raster losses from the bundled faces that the reports name.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use chemifree_application::raster::{
    BundledFace, BundledFonts, FaceRequest, RasterError, RasterRequest, Rasterizer,
};
use chemifree_application::{Application, transport_base64};
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::raster::ResvgRasterizer;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec, V2000Codec};
use serde_json::{Value, json};
use tempfile::TempDir;

type App = Application<LocalCapabilities, FileDocumentRepository>;
type BoxError = Box<dyn std::error::Error>;
type TestResult<T = ()> = Result<T, BoxError>;

/// The model that a PNG export names at the top level of its reply.
const PNG_MODEL: &str = "chemifree-png-1";
/// The bundled fonts that a PNG export names.
const FONT_BUNDLE: &str = "chemifree-raster-fonts-1";
/// The label advance table that a PNG export names, as an SVG export does.
const FONT_TABLE: &str = "chemifree-label-advance-1";
/// A document id that no document in these tests has.
const MISSING_DOCUMENT: &str = "doc-ffffffffffffffff";
/// The 1 x 1 PNG that `svg_operations.rs` embeds: one semi-transparent red pixel.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";
/// The first eight bytes of every PNG file.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// The most bytes that a PNG reply takes, counting the whole reply and not only its base64 text:
/// 8 MiB, the limit of `MAX_REPLY_BYTES` and of the MCP adapter that reads the reply.
const REPLY_LIMIT: usize = 8 * 1024 * 1024;
/// The picture bytes whose base64 text alone is exactly `REPLY_LIMIT` bytes long.
const LIMIT_PICTURE: usize = 6 * 1024 * 1024;

/// A rasterizer that draws nothing. It counts its calls and returns `bytes` as the picture. Its
/// faces are exact and it covers every character, so no raster loss is reported.
struct FakeRasterizer {
    calls: Arc<AtomicUsize>,
    bytes: Vec<u8>,
}

impl BundledFonts for FakeRasterizer {
    fn face_for(&self, request: FaceRequest) -> Option<BundledFace> {
        Some(BundledFace {
            name: "fake",
            weight: request.weight,
            italic: request.italic,
        })
    }

    fn covers(&self, _character: char) -> bool {
        true
    }

    fn fallback_for(&self, _request: FaceRequest, _character: char) -> Option<BundledFace> {
        None
    }
}

impl Rasterizer for FakeRasterizer {
    fn font_bundle(&self) -> &'static str {
        "fake"
    }

    fn rasterize(&self, _request: &RasterRequest<'_>) -> Result<Vec<u8>, RasterError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.bytes.clone())
    }
}

/// The application with the format codecs and the PNG decoder that the SVG tests attach, and no
/// rasterizer. Without a format codec, `document.export` is not executable.
fn base(path: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(path))
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
        .with_image_decoder(EmbeddedPngDecoder)
}

/// `base` with the bundled-font rasterizer.
fn real(path: &Path) -> App {
    base(path).with_rasterizer(ResvgRasterizer::new())
}

/// `base` with a fake rasterizer that counts its calls in `calls` and returns `bytes`.
fn fake(calls: &Arc<AtomicUsize>, bytes: Vec<u8>) -> impl FnOnce(&Path) -> App {
    let calls = Arc::clone(calls);
    move |path: &Path| base(path).with_rasterizer(FakeRasterizer { calls, bytes })
}

/// One request through `Application::execute`, as its JSON reply.
fn call(
    application: &App,
    request_id: &str,
    operation: &str,
    parameters: Value,
) -> TestResult<Value> {
    let request = json!({"contract":1,"request_id":request_id,"profile":"preserve-semantics","operation":operation,"parameters":parameters});
    Ok(serde_json::to_value(
        application.execute(request.to_string().as_bytes()),
    )?)
}

/// A fresh document in a fresh repository, with the application that `build` makes.
fn setup(build: impl FnOnce(&Path) -> App) -> TestResult<(App, TempDir, String)> {
    let directory = tempfile::tempdir()?;
    let application = build(directory.path());
    let created = call(&application, "create", "document.create", json!({}))?;
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or("document.create returned no document id")?
        .to_owned();
    Ok((application, directory, id))
}

/// Applies `commands` to document `id` at `revision` as one transaction; it must succeed.
fn transact(application: &App, id: &str, revision: u64, commands: &[Value]) -> TestResult {
    let reply = call(
        application,
        "draw",
        "document.transaction",
        json!({"document_id":id,"expected_revision":revision,"commands":commands}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(())
}

/// The `document.snapshot` result of `id`: its document, session and history state.
fn snapshot(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(
        application,
        "snapshot",
        "document.snapshot",
        json!({"document_id":id}),
    )?;
    Ok(reply["result"].clone())
}

/// The SVG export of `id`, whose view box and losses a PNG export shares.
fn svg(application: &App, id: &str) -> TestResult<Value> {
    call(
        application,
        "svg",
        "document.export",
        json!({"format":"svg","document_id":id}),
    )
}

/// The parameters of a PNG export of `id` with the defaults: 96 dpi on a transparent background.
fn png_parameters(id: &str) -> Value {
    json!({"format":"png","document_id":id})
}

/// A PNG export request with `parameters`.
fn png(application: &App, request_id: &str, parameters: Value) -> TestResult<Value> {
    call(application, request_id, "document.export", parameters)
}

/// The carbon chain of `svg-export-drawing.json`: two carbons and an oxygen in a row.
fn chain() -> Vec<Value> {
    vec![
        json!({"op":"add_atom","element":"C","position":{"x":0,"y":0}}),
        json!({"op":"add_atom","element":"C","position":{"x":26,"y":-15},"bond_to":{"atom":"a1","order":"single"}}),
        json!({"op":"add_atom","element":"O","position":{"x":52,"y":0},"bond_to":{"atom":"a2","order":"single"}}),
    ]
}

/// An `add_atom` command for an unbonded carbon at (`x`, `y`) pt.
fn carbon(x: f64, y: f64) -> Value {
    json!({"op":"add_atom","element":"C","position":{"x":x,"y":y}})
}

/// The stereo configuration of `svg-export-needs-consent.json`: a tetrahedral carbon with a wedge.
fn stereo_commands() -> Vec<Value> {
    vec![
        json!({"op":"add_atom","element":"C","position":{"x":100,"y":100}}),
        json!({"op":"add_atom","element":"F","position":{"x":100,"y":70},"bond_to":{"atom":"$0","order":"single"}}),
        json!({"op":"add_atom","element":"Cl","position":{"x":126,"y":115},"bond_to":{"atom":"$0","order":"single"}}),
        json!({"op":"add_atom","element":"Br","position":{"x":74,"y":115},"bond_to":{"atom":"$0","order":"single"}}),
        json!({"op":"set_bond_mark","bond":"$2","mark":{"kind":"wedge","narrow":"begin"}}),
        json!({"op":"set_atom_configuration","atom":"a1","configuration":{"kind":"tetrahedral","neighbors":["a2","a3","a4","implicit_hydrogen"],"turn":"clockwise"}}),
    ]
}

/// An `add_caption` command at (0, 60) pt whose runs are `runs`, a JSON array.
fn caption_command(runs: Value) -> Value {
    json!({"op":"add_caption","anchor":{"x":0,"y":60},"runs":runs})
}

/// The ID of the caption object in the snapshot `snapshot`.
fn caption_object_id(snapshot: &Value) -> TestResult<String> {
    let objects = snapshot["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the snapshot has no scene objects")?;
    let caption = objects
        .iter()
        .find(|object| object["kind"] == "caption")
        .ok_or("the snapshot has no caption")?;
    Ok(caption["id"]
        .as_str()
        .ok_or("the caption has no id")?
        .to_owned())
}

/// The width and height of the view box of a reply, in pt.
fn view_box_size(reply: &Value) -> TestResult<(f64, f64)> {
    let width = reply["result"]["view_box"]["width"]
        .as_f64()
        .ok_or("the view box has no width")?;
    let height = reply["result"]["view_box"]["height"]
        .as_f64()
        .ok_or("the view box has no height")?;
    Ok((width, height))
}

/// The pixels that a side of `points` pt takes at `dpi`, rounded up as the export rounds them.
fn pixels(points: f64, dpi: f64) -> f64 {
    (points * dpi / 72.0).ceil()
}

/// The width and height that the IHDR chunk of a PNG file declares.
fn ihdr_size(bytes: &[u8]) -> TestResult<(u32, u32)> {
    if !bytes.starts_with(&PNG_SIGNATURE) {
        return Err("the picture does not begin with the PNG signature".into());
    }
    let width: [u8; 4] = bytes
        .get(16..20)
        .ok_or("the picture has no IHDR width")?
        .try_into()?;
    let height: [u8; 4] = bytes
        .get(20..24)
        .ok_or("the picture has no IHDR height")?
        .try_into()?;
    Ok((u32::from_be_bytes(width), u32::from_be_bytes(height)))
}

/// The base64 text of a PNG export's content.
fn content(reply: &Value) -> TestResult<&str> {
    reply["result"]["content"]
        .as_str()
        .ok_or_else(|| format!("no PNG content in {reply}").into())
}

/// The bytes that a PNG export's content decodes to.
fn picture(reply: &Value) -> TestResult<Vec<u8>> {
    let text = content(reply)?;
    transport_base64::decode(text)
        .map_err(|error| format!("the content is not canonical base64: {error:?}").into())
}

/// The bytes of a whole reply as an adapter writes it: its compact JSON.
fn reply_bytes(reply: &Value) -> TestResult<usize> {
    Ok(serde_json::to_vec(reply)?.len())
}

/// The `feature` of each loss that a reply reports, in the order of the report.
fn features(reply: &Value) -> TestResult<Vec<&str>> {
    let losses = reply["loss_report"]
        .as_array()
        .ok_or("the reply has no loss_report")?;
    let mut names = Vec::new();
    for loss in losses {
        names.push(loss["feature"].as_str().ok_or("a loss has no feature")?);
    }
    Ok(names)
}

/// The loss of `feature` in the report of a reply.
fn loss_of<'a>(reply: &'a Value, feature: &str) -> TestResult<&'a Value> {
    let losses = reply["loss_report"]
        .as_array()
        .ok_or("the reply has no loss_report")?;
    losses
        .iter()
        .find(|loss| loss["feature"] == feature)
        .ok_or_else(|| format!("no {feature} loss in {reply}").into())
}

/// The reason that a loss gives.
fn reason_of(loss: &Value) -> TestResult<&str> {
    loss["reason"]
        .as_str()
        .ok_or_else(|| format!("the loss has no reason: {loss}").into())
}

/// The `loss_digest` that a consent refusal asks its caller to repeat as `accepted_losses`.
fn loss_digest(refusal: &Value) -> TestResult<String> {
    Ok(refusal["diagnostics"][0]["details"]["loss_digest"]
        .as_str()
        .ok_or_else(|| format!("no loss_digest in {refusal}"))?
        .to_owned())
}

/// The PNG export of the chain when the rasterizer returns `bytes` bytes of picture.
fn export_returning(bytes: usize) -> TestResult<Value> {
    let calls = Arc::new(AtomicUsize::new(0));
    let (application, _directory, id) = setup(fake(&calls, vec![0; bytes]))?;
    transact(&application, &id, 0, &chain())?;
    png(&application, "limit", png_parameters(&id))
}

/// The row of operation `id` in the operation catalog of `catalog`.
fn operation_row<'a>(catalog: &'a Value, id: &str) -> TestResult<&'a Value> {
    let rows = catalog["operation_catalog"]["operations"]
        .as_array()
        .ok_or("the catalog has no operations")?;
    rows.iter()
        .find(|row| row["id"] == id)
        .ok_or_else(|| format!("the catalog has no {id} row").into())
}

/// The note of operation `id` in the operation catalog of `catalog`.
fn note<'a>(catalog: &'a Value, id: &str) -> TestResult<&'a str> {
    operation_row(catalog, id)?["note"]
        .as_str()
        .ok_or_else(|| format!("{id} has no note").into())
}

/// The label and description of the `format_conversion` capability in `catalog`.
fn conversion(catalog: &Value) -> TestResult<(&str, &str)> {
    let items = catalog["capabilities"]
        .as_array()
        .ok_or("the catalog has no capabilities")?;
    let item = items
        .iter()
        .find(|item| item["id"] == "format_conversion")
        .ok_or("the catalog has no format_conversion capability")?;
    let label = item["label"]
        .as_str()
        .ok_or("format_conversion has no label")?;
    let description = item["description"]
        .as_str()
        .ok_or("format_conversion has no description")?;
    Ok((label, description))
}

/// The capability and operation catalog of `application`, as `capabilities.inspect` reports it.
fn catalog_of(application: &App) -> TestResult<Value> {
    Ok(serde_json::to_value(application.capabilities())?)
}

/// Asserts that `reply` refuses `format` as an unsupported format: its first diagnostic has the
/// code `unsupported_format`, the outcome is `error` and there is no result. The request id names
/// the operation, so a failure message shows whether the export or the import was refused.
fn assert_unsupported_format(format: &str, reply: &Value) {
    assert_eq!(
        reply["diagnostics"][0]["code"], "unsupported_format",
        "{format}: {reply}"
    );
    assert_eq!(reply["outcome"], "error", "{format}: {reply}");
    assert!(reply["result"].is_null(), "{format}: {reply}");
}

#[test]
fn a_drawing_exports_a_png_with_its_svg_view_box_losses_and_defaults() -> TestResult {
    let (application, _directory, id) = setup(real)?;
    transact(&application, &id, 0, &chain())?;
    let before = snapshot(&application, &id)?;
    let vector = svg(&application, &id)?;
    let reply = png(&application, "defaults", png_parameters(&id))?;
    assert_eq!(reply["outcome"], "partial", "{reply}");
    assert_eq!(reply["diagnostics"], json!([]), "{reply}");
    assert_eq!(reply["model_id"], PNG_MODEL, "{reply}");
    assert_eq!(reply["result"]["media_type"], "image/png", "{reply}");
    assert_eq!(reply["result"]["dpi"].as_f64(), Some(96.0), "{reply}");
    assert_eq!(reply["result"]["background"], "transparent", "{reply}");
    assert_eq!(reply["result"]["font_bundle"], FONT_BUNDLE, "{reply}");
    assert_eq!(reply["result"]["font_table"], FONT_TABLE, "{reply}");
    assert_eq!(
        reply["result"]["view_box"], vector["result"]["view_box"],
        "{reply}"
    );
    // The view box of this chain is 66.28 x 32.4 pt, so at 96 dpi the sides are 89 and 44 px.
    assert_eq!(reply["result"]["width_px"], json!(89), "{reply}");
    assert_eq!(reply["result"]["height_px"], json!(44), "{reply}");
    let (width, height) = view_box_size(&vector)?;
    assert_eq!(
        reply["result"]["width_px"].as_f64(),
        Some(pixels(width, 96.0)),
        "{reply}"
    );
    assert_eq!(
        reply["result"]["height_px"].as_f64(),
        Some(pixels(height, 96.0)),
        "{reply}"
    );
    assert_eq!(
        ihdr_size(&picture(&reply)?)?,
        (89, 44),
        "the IHDR chunk declares the picture size"
    );
    assert_eq!(reply["loss_report"], vector["loss_report"], "{reply}");
    assert_eq!(
        snapshot(&application, &id)?,
        before,
        "the export changes nothing"
    );
    Ok(())
}

#[test]
fn dpi_sets_the_pixel_size_and_the_reply_echoes_dpi_and_background() -> TestResult {
    let (application, _directory, id) = setup(real)?;
    transact(&application, &id, 0, &chain())?;
    let (width, height) = view_box_size(&svg(&application, &id)?)?;
    for (name, dpi) in [("dpi-72", 72.0), ("dpi-144", 144.0), ("dpi-600", 600.0)] {
        let mut parameters = png_parameters(&id);
        parameters["dpi"] = json!(dpi);
        parameters["background"] = json!("white");
        let reply = png(&application, name, parameters)?;
        assert_eq!(reply["outcome"], "partial", "{name}: {reply}");
        assert_eq!(
            reply["result"]["dpi"].as_f64(),
            Some(dpi),
            "{name}: {reply}"
        );
        assert_eq!(reply["result"]["background"], "white", "{name}: {reply}");
        assert_eq!(
            reply["result"]["width_px"].as_f64(),
            Some(pixels(width, dpi)),
            "{name}: {reply}"
        );
        assert_eq!(
            reply["result"]["height_px"].as_f64(),
            Some(pixels(height, dpi)),
            "{name}: {reply}"
        );
        let (ihdr_width, ihdr_height) = ihdr_size(&picture(&reply)?)?;
        assert_eq!(
            reply["result"]["width_px"].as_f64(),
            Some(f64::from(ihdr_width)),
            "{name}: the IHDR width is the reply's width: {reply}"
        );
        assert_eq!(
            reply["result"]["height_px"].as_f64(),
            Some(f64::from(ihdr_height)),
            "{name}: the IHDR height is the reply's height: {reply}"
        );
    }
    Ok(())
}

#[test]
fn invalid_png_parameters_are_invalid_requests() -> TestResult {
    let (application, _directory, id) = setup(real)?;
    transact(&application, &id, 0, &chain())?;
    // The same request without the invalid parameter exports, so each refusal is the parameter's.
    let valid = png(&application, "valid", png_parameters(&id))?;
    assert_eq!(valid["outcome"], "partial", "{valid}");
    for (name, key, value) in [
        ("dpi-below-72", "dpi", json!(71.99)),
        ("dpi-above-600", "dpi", json!(600.01)),
        ("dpi-as-text", "dpi", json!("96")),
        ("background-black", "background", json!("black")),
        ("unknown-field", "scale", json!(2)),
    ] {
        let mut parameters = png_parameters(&id);
        parameters[key] = value;
        let reply = png(&application, name, parameters)?;
        assert_eq!(
            reply["diagnostics"][0]["code"], "invalid_request",
            "{name}: {reply}"
        );
        assert_eq!(reply["outcome"], "error", "{name}: {reply}");
        assert!(reply["result"].is_null(), "{name}: {reply}");
    }
    Ok(())
}

#[test]
fn an_empty_drawing_is_refused_before_it_is_rasterized() -> TestResult {
    let calls = Arc::new(AtomicUsize::new(0));
    let (application, _directory, id) = setup(fake(&calls, vec![1, 2, 3]))?;
    let reply = png(&application, "empty", png_parameters(&id))?;
    assert_eq!(
        reply["diagnostics"][0]["code"], "png_empty_drawing",
        "{reply}"
    );
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "an empty drawing is never rasterized"
    );
    Ok(())
}

#[test]
fn an_oversized_picture_is_refused_before_it_is_rasterized() -> TestResult {
    // The wide drawing has a side over 16384 px at 600 dpi. The square drawing has sides under
    // that limit, and an area over 67,108,864 px.
    let drawings = [
        ("wide-drawing", vec![carbon(0.0, 0.0), carbon(2000.0, 0.0)]),
        (
            "square-drawing",
            vec![carbon(0.0, 0.0), carbon(1100.0, 0.0), carbon(0.0, 1100.0)],
        ),
    ];
    for (name, commands) in drawings {
        let calls = Arc::new(AtomicUsize::new(0));
        let (application, _directory, id) = setup(fake(&calls, vec![1, 2, 3]))?;
        transact(&application, &id, 0, &commands)?;
        let (width, height) = view_box_size(&svg(&application, &id)?)?;
        let mut parameters = png_parameters(&id);
        parameters["dpi"] = json!(600);
        let refused = png(&application, name, parameters)?;
        assert_eq!(
            refused["diagnostics"][0]["code"], "png_too_large",
            "{name}: {refused}"
        );
        assert_eq!(refused["outcome"], "error", "{name}: {refused}");
        assert!(refused["result"].is_null(), "{name}: {refused}");
        let details = &refused["diagnostics"][0]["details"];
        assert_eq!(
            details["width_px"].as_f64(),
            Some(pixels(width, 600.0)),
            "{name}: {refused}"
        );
        assert_eq!(
            details["height_px"].as_f64(),
            Some(pixels(height, 600.0)),
            "{name}: {refused}"
        );
        assert_eq!(details["max_edge_px"], json!(16384), "{name}: {refused}");
        assert_eq!(details["max_pixels"], json!(67108864), "{name}: {refused}");
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "{name}: a refused size is never rasterized"
        );
        // At 72 dpi the same drawing is within both limits, so it is rasterized once.
        let mut parameters = png_parameters(&id);
        parameters["dpi"] = json!(72);
        let accepted = png(&application, name, parameters)?;
        assert!(
            accepted["result"]["content"].is_string(),
            "{name}: {accepted}"
        );
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "{name}: a size within the limits is rasterized once"
        );
    }
    Ok(())
}

#[test]
fn the_reply_limit_refuses_a_picture_rather_than_truncating_it() -> TestResult {
    // The limit is on the whole reply: the picture's base64 text, and the snapshot and losses that
    // come with it. A three-byte picture shows how much of the limit the rest of the reply takes.
    // The messages show the diagnostics and not the reply, because an accepted reply is near 8 MiB.
    let small = export_returning(3)?;
    let rest = reply_bytes(&small)? - content(&small)?.len();
    // The longest text that fits beside the rest, in whole groups of four characters. The picture
    // of those groups is the largest one that is returned.
    let text_fits = (REPLY_LIMIT - rest) / 4 * 4;
    let at_limit = export_returning(text_fits / 4 * 3)?;
    assert_eq!(
        at_limit["outcome"], "partial",
        "the picture that fits is returned: {}",
        at_limit["diagnostics"]
    );
    assert_eq!(
        content(&at_limit)?.len(),
        text_fits,
        "the whole picture is returned"
    );
    assert_eq!(
        reply_bytes(&at_limit)?,
        rest + text_fits,
        "the reply is the rest of it plus the text"
    );
    // Three more picture bytes are four more characters of text, which puts the reply over.
    let over = export_returning(text_fits / 4 * 3 + 3)?;
    assert_eq!(
        over["diagnostics"][0]["code"], "png_too_large",
        "a reply over the limit is refused: outcome {}, diagnostics {}",
        over["outcome"], over["diagnostics"]
    );
    assert_eq!(over["outcome"], "error", "{}", over["diagnostics"]);
    assert!(over["result"].is_null(), "{}", over["diagnostics"]);
    let details = &over["diagnostics"][0]["details"];
    assert_eq!(
        details["content_bytes"],
        json!(text_fits + 4),
        "{}",
        over["diagnostics"]
    );
    assert_eq!(
        details["reply_bytes"],
        json!(rest + text_fits + 4),
        "{}",
        over["diagnostics"]
    );
    assert_eq!(
        details["max_reply_bytes"],
        json!(REPLY_LIMIT),
        "{}",
        over["diagnostics"]
    );
    // A picture whose base64 text alone is over the limit is refused too, and its reply would be
    // larger still.
    let text_over = export_returning(LIMIT_PICTURE + 1)?;
    assert_eq!(
        text_over["diagnostics"][0]["code"], "png_too_large",
        "{}",
        text_over["diagnostics"]
    );
    assert_eq!(
        text_over["outcome"], "error",
        "{}",
        text_over["diagnostics"]
    );
    assert!(
        text_over["result"].is_null(),
        "{}",
        text_over["diagnostics"]
    );
    assert_eq!(
        text_over["diagnostics"][0]["details"]["content_bytes"],
        json!(8388612),
        "{}",
        text_over["diagnostics"]
    );
    assert_eq!(
        text_over["diagnostics"][0]["details"]["max_reply_bytes"],
        json!(8388608),
        "{}",
        text_over["diagnostics"]
    );
    Ok(())
}

#[test]
fn without_a_rasterizer_the_png_export_is_unsupported() -> TestResult {
    let (application, _directory, id) = setup(base)?;
    transact(&application, &id, 0, &chain())?;
    let reply = png(&application, "no-rasterizer", png_parameters(&id))?;
    assert_eq!(
        reply["diagnostics"][0]["code"], "png_rasterizer_unavailable",
        "{reply}"
    );
    assert_eq!(reply["outcome"], "unsupported", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    Ok(())
}

#[test]
fn importing_png_is_unsupported_and_leaves_the_revision_unchanged() -> TestResult {
    let (application, _directory, id) = setup(real)?;
    transact(&application, &id, 0, &chain())?;
    let before = snapshot(&application, &id)?;
    // The expected revision is the current one, so only the format can refuse the import.
    let reply = call(
        &application,
        "import",
        "document.import",
        json!({"document_id":id,"expected_revision":1,"format":"png","source":PNG,"preview":true}),
    )?;
    assert_eq!(
        reply["diagnostics"][0]["code"], "unsupported_format",
        "{reply}"
    );
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    assert_eq!(
        snapshot(&application, &id)?,
        before,
        "a refused import changes nothing"
    );
    Ok(())
}

#[test]
fn other_raster_formats_are_refused_as_unsupported_formats() -> TestResult {
    let (application, _directory, id) = setup(real)?;
    transact(&application, &id, 0, &chain())?;
    let before = snapshot(&application, &id)?;
    for format in ["jpeg", "jpg", "gif", "bmp", "tiff", "tif", "webp"] {
        let exported = call(
            &application,
            &format!("export-{format}"),
            "document.export",
            json!({"format":format,"document_id":id}),
        )?;
        assert_unsupported_format(format, &exported);
        // The expected revision is the current one, so only the format can refuse the import.
        let imported = call(
            &application,
            &format!("import-{format}"),
            "document.import",
            json!({"document_id":id,"expected_revision":1,"format":format,"source":PNG,"preview":true}),
        )?;
        assert_unsupported_format(format, &imported);
    }
    assert_eq!(
        snapshot(&application, &id)?,
        before,
        "a refused raster format changes nothing"
    );
    Ok(())
}

#[test]
fn serif_labels_report_a_substitution_that_needs_no_consent() -> TestResult {
    let (application, _directory, id) = setup(real)?;
    let mut commands = vec![json!({"op":"update_settings","label_font":"serif"})];
    commands.extend(chain());
    transact(&application, &id, 0, &commands)?;
    let reply = png(&application, "serif", png_parameters(&id))?;
    assert_eq!(
        reply["diagnostics"],
        json!([]),
        "no consent is asked: {reply}"
    );
    assert_eq!(reply["outcome"], "partial", "{reply}");
    assert_eq!(
        features(&reply)?,
        ["chemical_graph", "raster_font_substituted"],
        "{reply}"
    );
    let substitution = loss_of(&reply, "raster_font_substituted")?;
    assert_eq!(substitution["source_path"], "document.settings", "{reply}");
    assert_eq!(substitution["disposition"], "normalized", "{reply}");
    assert_eq!(substitution["semantic_impact"], "rendering", "{reply}");
    assert!(
        reason_of(substitution)?.contains("serif 500 -> Liberation Serif Regular"),
        "{reply}"
    );

    // The default sans-serif labels are drawn in the bundled faces that they request.
    let (plain, _plain_directory, plain_id) = setup(real)?;
    transact(&plain, &plain_id, 0, &chain())?;
    let plain_reply = png(&plain, "sans", png_parameters(&plain_id))?;
    assert_eq!(features(&plain_reply)?, ["chemical_graph"], "{plain_reply}");
    Ok(())
}

#[test]
fn a_bold_italic_caption_reports_its_substitution_with_its_caption_source() -> TestResult {
    let (application, _directory, id) = setup(real)?;
    let runs = json!([{"text":"A","script":"baseline","weight":"bold","style":"italic","font":"sans-serif"}]);
    transact(&application, &id, 0, &[caption_command(runs)])?;
    let caption = caption_object_id(&snapshot(&application, &id)?)?;
    let reply = png(&application, "bold-italic", png_parameters(&id))?;
    assert_eq!(reply["diagnostics"], json!([]), "{reply}");
    assert_eq!(reply["outcome"], "partial", "{reply}");
    assert_eq!(features(&reply)?, ["raster_font_substituted"], "{reply}");
    let substitution = loss_of(&reply, "raster_font_substituted")?;
    let source = format!("document.scene.objects[{caption}]");
    assert_eq!(substitution["source_path"], source.as_str(), "{reply}");
    assert!(
        reason_of(substitution)?.contains("sans-serif 700 italic -> Geist Medium"),
        "{reply}"
    );
    Ok(())
}

#[test]
fn a_character_the_requested_face_lacks_is_drawn_with_a_fallback_face() -> TestResult {
    // Geist has no Greek capital delta (U+0394), so the sans-serif run is drawn with a fallback
    // face that has it. The caption is drawn, so the SVG export has no loss for it.
    let (application, _directory, id) = setup(real)?;
    let runs = json!([{"text":"\u{0394}","script":"baseline"}]);
    transact(&application, &id, 0, &[caption_command(runs)])?;
    let caption = caption_object_id(&snapshot(&application, &id)?)?;
    let reply = png(&application, "greek", png_parameters(&id))?;
    assert_eq!(reply["diagnostics"], json!([]), "{reply}");
    assert_eq!(reply["outcome"], "partial", "{reply}");
    assert_eq!(features(&reply)?, ["raster_font_substituted"], "{reply}");
    let substitution = loss_of(&reply, "raster_font_substituted")?;
    let source = format!("document.scene.objects[{caption}]");
    assert_eq!(substitution["source_path"], source.as_str(), "{reply}");
    assert!(
        reason_of(substitution)?
            .contains("sans-serif 400 characters U+0394 (\u{0394}) -> Liberation Serif Regular"),
        "{reply}"
    );
    Ok(())
}

#[test]
fn a_missing_glyph_needs_consent_and_its_digest_accepts_the_picture() -> TestResult {
    let (application, _directory, id) = setup(real)?;
    let runs = json!([{"text":"A\u{21CC}B","script":"baseline"}]);
    transact(&application, &id, 0, &[caption_command(runs)])?;
    let caption = caption_object_id(&snapshot(&application, &id)?)?;
    let refused = png(&application, "refused", png_parameters(&id))?;
    assert_eq!(
        refused["diagnostics"][0]["code"], "loss_consent_required",
        "{refused}"
    );
    assert_eq!(refused["outcome"], "error", "{refused}");
    assert!(refused["result"].is_null(), "{refused}");
    assert_eq!(
        refused["diagnostics"][0]["details"]["features"],
        json!(["raster_glyph_missing"]),
        "{refused}"
    );
    let missing = &refused["diagnostics"][0]["details"]["losses"][0];
    let source = format!("document.scene.objects[{caption}]");
    assert_eq!(missing["source_path"], source.as_str(), "{refused}");
    assert!(reason_of(missing)?.contains("U+21CC"), "{refused}");

    let digest = loss_digest(&refused)?;
    let mut parameters = png_parameters(&id);
    parameters["accepted_losses"] = json!(digest);
    let accepted = png(&application, "accepted", parameters.clone())?;
    assert_eq!(accepted["outcome"], "partial", "{accepted}");
    assert!(accepted["result"]["content"].is_string(), "{accepted}");
    assert_eq!(features(&accepted)?, ["raster_glyph_missing"], "{accepted}");

    // The digest binds the picture's bytes, so the same losses at another dpi need new consent.
    let mut changed = parameters;
    changed["dpi"] = json!(144);
    let reply = png(&application, "changed", changed)?;
    assert_eq!(
        reply["diagnostics"][0]["code"], "loss_consent_changed",
        "{reply}"
    );
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    Ok(())
}

#[test]
fn svg_and_raster_losses_share_one_digest_and_keep_the_svg_report() -> TestResult {
    let (application, _directory, id) = setup(real)?;
    let mut commands = stereo_commands();
    commands.push(caption_command(
        json!([{"text":"A\u{21CC}B","script":"baseline"}]),
    ));
    transact(&application, &id, 0, &commands)?;
    // The SVG export is refused for the stereo configuration alone, because the caption is drawn.
    let refused_svg = svg(&application, &id)?;
    assert_eq!(
        refused_svg["diagnostics"][0]["details"]["features"],
        json!(["stereo_configuration"]),
        "{refused_svg}"
    );
    let mut svg_parameters = json!({"format":"svg","document_id":id});
    svg_parameters["accepted_losses"] = json!(loss_digest(&refused_svg)?);
    let vector = call(
        &application,
        "svg-accepted",
        "document.export",
        svg_parameters,
    )?;
    assert_eq!(vector["outcome"], "partial", "{vector}");

    let refused = png(&application, "refused", png_parameters(&id))?;
    assert_eq!(
        refused["diagnostics"][0]["code"], "loss_consent_required",
        "{refused}"
    );
    assert_eq!(
        refused["diagnostics"][0]["details"]["features"],
        json!(["stereo_configuration", "raster_glyph_missing"]),
        "{refused}"
    );
    let mut parameters = png_parameters(&id);
    parameters["accepted_losses"] = json!(loss_digest(&refused)?);
    let accepted = png(&application, "accepted", parameters)?;
    assert_eq!(accepted["outcome"], "partial", "{accepted}");
    assert!(accepted["result"]["content"].is_string(), "{accepted}");

    // The picture's report is the SVG report, unchanged, followed by the raster loss.
    let vector_losses = vector["loss_report"]
        .as_array()
        .ok_or("the SVG reply has no loss_report")?;
    let picture_losses = accepted["loss_report"]
        .as_array()
        .ok_or("the PNG reply has no loss_report")?;
    assert!(picture_losses.starts_with(vector_losses), "{accepted}");
    assert_eq!(picture_losses.len(), vector_losses.len() + 1, "{accepted}");
    assert_eq!(
        features(&accepted)?.last(),
        Some(&"raster_glyph_missing"),
        "{accepted}"
    );
    Ok(())
}

#[test]
fn an_embedded_image_is_drawn_in_the_picture() -> TestResult {
    let line = json!({"op":"add_graphic","shape":"line","points":[{"x":0,"y":80},{"x":10,"y":90}]});
    let image = json!({"op":"add_image","mime_type":"image/png","data_base64":PNG,"origin":{"x":0,"y":80},"size_pt":{"x":10,"y":10}});
    // The image lies inside the line's box, so the two drawings have the same view box and size.
    let (with_image, _first_directory, first) = setup(real)?;
    transact(&with_image, &first, 0, &[line.clone(), image])?;
    let (without_image, _second_directory, second) = setup(real)?;
    transact(&without_image, &second, 0, &[line])?;
    let drawn = svg(&with_image, &first)?;
    let markup = drawn["result"]["content"]
        .as_str()
        .ok_or("the SVG export has no content")?;
    assert!(markup.contains("<image "), "{markup}");
    assert_eq!(
        view_box_size(&drawn)?,
        view_box_size(&svg(&without_image, &second)?)?,
        "the image adds no area to the drawing"
    );
    let with = png(&with_image, "with-image", png_parameters(&first))?;
    let without = png(&without_image, "without-image", png_parameters(&second))?;
    assert_eq!(with["outcome"], "ok", "{with}");
    assert_eq!(without["outcome"], "ok", "{without}");
    assert_eq!(
        ihdr_size(&picture(&with)?)?,
        ihdr_size(&picture(&without)?)?,
        "the two pictures have the same size"
    );
    assert_ne!(
        content(&with)?,
        content(&without)?,
        "the embedded image changes the picture"
    );
    Ok(())
}

#[test]
fn the_wording_lists_png_beside_svg_only_with_a_rasterizer() -> TestResult {
    let directory = tempfile::tempdir()?;
    let with_rasterizer = Application::new(
        LocalCapabilities,
        FileDocumentRepository::new(directory.path()),
    )
    .with_ctfile_codec(V2000Codec)
    .with_rasterizer(ResvgRasterizer::new());
    let catalog = catalog_of(&with_rasterizer)?;
    let (label, description) = conversion(&catalog)?;
    assert_eq!(label, "MOL/SDF, SVG and PNG subsets", "{label}");
    assert!(
        description.contains(
            "Write a PNG picture of the same drawing rasterized with bundled fonts (export only, base64 over JSON) under the same consent rule; other raster formats (JPEG, GIF, BMP, TIFF and WebP) are unsupported."
        ),
        "{description}"
    );
    assert!(
        description.ends_with("other formats are unsupported."),
        "{description}"
    );
    assert!(
        note(&catalog, "document.export")?
            .contains("(format png, export only, base64 over JSON, 72 to 600 dpi)"),
        "the export note names the PNG format"
    );
    assert!(
        !note(&catalog, "document.import")?.contains("format png"),
        "the import note does not name PNG"
    );

    // Without a rasterizer the same codec lists neither the PNG sentence nor the PNG export.
    let without_rasterizer = Application::new(
        LocalCapabilities,
        FileDocumentRepository::new(directory.path()),
    )
    .with_ctfile_codec(V2000Codec);
    let catalog = catalog_of(&without_rasterizer)?;
    let (label, description) = conversion(&catalog)?;
    assert_eq!(label, "MOL/SDF and SVG subsets", "{label}");
    assert!(
        !description.contains("Write a PNG picture"),
        "{description}"
    );
    assert!(
        !description.contains("other raster formats"),
        "{description}"
    );
    assert!(
        !note(&catalog, "document.export")?.contains("format png"),
        "the export note does not name PNG without a rasterizer"
    );
    Ok(())
}

#[test]
fn a_rasterizer_without_a_format_codec_is_not_executable() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = Application::new(
        LocalCapabilities,
        FileDocumentRepository::new(directory.path()),
    )
    .with_rasterizer(ResvgRasterizer::new());
    let catalog = catalog_of(&application)?;
    assert_eq!(
        operation_row(&catalog, "document.export")?["execution"],
        "not_implemented",
        "document.export is not executable without a format codec"
    );
    let reply = call(
        &application,
        "png",
        "document.export",
        png_parameters(MISSING_DOCUMENT),
    )?;
    assert_eq!(
        reply["diagnostics"][0]["code"], "operation_not_implemented",
        "{reply}"
    );
    assert_eq!(reply["outcome"], "unsupported", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    Ok(())
}
