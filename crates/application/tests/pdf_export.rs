//! The PDF export through `document.export` with `format: "pdf"` (P40 S4a). The real
//! `KrillaPdfWriter` writes the PDFs, except where a fake records the requests it receives or
//! answers with a fixed result. The expected pages come from the page setup as `render.scene`
//! places them, the view box and the SVG losses from the SVG export of the same document, and the
//! raster losses from the PNG export of that document, which the real `ResvgRasterizer` draws.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chemifree_application::pdf::{PdfError, PdfPage, PdfRequest, PdfWriter};
use chemifree_application::raster::{BundledFace, BundledFonts, FaceRequest};
use chemifree_application::svg::ViewBox;
use chemifree_application::{Application, transport_base64};
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::pdf::KrillaPdfWriter;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::raster::ResvgRasterizer;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec, V2000Codec};
use serde_json::{Value, json};
use tempfile::TempDir;

type App = Application<LocalCapabilities, FileDocumentRepository>;
type BoxError = Box<dyn std::error::Error>;
type TestResult<T = ()> = Result<T, BoxError>;

/// The model that a PDF export names at the top level of its reply.
const PDF_MODEL: &str = "chemifree-pdf-1";
/// The bundled fonts that a PDF export names, as a PNG export names them.
const FONT_BUNDLE: &str = "chemifree-raster-fonts-1";
/// The first bytes of every PDF file.
const PDF_SIGNATURE: &[u8] = b"%PDF-";
/// A document id that no document in these tests has.
const MISSING_DOCUMENT: &str = "doc-ffffffffffffffff";
/// The most bytes that a reply takes, counting the whole reply and not only its base64 text:
/// 8 MiB, the limit of `MAX_REPLY_BYTES`.
const REPLY_LIMIT: usize = 8 * 1024 * 1024;
/// The PDF bytes whose base64 text alone is exactly `REPLY_LIMIT` bytes long.
const LIMIT_PDF: usize = 6 * 1024 * 1024;
/// The longest page side that a PDF export writes, in pt: the largest side a page setup may have.
const PAGE_SIDE_LIMIT_PT: f64 = 14_400.0;

/// The counter behind the request IDs, so that no two requests of this binary share one.
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);

/// One request that a fake PDF writer received, as the application sent it.
#[derive(Clone, Debug, PartialEq)]
struct Written {
    svg: String,
    view_box: ViewBox,
    pages: Vec<PdfPage>,
}

/// What a fake PDF writer answers with: the bytes of its PDF, or the error it fails with.
struct Answer {
    bytes: Vec<u8>,
    failure: Option<PdfError>,
}

/// A PDF writer that draws nothing. It records each request and answers with its `Answer`. Its
/// faces are exact and it covers every character, so it reports no raster loss. A clone shares the
/// record and the answer, so a test can read the requests, or change the bytes, after the writer
/// is connected.
#[derive(Clone)]
struct Fake {
    written: Arc<Mutex<Vec<Written>>>,
    answer: Arc<Mutex<Answer>>,
}

impl Fake {
    /// A fake that answers every request with `bytes`.
    fn answering(bytes: Vec<u8>) -> Self {
        Self::with_answer(Answer {
            bytes,
            failure: None,
        })
    }

    /// A fake that fails every request with `failure`.
    fn failing(failure: PdfError) -> Self {
        Self::with_answer(Answer {
            bytes: Vec::new(),
            failure: Some(failure),
        })
    }

    fn with_answer(answer: Answer) -> Self {
        Self {
            written: Arc::new(Mutex::new(Vec::new())),
            answer: Arc::new(Mutex::new(answer)),
        }
    }

    /// Changes the bytes that the later requests are answered with.
    fn set_bytes(&self, bytes: Vec<u8>) -> TestResult {
        let mut answer = self
            .answer
            .lock()
            .map_err(|_| "the fake's answer is poisoned")?;
        answer.bytes = bytes;
        Ok(())
    }

    /// The requests received so far, in the order that they arrived.
    fn requests(&self) -> TestResult<Vec<Written>> {
        let written = self
            .written
            .lock()
            .map_err(|_| "the fake's requests are poisoned")?;
        Ok(written.clone())
    }

    /// The number of requests received so far.
    fn calls(&self) -> TestResult<usize> {
        Ok(self.requests()?.len())
    }
}

impl BundledFonts for Fake {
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

impl PdfWriter for Fake {
    fn font_bundle(&self) -> &'static str {
        "fake"
    }

    fn write(&self, request: &PdfRequest<'_>) -> Result<Vec<u8>, PdfError> {
        let poisoned = || PdfError::Writing("the fake's state is poisoned".into());
        let mut written = self.written.lock().map_err(|_| poisoned())?;
        written.push(Written {
            svg: request.svg.to_owned(),
            view_box: request.view_box,
            pages: request.pages.to_vec(),
        });
        let answer = self.answer.lock().map_err(|_| poisoned())?;
        match &answer.failure {
            Some(failure) => Err(failure.clone()),
            None => Ok(answer.bytes.clone()),
        }
    }
}

/// The application with the format codecs and the PNG decoder that the SVG tests attach, and no
/// PDF writer or rasterizer. Without a format codec, `document.export` is not executable.
fn base(path: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(path))
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
        .with_image_decoder(EmbeddedPngDecoder)
}

/// `base` with the bundled-font PDF writer.
fn real_pdf(path: &Path) -> App {
    base(path).with_pdf_writer(KrillaPdfWriter::new())
}

/// `base` with the bundled-font PDF writer and the PNG rasterizer, so that one document is exported
/// in both formats.
fn both(path: &Path) -> App {
    base(path)
        .with_rasterizer(ResvgRasterizer::new())
        .with_pdf_writer(KrillaPdfWriter::new())
}

/// `base` with `fake` as its PDF writer. The test keeps its clone of `fake` to read the requests.
fn with_fake(fake: &Fake) -> impl FnOnce(&Path) -> App {
    let fake = fake.clone();
    move |path: &Path| base(path).with_pdf_writer(fake)
}

/// One request through `Application::execute`, as its JSON reply. Every request gets an ID of its
/// own, so no request repeats an earlier one.
fn send(application: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    let number = NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    let request = json!({
        "contract": 1,
        "request_id": format!("pdf-export-{number}"),
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    Ok(serde_json::to_value(
        application.execute(request.to_string().as_bytes()),
    )?)
}

/// A fresh document in a fresh repository, with the application that `build` makes.
fn setup(build: impl FnOnce(&Path) -> App) -> TestResult<(App, TempDir, String)> {
    let directory = tempfile::tempdir()?;
    let application = build(directory.path());
    let created = send(&application, "document.create", json!({}))?;
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or("document.create returned no document id")?
        .to_owned();
    Ok((application, directory, id))
}

/// Applies `commands` to document `id` at revision 0 as one transaction, which must be accepted.
fn transact(application: &App, id: &str, commands: &[Value]) -> TestResult {
    let reply = send(
        application,
        "document.transaction",
        json!({"document_id": id, "expected_revision": 0, "commands": commands}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(())
}

/// The `document.snapshot` result of document `id`: its document, session and history state.
fn snapshot(application: &App, id: &str) -> TestResult<Value> {
    let reply = send(application, "document.snapshot", json!({"document_id": id}))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply["result"].clone())
}

/// `render.scene` of document `id`, as its JSON reply.
fn render_scene(application: &App, id: &str) -> TestResult<Value> {
    send(application, "render.scene", json!({"document_id": id}))
}

/// The SVG export of document `id`, whose view box and losses a PDF export shares.
fn svg(application: &App, id: &str) -> TestResult<Value> {
    send(
        application,
        "document.export",
        json!({"format": "svg", "document_id": id}),
    )
}

/// One `document.export` request with `parameters`, as its JSON reply.
fn export(application: &App, parameters: Value) -> TestResult<Value> {
    send(application, "document.export", parameters)
}

/// The parameters of a PDF export of document `id`, which takes no option of its own.
fn pdf_parameters(id: &str) -> Value {
    json!({"format": "pdf", "document_id": id})
}

/// The parameters of a PNG export of document `id` at 72 dpi, the lowest dpi that a PNG takes.
fn png_parameters(id: &str) -> Value {
    json!({"format": "png", "document_id": id, "dpi": 72})
}

/// The carbon chain of the PNG tests: two carbons and an oxygen in a row, all within about 60 pt
/// of the origin.
fn chain() -> Vec<Value> {
    vec![
        json!({"op":"add_atom","element":"C","position":{"x":0,"y":0}}),
        json!({"op":"add_atom","element":"C","position":{"x":26,"y":-15},"bond_to":{"atom":"a1","order":"single"}}),
        json!({"op":"add_atom","element":"O","position":{"x":52,"y":0},"bond_to":{"atom":"a2","order":"single"}}),
    ]
}

/// An `add_atom` command for an unbonded carbon at (`x`, `y`) pt.
fn carbon(x: f64, y: f64) -> Value {
    json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": y}})
}

/// The `set_page_setup` command for a custom grid of `columns` by `rows` square cells, `size` pt on
/// a side, with a 20 pt margin on every side. The top-left corner of the first cell is at `origin`.
fn grid(size: f64, columns: u16, rows: u16, origin: (f64, f64)) -> Value {
    json!({"op": "set_page_setup", "page_setup": {
        "preset": "custom",
        "size_pt": {"width": size, "height": size},
        "margins_pt": {"top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0},
        "origin_pt": {"x": origin.0, "y": origin.1},
        "columns": columns,
        "rows": rows,
    }})
}

/// The `set_page_setup` command for one A4 portrait cell with 36 pt margins, whose top-left corner
/// is at `origin` in pt.
fn a4_grid(origin: (f64, f64)) -> Value {
    json!({"op": "set_page_setup", "page_setup": {
        "preset": "a4",
        "size_pt": {"width": 595.2756, "height": 841.8898},
        "margins_pt": {"top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0},
        "origin_pt": {"x": origin.0, "y": origin.1},
        "columns": 1,
        "rows": 1,
    }})
}

/// A 2 x 2 grid of 200 pt cells from (-60, -60) pt, with the chain in cell 0. The chain lies inside
/// the printable area of that cell, so the export asks for no consent.
fn inside_commands() -> Vec<Value> {
    let mut commands = vec![grid(200.0, 2, 2, (-60.0, -60.0))];
    commands.extend(chain());
    commands
}

/// A 1 x 1 grid of one 200 pt cell whose left edge is at x = 0 pt, with the chain in it. The
/// printable area of the cell begins at x = 20 pt, and the chain's ink reaches past its left edge,
/// so the chain crosses the left margin of cell 0.
fn crossing_commands() -> Vec<Value> {
    let mut commands = vec![grid(200.0, 1, 1, (0.0, -60.0))];
    commands.extend(chain());
    commands
}

/// An A4 cell at (-100, -100) pt, with an unbonded carbon at the origin that lies on the cell, and
/// an unbonded carbon 20,000 pt away that lies on no cell.
fn off_grid_commands() -> Vec<Value> {
    vec![
        a4_grid((-100.0, -100.0)),
        carbon(0.0, 0.0),
        carbon(20_000.0, 0.0),
    ]
}

/// The chain with serif labels. The label font is a document setting, so its substitution names
/// the settings and needs no consent.
fn serif_chain() -> Vec<Value> {
    let mut commands = vec![json!({"op": "update_settings", "label_font": "serif"})];
    commands.extend(chain());
    commands
}

/// An `add_caption` command at (0, 60) pt whose runs are `runs`, a JSON array.
fn caption_command(runs: Value) -> Value {
    json!({"op": "add_caption", "anchor": {"x": 0, "y": 60}, "runs": runs})
}

/// The ID of the one instance in the snapshot `snapshot`.
fn instance_id(snapshot: &Value) -> TestResult<String> {
    let objects = snapshot["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the snapshot has no scene objects")?;
    let instance = objects
        .iter()
        .find(|object| object["kind"] == "instance")
        .ok_or("the snapshot has no instance")?;
    Ok(instance["id"]
        .as_str()
        .ok_or("the instance has no id")?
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

/// The base64 text of a PDF export's content.
fn content(reply: &Value) -> TestResult<&str> {
    reply["result"]["content"]
        .as_str()
        .ok_or_else(|| format!("no PDF content in {reply}").into())
}

/// The bytes that a PDF export's content decodes to.
fn pdf_bytes(reply: &Value) -> TestResult<Vec<u8>> {
    let text = content(reply)?;
    transport_base64::decode(text)
        .map_err(|error| format!("the content is not canonical base64: {error:?}").into())
}

/// The bytes of a whole reply as an adapter writes it: its compact JSON.
fn reply_bytes(reply: &Value) -> TestResult<usize> {
    Ok(serde_json::to_vec(reply)?.len())
}

/// A page as `render.scene` and the PDF reply write a rectangle: its origin and its size, in pt.
fn rect_json(page: &PdfPage) -> Value {
    json!({"x": page.x, "y": page.y, "width": page.width, "height": page.height})
}

/// The `feature` of each loss in the report of `reply`, in report order.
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

/// The loss of `feature` in the report of `reply`.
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

/// `parameters` with `accepted_losses` set to `digest`.
fn with_digest(mut parameters: Value, digest: String) -> Value {
    parameters["accepted_losses"] = json!(digest);
    parameters
}

/// The export of `parameters`, repeated with the digest of its consent refusal as `accepted_losses`
/// when the export asks for consent. Any other reply is returned as it is.
fn export_accepting_consent(application: &App, parameters: Value) -> TestResult<Value> {
    let first = export(application, parameters.clone())?;
    if first["diagnostics"][0]["code"] != "loss_consent_required" {
        return Ok(first);
    }
    export(application, with_digest(parameters, loss_digest(&first)?))
}

/// The PDF export of the chain when the writer answers with `bytes` bytes of PDF.
fn export_returning(bytes: usize) -> TestResult<Value> {
    let fake = Fake::answering(vec![0; bytes]);
    let (application, _directory, id) = setup(with_fake(&fake))?;
    transact(&application, &id, &chain())?;
    export(&application, pdf_parameters(&id))
}

/// Asserts that the pages of a PDF `reply` are the cells of `scene` in order, each the size of its
/// cell, and that the writer was given the rectangles of those cells in the same order.
fn assert_pages_are_cells(reply: &Value, pages: &[PdfPage], scene: &Value) -> TestResult {
    let cells = scene["result"]["pages"]["cells"]
        .as_array()
        .ok_or("render.scene has no page cells")?;
    let sizes: Vec<Value> = cells
        .iter()
        .map(|cell| {
            json!({
                "index": cell["index"],
                "width_pt": cell["rect_pt"]["width"],
                "height_pt": cell["rect_pt"]["height"],
            })
        })
        .collect();
    assert_eq!(reply["result"]["pages"], Value::Array(sizes), "{reply}");
    let rects: Vec<Value> = cells.iter().map(|cell| cell["rect_pt"].clone()).collect();
    let written: Vec<Value> = pages.iter().map(rect_json).collect();
    assert_eq!(
        written, rects,
        "the writer is given each cell's rectangle, in cell order: {reply}"
    );
    Ok(())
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

#[test]
fn without_a_page_setup_the_pdf_is_one_page_sized_to_the_svg_view_box() -> TestResult {
    let (application, _directory, id) = setup(real_pdf)?;
    transact(&application, &id, &chain())?;
    let vector = svg(&application, &id)?;
    let reply = export(&application, pdf_parameters(&id))?;
    assert_eq!(reply["outcome"], "partial", "{reply}");
    assert_eq!(reply["diagnostics"], json!([]), "{reply}");
    assert_eq!(reply["model_id"], PDF_MODEL, "{reply}");
    assert_eq!(reply["result"]["media_type"], "application/pdf", "{reply}");
    assert_eq!(reply["result"]["page_count"], json!(1), "{reply}");
    assert_eq!(reply["result"]["font_bundle"], FONT_BUNDLE, "{reply}");
    let (width, height) = view_box_size(&vector)?;
    assert_eq!(
        reply["result"]["pages"],
        json!([{"index": 0, "width_pt": width, "height_pt": height}]),
        "one page the size of the SVG view box: {reply}"
    );
    assert_eq!(reply["loss_report"], vector["loss_report"], "{reply}");
    let bytes = pdf_bytes(&reply)?;
    assert!(
        bytes.starts_with(PDF_SIGNATURE),
        "the content begins with {:?}: {reply}",
        bytes.get(..PDF_SIGNATURE.len())
    );
    Ok(())
}

#[test]
fn with_a_page_setup_every_cell_is_a_page_in_render_scene_order() -> TestResult {
    let fake = Fake::answering(vec![1, 2, 3]);
    let (application, _directory, id) = setup(with_fake(&fake))?;
    transact(&application, &id, &inside_commands())?;
    let vector = svg(&application, &id)?;
    let scene = render_scene(&application, &id)?;
    let reply = export(&application, pdf_parameters(&id))?;
    assert_eq!(reply["outcome"], "partial", "{reply}");
    assert_eq!(reply["result"]["page_count"], json!(4), "{reply}");
    assert_eq!(reply["result"]["font_bundle"], "fake", "{reply}");
    let requests = fake.requests()?;
    let [request] = requests.as_slice() else {
        return Err(format!("expected one request, found {}", requests.len()).into());
    };
    assert_eq!(
        Some(request.svg.as_str()),
        vector["result"]["content"].as_str(),
        "the writer is given the SVG export's text"
    );
    assert_eq!(
        serde_json::to_value(request.view_box)?,
        vector["result"]["view_box"],
        "the writer is given the SVG export's view box"
    );
    assert_pages_are_cells(&reply, &request.pages, &scene)?;
    Ok(())
}

#[test]
fn an_empty_drawing_without_a_setup_is_refused_before_any_page_is_written() -> TestResult {
    let fake = Fake::answering(vec![1, 2, 3]);
    let (application, _directory, id) = setup(with_fake(&fake))?;
    let reply = export(&application, pdf_parameters(&id))?;
    assert_eq!(
        reply["diagnostics"][0]["code"], "pdf_empty_drawing",
        "{reply}"
    );
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    assert_eq!(fake.calls()?, 0, "an empty drawing is never written");
    Ok(())
}

#[test]
fn an_empty_drawing_with_a_setup_is_written_as_blank_pages() -> TestResult {
    let fake = Fake::answering(vec![1, 2, 3]);
    let (application, _directory, id) = setup(with_fake(&fake))?;
    transact(&application, &id, &[grid(200.0, 1, 2, (0.0, 0.0))])?;
    let scene = render_scene(&application, &id)?;
    let reply = export(&application, pdf_parameters(&id))?;
    assert_eq!(
        reply["outcome"], "ok",
        "an empty drawing has no loss once the page setup is laid out: {reply}"
    );
    assert_eq!(reply["loss_report"], json!([]), "{reply}");
    assert_eq!(reply["result"]["page_count"], json!(2), "{reply}");
    let requests = fake.requests()?;
    let [request] = requests.as_slice() else {
        return Err(format!("expected one request, found {}", requests.len()).into());
    };
    assert_eq!(
        serde_json::to_value(request.view_box)?,
        json!({"x": 0.0, "y": 0.0, "width": 0.0, "height": 0.0}),
        "an empty drawing has an empty view box"
    );
    assert_pages_are_cells(&reply, &request.pages, &scene)?;
    Ok(())
}

#[test]
fn the_page_setup_is_no_loss_and_the_drawing_losses_are_the_svg_losses() -> TestResult {
    let (application, _directory, id) = setup(both)?;
    transact(&application, &id, &inside_commands())?;
    let vector = svg(&application, &id)?;
    let reply = export(&application, pdf_parameters(&id))?;
    assert_eq!(
        features(&vector)?,
        ["chemical_graph", "page_setup"],
        "{vector}"
    );
    assert_eq!(reply["outcome"], "partial", "{reply}");
    assert_eq!(
        features(&reply)?,
        ["chemical_graph"],
        "the pages lay the page setup out, so it is not a loss: {reply}"
    );
    let svg_rows = vector["loss_report"]
        .as_array()
        .ok_or("the SVG reply has no loss_report")?;
    let drawn_rows: Vec<Value> = svg_rows
        .iter()
        .filter(|loss| loss["feature"] != "page_setup")
        .cloned()
        .collect();
    assert_eq!(reply["loss_report"], Value::Array(drawn_rows), "{reply}");
    Ok(())
}

#[test]
fn the_losses_are_the_svg_losses_then_the_page_rows_then_the_raster_rows() -> TestResult {
    let (application, _directory, id) = setup(both)?;
    let mut commands = crossing_commands();
    commands.push(json!({"op": "update_settings", "label_font": "serif"}));
    commands.push(carbon(2_000.0, 0.0));
    transact(&application, &id, &commands)?;
    let refused = export(&application, pdf_parameters(&id))?;
    assert_eq!(
        refused["diagnostics"][0]["code"], "loss_consent_required",
        "{refused}"
    );
    assert_eq!(
        refused["diagnostics"][0]["details"]["features"],
        json!(["pdf_page_crossing", "pdf_off_grid"]),
        "{refused}"
    );
    let accepted = export(
        &application,
        with_digest(pdf_parameters(&id), loss_digest(&refused)?),
    )?;
    assert_eq!(accepted["outcome"], "partial", "{accepted}");
    assert_eq!(
        features(&accepted)?,
        [
            "chemical_graph",
            "pdf_page_crossing",
            "pdf_off_grid",
            "raster_font_substituted",
        ],
        "the SVG losses without the page setup come first, then the page rows, then the raster rows: {accepted}"
    );
    let picture = export(&application, png_parameters(&id))?;
    assert_eq!(
        features(&picture)?,
        ["chemical_graph", "page_setup", "raster_font_substituted"],
        "{picture}"
    );
    assert_eq!(
        loss_of(&accepted, "chemical_graph")?,
        loss_of(&picture, "chemical_graph")?,
        "the chemical graph row is the PNG's: {accepted}"
    );
    assert_eq!(
        loss_of(&accepted, "raster_font_substituted")?,
        loss_of(&picture, "raster_font_substituted")?,
        "the raster row is the PNG's: {accepted}"
    );
    Ok(())
}

#[test]
fn the_pdf_and_the_png_report_the_same_raster_losses() -> TestResult {
    let cases: [(&str, Vec<Value>, &[&str]); 3] = [
        (
            "bold-italic-caption",
            vec![caption_command(json!([{
                "text": "A",
                "script": "baseline",
                "weight": "bold",
                "style": "italic",
                "font": "sans-serif",
            }]))],
            &["raster_font_substituted"],
        ),
        (
            "serif-labels",
            serif_chain(),
            &["chemical_graph", "raster_font_substituted"],
        ),
        (
            "missing-glyph",
            vec![caption_command(
                json!([{"text": "A\u{21CC}B", "script": "baseline"}]),
            )],
            &["raster_glyph_missing"],
        ),
    ];
    for (name, commands, expected) in cases {
        let (application, _directory, id) = setup(both)?;
        transact(&application, &id, &commands)?;
        let pdf = export_accepting_consent(&application, pdf_parameters(&id))?;
        let png = export_accepting_consent(&application, png_parameters(&id))?;
        assert_eq!(features(&pdf)?, expected, "{name}: {pdf}");
        assert_eq!(features(&png)?, expected, "{name}: {png}");
        assert!(pdf["result"]["content"].is_string(), "{name}: {pdf}");
        assert!(png["result"]["content"].is_string(), "{name}: {png}");
        assert_eq!(
            pdf["loss_report"], png["loss_report"],
            "{name}: the PDF and the PNG report the same losses"
        );
    }
    Ok(())
}

#[test]
fn a_crossing_unit_needs_consent_and_is_named_by_its_cell() -> TestResult {
    let (application, _directory, id) = setup(real_pdf)?;
    transact(&application, &id, &crossing_commands())?;
    let instance = instance_id(&snapshot(&application, &id)?)?;
    let refused = export(&application, pdf_parameters(&id))?;
    assert_eq!(
        refused["diagnostics"][0]["code"], "loss_consent_required",
        "{refused}"
    );
    assert_eq!(refused["outcome"], "error", "{refused}");
    assert!(refused["result"].is_null(), "{refused}");
    assert_eq!(
        refused["diagnostics"][0]["details"]["features"],
        json!(["pdf_page_crossing"]),
        "{refused}"
    );
    let crossing = &refused["diagnostics"][0]["details"]["losses"][0];
    assert_eq!(crossing["feature"], "pdf_page_crossing", "{refused}");
    assert_eq!(
        crossing["source_path"], "document.page_setup.cells[0]",
        "{refused}"
    );
    assert_eq!(crossing["disposition"], "dropped", "{refused}");
    assert_eq!(crossing["semantic_impact"], "rendering", "{refused}");
    let reason = reason_of(crossing)?;
    assert!(
        reason.contains(&format!("cell 0: {instance}[a1, a2, a3]")),
        "the reason names the unit in its cell: {reason}"
    );
    let accepted = export(
        &application,
        with_digest(pdf_parameters(&id), loss_digest(&refused)?),
    )?;
    assert_eq!(accepted["outcome"], "partial", "{accepted}");
    assert!(accepted["result"]["content"].is_string(), "{accepted}");
    assert_eq!(
        features(&accepted)?,
        ["chemical_graph", "pdf_page_crossing"],
        "{accepted}"
    );
    Ok(())
}

#[test]
fn an_off_grid_unit_needs_consent_and_is_named() -> TestResult {
    let (application, _directory, id) = setup(real_pdf)?;
    transact(&application, &id, &off_grid_commands())?;
    let instance = instance_id(&snapshot(&application, &id)?)?;
    let refused = export(&application, pdf_parameters(&id))?;
    assert_eq!(
        refused["diagnostics"][0]["code"], "loss_consent_required",
        "{refused}"
    );
    assert_eq!(refused["outcome"], "error", "{refused}");
    assert!(refused["result"].is_null(), "{refused}");
    assert_eq!(
        refused["diagnostics"][0]["details"]["features"],
        json!(["pdf_off_grid"]),
        "{refused}"
    );
    let off_grid = &refused["diagnostics"][0]["details"]["losses"][0];
    assert_eq!(off_grid["feature"], "pdf_off_grid", "{refused}");
    assert_eq!(off_grid["source_path"], "document.atoms[a2]", "{refused}");
    assert_eq!(off_grid["disposition"], "dropped", "{refused}");
    assert_eq!(off_grid["semantic_impact"], "rendering", "{refused}");
    assert!(
        reason_of(off_grid)?.contains(&format!("{instance}[a2]")),
        "the reason names the unit that lies on no cell: {refused}"
    );
    let accepted = export(
        &application,
        with_digest(pdf_parameters(&id), loss_digest(&refused)?),
    )?;
    assert_eq!(accepted["outcome"], "partial", "{accepted}");
    assert!(accepted["result"]["content"].is_string(), "{accepted}");
    assert_eq!(
        features(&accepted)?,
        ["chemical_graph", "pdf_off_grid"],
        "{accepted}"
    );
    Ok(())
}

#[test]
fn the_digest_binds_the_pdf_bytes() -> TestResult {
    let fake = Fake::answering(vec![0xA]);
    let (application, _directory, id) = setup(with_fake(&fake))?;
    transact(&application, &id, &off_grid_commands())?;
    let refused = export(&application, pdf_parameters(&id))?;
    let digest = loss_digest(&refused)?;
    fake.set_bytes(vec![0xB])?;
    let changed = export(
        &application,
        with_digest(pdf_parameters(&id), digest.clone()),
    )?;
    assert_eq!(
        changed["diagnostics"][0]["code"], "loss_consent_changed",
        "the consent for other bytes is not accepted: {changed}"
    );
    assert_eq!(changed["outcome"], "error", "{changed}");
    assert!(changed["result"].is_null(), "{changed}");
    // The same bytes accept the same losses, so the refusal above is the bytes' doing.
    fake.set_bytes(vec![0xA])?;
    let accepted = export(&application, with_digest(pdf_parameters(&id), digest))?;
    assert_eq!(accepted["outcome"], "partial", "{accepted}");
    assert!(accepted["result"]["content"].is_string(), "{accepted}");
    Ok(())
}

#[test]
fn a_page_side_over_14400_pt_is_refused_without_a_page_setup() -> TestResult {
    let fake = Fake::answering(vec![1, 2, 3]);
    let (application, _directory, id) = setup(with_fake(&fake))?;
    transact(
        &application,
        &id,
        &[carbon(0.0, 0.0), carbon(20_000.0, 0.0)],
    )?;
    let (width, _height) = view_box_size(&svg(&application, &id)?)?;
    assert!(
        width > PAGE_SIDE_LIMIT_PT,
        "the drawing must be wider than a page may be, got {width} pt"
    );
    let reply = export(&application, pdf_parameters(&id))?;
    assert_eq!(reply["diagnostics"][0]["code"], "pdf_too_large", "{reply}");
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    let details = &reply["diagnostics"][0]["details"];
    assert_eq!(details["width_pt"].as_f64(), Some(width), "{reply}");
    assert_eq!(
        details["max_page_side_pt"].as_f64(),
        Some(PAGE_SIDE_LIMIT_PT),
        "{reply}"
    );
    assert_eq!(
        fake.calls()?,
        0,
        "a page that is too large is never written"
    );
    Ok(())
}

#[test]
fn a_reply_over_the_limit_is_refused_though_its_pdf_fits() -> TestResult {
    // The PDF's base64 text is exactly the limit. The snapshot and the losses make the reply larger,
    // by the bytes that a three-byte PDF's reply takes beside its text.
    let small = export_returning(3)?;
    let rest = reply_bytes(&small)? - content(&small)?.len();
    let reply = export_returning(LIMIT_PDF)?;
    assert_eq!(reply["diagnostics"][0]["code"], "pdf_too_large", "{reply}");
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    let details = &reply["diagnostics"][0]["details"];
    assert_eq!(details["content_bytes"], json!(REPLY_LIMIT), "{reply}");
    assert_eq!(details["reply_bytes"], json!(rest + REPLY_LIMIT), "{reply}");
    assert_eq!(details["max_reply_bytes"], json!(REPLY_LIMIT), "{reply}");
    Ok(())
}

#[test]
fn a_pdf_whose_base64_text_is_over_the_limit_is_refused_without_a_reply_size() -> TestResult {
    let reply = export_returning(LIMIT_PDF + 1)?;
    assert_eq!(reply["diagnostics"][0]["code"], "pdf_too_large", "{reply}");
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    let details = &reply["diagnostics"][0]["details"];
    assert_eq!(details["content_bytes"], json!(REPLY_LIMIT + 4), "{reply}");
    assert_eq!(details["max_reply_bytes"], json!(REPLY_LIMIT), "{reply}");
    assert!(
        details.get("reply_bytes").is_none(),
        "no reply could hold the text, so no reply size is measured: {reply}"
    );
    Ok(())
}

#[test]
fn a_pdf_export_without_a_writer_is_unsupported() -> TestResult {
    let (application, _directory, id) = setup(base)?;
    transact(&application, &id, &chain())?;
    let reply = export(&application, pdf_parameters(&id))?;
    assert_eq!(
        reply["diagnostics"][0]["code"], "pdf_writer_unavailable",
        "{reply}"
    );
    assert_eq!(reply["outcome"], "unsupported", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    Ok(())
}

#[test]
fn malformed_pdf_parameters_are_invalid_requests_that_write_nothing() -> TestResult {
    let fake = Fake::answering(vec![1, 2, 3]);
    let (application, _directory, id) = setup(with_fake(&fake))?;
    transact(&application, &id, &chain())?;
    // The valid request is written, so each refusal below is the parameters' own.
    let valid = export(&application, pdf_parameters(&id))?;
    assert_eq!(valid["outcome"], "partial", "{valid}");
    for (name, parameters) in [
        (
            "unknown-field",
            json!({"format": "pdf", "document_id": id, "dpi": 96}),
        ),
        (
            "accepted-losses-not-text",
            json!({"format": "pdf", "document_id": id, "accepted_losses": 5}),
        ),
        ("no-document-id", json!({"format": "pdf"})),
    ] {
        let reply = export(&application, parameters)?;
        assert_eq!(
            reply["diagnostics"][0]["code"], "invalid_request",
            "{name}: {reply}"
        );
        assert_eq!(reply["outcome"], "error", "{name}: {reply}");
        assert!(reply["result"].is_null(), "{name}: {reply}");
    }
    assert_eq!(fake.calls()?, 1, "only the valid request is written");
    Ok(())
}

#[test]
fn a_writer_that_fails_is_a_pdf_render_failure() -> TestResult {
    for (name, failure, detail) in [
        (
            "writing",
            PdfError::Writing("disk full".into()),
            "disk full",
        ),
        (
            "invalid-svg",
            PdfError::InvalidSvg("unexpected end".into()),
            "unexpected end",
        ),
    ] {
        let fake = Fake::failing(failure);
        let (application, _directory, id) = setup(with_fake(&fake))?;
        transact(&application, &id, &chain())?;
        let reply = export(&application, pdf_parameters(&id))?;
        assert_eq!(
            reply["diagnostics"][0]["code"], "pdf_render_failed",
            "{name}: {reply}"
        );
        assert_eq!(reply["outcome"], "error", "{name}: {reply}");
        assert!(reply["result"].is_null(), "{name}: {reply}");
        let message = reply["diagnostics"][0]["message"]
            .as_str()
            .ok_or("the refusal has no message")?;
        assert!(
            message.contains(detail),
            "{name}: the writer's message is shown: {reply}"
        );
        assert_eq!(fake.calls()?, 1, "{name}: the writer was asked once");
    }
    Ok(())
}

#[test]
fn importing_a_pdf_is_unsupported_and_leaves_the_document_unchanged() -> TestResult {
    let (application, _directory, id) = setup(real_pdf)?;
    transact(&application, &id, &chain())?;
    let before = snapshot(&application, &id)?;
    // The expected revision is the current one, so only the format can refuse the import. The
    // source is the base64 of `%PDF-1.4`, which a PDF import would have to read.
    let reply = send(
        &application,
        "document.import",
        json!({"document_id": id, "expected_revision": 1, "format": "pdf", "source": "JVBERi0xLjQ=", "preview": true}),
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
fn the_wording_lists_pdf_beside_svg_only_with_a_writer() -> TestResult {
    let directory = tempfile::tempdir()?;
    let with_writer = Application::new(
        LocalCapabilities,
        FileDocumentRepository::new(directory.path()),
    )
    .with_ctfile_codec(V2000Codec)
    .with_pdf_writer(Fake::answering(Vec::new()));
    let catalog = catalog_of(&with_writer)?;
    let (label, description) = conversion(&catalog)?;
    assert_eq!(label, "MOL/SDF, SVG and PDF subsets", "{label}");
    assert!(
        description.contains(
            "Write a PDF of the same drawing with bundled fonts, one page per page-setup cell or one page sized to the drawing (export only, base64 over JSON), under the same consent rule."
        ),
        "{description}"
    );
    assert!(
        note(&catalog, "document.export")?.contains("(format pdf, export only, base64 over JSON)"),
        "the export note names the PDF format"
    );
    assert!(
        !note(&catalog, "document.import")?.contains("format pdf"),
        "the import note does not name PDF"
    );

    // Without a writer the same codec lists neither the PDF sentence nor the PDF export.
    let without_writer = Application::new(
        LocalCapabilities,
        FileDocumentRepository::new(directory.path()),
    )
    .with_ctfile_codec(V2000Codec);
    let catalog = catalog_of(&without_writer)?;
    let (label, description) = conversion(&catalog)?;
    assert_eq!(label, "MOL/SDF and SVG subsets", "{label}");
    assert!(!description.contains("Write a PDF"), "{description}");
    assert!(
        !note(&catalog, "document.export")?.contains("format pdf"),
        "the export note does not name PDF without a writer"
    );
    Ok(())
}

#[test]
fn a_writer_without_a_format_codec_is_not_executable() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = Application::new(
        LocalCapabilities,
        FileDocumentRepository::new(directory.path()),
    )
    .with_pdf_writer(Fake::answering(Vec::new()));
    let catalog = catalog_of(&application)?;
    assert_eq!(
        operation_row(&catalog, "document.export")?["execution"],
        "not_implemented",
        "document.export is not executable without a format codec"
    );
    let reply = export(&application, pdf_parameters(MISSING_DOCUMENT))?;
    assert_eq!(
        reply["diagnostics"][0]["code"], "operation_not_implemented",
        "{reply}"
    );
    assert_eq!(reply["outcome"], "unsupported", "{reply}");
    assert!(reply["result"].is_null(), "{reply}");
    Ok(())
}

#[test]
fn the_export_changes_neither_the_revision_nor_the_history() -> TestResult {
    let (application, _directory, id) = setup(real_pdf)?;
    transact(&application, &id, &chain())?;
    let before = snapshot(&application, &id)?;
    assert_eq!(before["session"]["undo_depth"], json!(1), "{before}");
    let reply = export(&application, pdf_parameters(&id))?;
    assert_eq!(reply["outcome"], "partial", "{reply}");
    let after = snapshot(&application, &id)?;
    assert_eq!(
        after["document"]["revision"], before["document"]["revision"],
        "{after}"
    );
    assert_eq!(
        after["session"]["undo_depth"], before["session"]["undo_depth"],
        "{after}"
    );
    assert_eq!(
        after["session"]["redo_depth"], before["session"]["redo_depth"],
        "{after}"
    );
    assert_eq!(after, before, "the export changes nothing");
    Ok(())
}
