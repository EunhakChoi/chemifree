//! The region of an SVG, PNG or PDF export (P40 S5): `parameters.region` draws the whole drawing (the
//! default), one page cell of the page setup, or the whole units that a selection touches. Each test
//! reads the replies of `document.export` and compares them with an oracle computed another way: the
//! drawing of the same units alone, the cell rectangles of `render.scene`, or the losses of the drawing
//! export. The real `ResvgRasterizer` draws the pictures and the real `KrillaPdfWriter` writes the
//! PDFs, except where a test reads the pages that a PDF writer is given.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chemifree_application::Application;
use chemifree_application::pdf::{PdfError, PdfPage, PdfRequest, PdfWriter};
use chemifree_application::raster::{BundledFace, BundledFonts, FaceRequest};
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

/// The formats that take a region.
const FORMATS: [&str; 3] = ["svg", "png", "pdf"];
/// The counter behind the request IDs, so that no two requests of this binary share one.
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);

/// A PDF writer that draws nothing. It records the pages of each request and answers with three
/// bytes. Its faces are exact and cover every character, so it reports no raster loss. A clone shares
/// the record, so a test can read the requests after the writer is connected.
#[derive(Clone, Default)]
struct Fake {
    requested: Arc<Mutex<Vec<Vec<PdfPage>>>>,
}

impl Fake {
    /// The pages of each request received so far, in the order that they arrived.
    fn requests(&self) -> TestResult<Vec<Vec<PdfPage>>> {
        let requested = self
            .requested
            .lock()
            .map_err(|_| "the fake's record is poisoned")?;
        Ok(requested.clone())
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
        let poisoned = || PdfError::Writing("the fake's record is poisoned".into());
        let mut requested = self.requested.lock().map_err(|_| poisoned())?;
        requested.push(request.pages.to_vec());
        Ok(vec![1, 2, 3])
    }
}

/// The application with the codecs and the PNG decoder that an export needs, and no rasterizer and no
/// PDF writer.
fn base(path: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(path))
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
        .with_image_decoder(EmbeddedPngDecoder)
}

/// `base` with the PNG rasterizer and the bundled-font PDF writer, so that every format is exported.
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

/// One request through `Application::execute`, as its JSON reply. Every request gets an ID of its own,
/// so no request repeats an earlier one.
fn send(application: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    let number = NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    let request = json!({
        "contract": 1,
        "request_id": format!("export-region-{number}"),
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    Ok(serde_json::to_value(
        application.execute(request.to_string().as_bytes()),
    )?)
}

/// A new empty document in `application`, and its ID.
fn create(application: &App) -> TestResult<String> {
    let created = send(application, "document.create", json!({}))?;
    Ok(created["result"]["document"]["id"]
        .as_str()
        .ok_or("document.create returned no document id")?
        .to_owned())
}

/// A new document in a new repository, with the application that `build` makes.
fn setup(build: impl FnOnce(&Path) -> App) -> TestResult<(App, TempDir, String)> {
    let directory = tempfile::tempdir()?;
    let application = build(directory.path());
    let id = create(&application)?;
    Ok((application, directory, id))
}

/// Applies the transaction `parameters`, which must be accepted.
fn apply(application: &App, parameters: Value) -> TestResult {
    let reply = send(application, "document.transaction", parameters)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(())
}

/// Applies `commands` to document `id` at `expected_revision` as one transaction.
fn transact_at(
    application: &App,
    id: &str,
    expected_revision: u64,
    commands: &[Value],
) -> TestResult {
    apply(
        application,
        json!({"document_id": id, "expected_revision": expected_revision, "commands": commands}),
    )
}

/// Applies `commands` to document `id` at revision 0 as one transaction.
fn transact(application: &App, id: &str, commands: &[Value]) -> TestResult {
    transact_at(application, id, 0, commands)
}

/// The `document.snapshot` result of document `id`: its document, session and history state.
fn snapshot(application: &App, id: &str) -> TestResult<Value> {
    let reply = send(application, "document.snapshot", json!({"document_id": id}))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply["result"].clone())
}

/// The revision of document `id`, as its snapshot reports it.
fn revision(application: &App, id: &str) -> TestResult<Value> {
    Ok(snapshot(application, id)?["document"]["revision"].clone())
}

/// `render.scene` of document `id`, as its JSON reply, which must be accepted.
fn render_scene(application: &App, id: &str) -> TestResult<Value> {
    let reply = send(application, "render.scene", json!({"document_id": id}))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply)
}

/// One `document.export` request with `parameters`, as its JSON reply.
fn export(application: &App, parameters: Value) -> TestResult<Value> {
    send(application, "document.export", parameters)
}

/// The SVG export of the whole drawing of document `id`.
fn svg(application: &App, id: &str) -> TestResult<Value> {
    export(application, export_parameters("svg", id, None))
}

/// The parameters of a `document.export` of document `id` in `format`, drawing `region` when one is
/// given. A PNG is at 72 dpi, the lowest dpi that a PNG takes, so that one pt is one pixel.
fn export_parameters(format: &str, id: &str, region: Option<Value>) -> Value {
    let mut parameters = json!({"format": format, "document_id": id});
    if format == "png" {
        parameters["dpi"] = json!(72);
    }
    if let Some(region) = region {
        parameters["region"] = region;
    }
    parameters
}

/// The region of the page cell at row-major `index`.
fn page(index: u64) -> Value {
    json!({"kind": "page", "index": index})
}

/// The region of the whole units that the `selection` touches, in the `selection_scope` shape.
fn selection(ids: Value) -> Value {
    json!({"kind": "selection", "selection": ids})
}

/// The carbon chain of the region tests: two carbons and an oxygen in a row, all within about 60 pt of
/// the origin.
fn chain() -> Vec<Value> {
    vec![
        json!({"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}}),
        json!({"op": "add_atom", "element": "C", "position": {"x": 26, "y": -15}, "bond_to": {"atom": "a1", "order": "single"}}),
        json!({"op": "add_atom", "element": "O", "position": {"x": 52, "y": 0}, "bond_to": {"atom": "a2", "order": "single"}}),
    ]
}

/// An `add_atom` command for an unbonded carbon at (`x`, `y`) pt.
fn carbon(x: f64, y: f64) -> Value {
    json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": y}})
}

/// An `add_graphic` command for a line from (`x1`, `y1`) to (`x2`, `y2`) pt.
fn line(x1: f64, y1: f64, x2: f64, y2: f64) -> Value {
    json!({"op": "add_graphic", "shape": "line", "points": [{"x": x1, "y": y1}, {"x": x2, "y": y2}]})
}

/// The `set_page_setup` command for a custom grid of `columns` by `rows` square cells, `size` pt on a
/// side, with a 20 pt margin on every side. The top-left corner of the first cell is at `origin`.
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

/// The `set_page_setup` command for one A4 portrait cell with 36 pt margins, whose top-left corner is
/// at `origin` in pt.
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

/// A 2 x 2 grid of 200 pt cells from (-60, -60) pt, with the chain in cell 0. The chain lies inside the
/// printable area of that cell.
fn inside_commands() -> Vec<Value> {
    let mut commands = vec![grid(200.0, 2, 2, (-60.0, -60.0))];
    commands.extend(chain());
    commands
}

/// A 1 x 1 grid of one 200 pt cell whose left edge is at x = 0 pt, with the chain in it. The printable
/// area of the cell begins at x = 20 pt, and the chain's ink reaches past its left edge.
fn crossing_commands() -> Vec<Value> {
    let mut commands = vec![grid(200.0, 1, 1, (0.0, -60.0))];
    commands.extend(chain());
    commands
}

/// An A4 cell at (-100, -100) pt, with an unbonded carbon at the origin that lies on the cell, and an
/// unbonded carbon 20,000 pt away that lies on no cell.
fn off_grid_commands() -> Vec<Value> {
    vec![
        a4_grid((-100.0, -100.0)),
        carbon(0.0, 0.0),
        carbon(20_000.0, 0.0),
    ]
}

/// The chain with serif labels, whose substitution is a raster loss and needs no consent.
fn serif_chain() -> Vec<Value> {
    let mut commands = vec![json!({"op": "update_settings", "label_font": "serif"})];
    commands.extend(chain());
    commands
}

/// The `feature` of each loss in the `loss_report` of `reply`, in report order.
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

/// The IDs of the scene objects of `kind` in `snapshot`, a `document.snapshot` result, in scene order.
fn ids_of_kind(snapshot: &Value, kind: &str) -> TestResult<Vec<String>> {
    let objects = snapshot["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the snapshot has no scene objects")?;
    let mut ids = Vec::new();
    for object in objects {
        if object["kind"] == kind {
            ids.push(
                object["id"]
                    .as_str()
                    .ok_or("a scene object has no id")?
                    .to_owned(),
            );
        }
    }
    Ok(ids)
}

/// Two lines and their group, applied to the empty document `id`, the lines first. Returns the IDs of
/// the two lines and of the group.
fn grouped_pair(application: &App, id: &str) -> TestResult<(String, String, String)> {
    transact(
        application,
        id,
        &[line(0.0, 0.0, 10.0, 0.0), line(20.0, 0.0, 30.0, 0.0)],
    )?;
    let lines = ids_of_kind(&snapshot(application, id)?, "graphic")?;
    let [first, second] = lines.as_slice() else {
        return Err(format!("expected two lines, found {}", lines.len()).into());
    };
    transact_at(
        application,
        id,
        1,
        &[json!({"op": "group", "objects": [first, second]})],
    )?;
    let groups = ids_of_kind(&snapshot(application, id)?, "group")?;
    let [group] = groups.as_slice() else {
        return Err(format!("expected one group, found {}", groups.len()).into());
    };
    Ok((first.clone(), second.clone(), group.clone()))
}

/// The view box that the SVG export of the whole drawing of `commands` has, in a document of its own.
fn drawing_view_box(commands: &[Value]) -> TestResult<Value> {
    let (application, _directory, id) = setup(base)?;
    transact(&application, &id, commands)?;
    let reply = svg(&application, &id)?;
    assert!(reply["result"]["view_box"].is_object(), "{reply}");
    Ok(reply["result"]["view_box"].clone())
}

/// The `rect_pt` of the cell at row-major `index` in the `render.scene` reply `scene`.
fn cell_rect(scene: &Value, index: u64) -> TestResult<Value> {
    let cells = scene["result"]["pages"]["cells"]
        .as_array()
        .ok_or("render.scene has no page cells")?;
    let cell = cells
        .iter()
        .find(|cell| cell["index"] == json!(index))
        .ok_or_else(|| format!("render.scene has no cell {index}"))?;
    Ok(cell["rect_pt"].clone())
}

/// A page as `render.scene` and the PDF reply write a rectangle: its origin and its size, in pt.
fn rect_json(page: &PdfPage) -> Value {
    json!({"x": page.x, "y": page.y, "width": page.width, "height": page.height})
}

/// The names that a loss gives to the units of `units`, a unit list of `render.scene`, joined as the
/// loss's reason joins them: an object by its ID, and an instance component as `instance[atom, atom]`.
fn unit_names(units: &Value) -> TestResult<String> {
    let units = units.as_array().ok_or("the units are not a list")?;
    let mut names = Vec::new();
    for unit in units {
        let name = match unit.get("instance") {
            Some(instance) => {
                let mut atoms = Vec::new();
                for atom in unit["atoms"].as_array().ok_or("a unit has no atoms")? {
                    atoms.push(atom.as_str().ok_or("an atom is not an ID")?);
                }
                format!(
                    "{}[{}]",
                    instance.as_str().ok_or("an instance is not an ID")?,
                    atoms.join(", ")
                )
            }
            None => unit["object"]
                .as_str()
                .ok_or("a unit is neither an instance nor an object")?
                .to_owned(),
        };
        names.push(name);
    }
    Ok(names.join(", "))
}

/// The attribute `name` of the root element `tag`, as the text between its quotes.
fn attribute<'a>(tag: &'a str, name: &str) -> TestResult<&'a str> {
    let marker = format!(" {name}=\"");
    let (_, rest) = tag
        .split_once(marker.as_str())
        .ok_or_else(|| format!("the root has no {name}: {tag}"))?;
    let (value, _) = rest
        .split_once('"')
        .ok_or_else(|| format!("the {name} of the root is not closed: {tag}"))?;
    Ok(value)
}

/// The numbers of a space-separated attribute value, such as a view box.
fn numbers(text: &str) -> TestResult<Vec<f64>> {
    let mut found = Vec::new();
    for part in text.split_whitespace() {
        found.push(
            part.parse::<f64>()
                .map_err(|error| format!("{part} is not a number: {error}"))?,
        );
    }
    Ok(found)
}

/// The width and the height in pt of the root `<svg>` element of SVG `content`, then the x, y, width and
/// height of its view box, as the root element writes them.
fn svg_root_geometry(content: &str) -> TestResult<Vec<f64>> {
    let (_, rest) = content
        .split_once("<svg ")
        .ok_or("the SVG has no root element")?;
    let (tag, _) = rest
        .split_once('>')
        .ok_or("the root element is not closed")?;
    let mut geometry = Vec::new();
    for name in ["width", "height"] {
        let length = attribute(tag, name)?;
        let number = length
            .strip_suffix("pt")
            .ok_or_else(|| format!("the root {name} is not in pt: {length}"))?;
        geometry.push(number.parse::<f64>()?);
    }
    geometry.extend(numbers(attribute(tag, "viewBox")?)?);
    Ok(geometry)
}

/// Asserts that the reply of `format` draws the view box `expected`, which the SVG export of the same
/// units gives. An SVG or a PNG reports the box as its view box. A PDF has the one page of its size.
fn assert_draws_box(format: &str, reply: &Value, expected: &Value) -> TestResult {
    match format {
        "svg" | "png" => assert_eq!(reply["result"]["view_box"], *expected, "{format}: {reply}"),
        "pdf" => assert_eq!(
            reply["result"]["pages"],
            json!([{"index": 0, "width_pt": expected["width"], "height_pt": expected["height"]}]),
            "{format}: {reply}"
        ),
        other => return Err(format!("no box check for the format {other}").into()),
    }
    Ok(())
}

/// A region that an export refuses: whether its document has a page setup, the region, the code and
/// path of the diagnostic that refuses it, and the details of that diagnostic.
struct Refusal {
    paged: bool,
    region: Value,
    code: &'static str,
    path: &'static str,
    details: Value,
}

/// The regions that each format refuses, with the diagnostic that each one gets.
fn refusals() -> Vec<Refusal> {
    vec![
        Refusal {
            paged: false,
            region: page(0),
            code: "page_setup_missing",
            path: "parameters.region",
            details: json!({}),
        },
        Refusal {
            paged: true,
            region: page(4),
            code: "page_index_out_of_range",
            path: "parameters.region.index",
            details: json!({"index": 4, "cells": 4}),
        },
        Refusal {
            paged: false,
            region: selection(json!({"atoms": ["a99"]})),
            code: "selection_unknown",
            path: "parameters.region.selection",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: selection(json!({"objects": ["s99"]})),
            code: "selection_unknown",
            path: "parameters.region.selection",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: selection(json!({"bonds": ["b99"]})),
            code: "selection_unknown",
            path: "parameters.region.selection",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: selection(json!({})),
            code: "region_empty",
            path: "parameters.region.selection",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: json!({"kind": "page"}),
            code: "invalid_request",
            path: "parameters",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: json!({"kind": "page", "index": -1}),
            code: "invalid_request",
            path: "parameters",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: json!({"kind": "page", "index": 1.5}),
            code: "invalid_request",
            path: "parameters",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: json!({"kind": "pages", "index": 0}),
            code: "invalid_request",
            path: "parameters",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: json!({"kind": "drawing", "extra": 1}),
            code: "invalid_request",
            path: "parameters",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: json!({"kind": "selection"}),
            code: "invalid_request",
            path: "parameters",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: selection(json!({"atoms": ["zz"]})),
            code: "invalid_request",
            path: "parameters.region.selection",
            details: json!({}),
        },
        Refusal {
            paged: false,
            region: selection(json!({"rings": []})),
            code: "invalid_request",
            path: "parameters",
            details: json!({}),
        },
    ]
}

#[test]
fn drawing_region_is_byte_identical_and_echoed() -> TestResult {
    for format in FORMATS {
        let (application, _directory, id) = setup(both)?;
        transact(&application, &id, &inside_commands())?;
        let omitted = export(&application, export_parameters(format, &id, None))?;
        let explicit = export(
            &application,
            export_parameters(format, &id, Some(json!({"kind": "drawing"}))),
        )?;
        assert_eq!(
            omitted["outcome"], explicit["outcome"],
            "{format}: {omitted} / {explicit}"
        );
        assert!(
            omitted["result"]["content"].is_string(),
            "{format}: {omitted}"
        );
        assert_eq!(
            omitted["result"]["content"], explicit["result"]["content"],
            "{format}: the drawing region writes the same content as no region"
        );
        assert_eq!(
            omitted["loss_report"], explicit["loss_report"],
            "{format}: the drawing region has the same losses"
        );
        assert_eq!(
            omitted["result"]["region"],
            json!({"kind": "drawing"}),
            "{format}: {omitted}"
        );
        assert_eq!(
            explicit["result"]["region"],
            json!({"kind": "drawing"}),
            "{format}: {explicit}"
        );
        // The page setup is a loss of the whole drawing, except for the PDF, which lays its pages out.
        let expected: &[&str] = if format == "pdf" {
            &["chemical_graph"]
        } else {
            &["chemical_graph", "page_setup"]
        };
        assert_eq!(features(&omitted)?, expected, "{format}: {omitted}");
        if format == "pdf" {
            assert_eq!(
                omitted["result"]["page_count"],
                json!(4),
                "one page per cell: {omitted}"
            );
        }
    }
    Ok(())
}

#[test]
fn page_region_draws_its_cell() -> TestResult {
    // The 2 x 2 grid of `inside_commands` has cell 0 at (-60, -60) pt, and cell 3 at (140, 140) pt.
    for (index, (x, y)) in [(0_u64, (-60.0, -60.0)), (3, (140.0, 140.0))] {
        for format in FORMATS {
            let (application, _directory, id) = setup(both)?;
            transact(&application, &id, &inside_commands())?;
            let scene = render_scene(&application, &id)?;
            let reply = export(
                &application,
                export_parameters(format, &id, Some(page(index))),
            )?;
            assert_eq!(reply["outcome"], "partial", "{format}: {reply}");
            assert_eq!(reply["result"]["region"], page(index), "{format}: {reply}");
            assert_eq!(
                features(&reply)?,
                ["chemical_graph"],
                "{format}: a page region drops the page setup and the page losses: {reply}"
            );
            let rect = json!({"x": x, "y": y, "width": 200.0, "height": 200.0});
            assert_eq!(
                cell_rect(&scene, index)?,
                rect,
                "render.scene places cell {index}: {scene}"
            );
            match format {
                "svg" => {
                    assert_eq!(reply["result"]["view_box"], rect, "{format}: {reply}");
                    let content = reply["result"]["content"]
                        .as_str()
                        .ok_or("the SVG has no content")?;
                    assert_eq!(
                        svg_root_geometry(content)?,
                        [200.0, 200.0, x, y, 200.0, 200.0],
                        "the root element is the cell's size and view box: {reply}"
                    );
                }
                "png" => {
                    assert_eq!(reply["result"]["view_box"], rect, "{format}: {reply}");
                    assert_eq!(reply["result"]["width_px"], json!(200), "{reply}");
                    assert_eq!(reply["result"]["height_px"], json!(200), "{reply}");
                    let finer = export(
                        &application,
                        json!({"format": "png", "document_id": id, "dpi": 144, "region": page(index)}),
                    )?;
                    assert_eq!(
                        finer["result"]["width_px"],
                        json!(400),
                        "the dpi applies to the cell: {finer}"
                    );
                    assert_eq!(finer["result"]["height_px"], json!(400), "{finer}");
                }
                "pdf" => {
                    assert_eq!(reply["result"]["page_count"], json!(1), "{reply}");
                    assert_eq!(
                        reply["result"]["pages"],
                        json!([{"index": index, "width_pt": 200.0, "height_pt": 200.0}]),
                        "one page of the cell's index and size: {reply}"
                    );
                }
                other => return Err(format!("no check for the format {other}").into()),
            }
        }
    }
    // The PDF writer is given the rectangle of cell 3 itself, not the drawing and not another cell.
    let fake = Fake::default();
    let (application, _directory, id) = setup(with_fake(&fake))?;
    transact(&application, &id, &inside_commands())?;
    let scene = render_scene(&application, &id)?;
    export(&application, export_parameters("pdf", &id, Some(page(3))))?;
    let requests = fake.requests()?;
    let [pages] = requests.as_slice() else {
        return Err(format!("expected one request, found {}", requests.len()).into());
    };
    let rects: Vec<Value> = pages.iter().map(rect_json).collect();
    assert_eq!(
        rects,
        [cell_rect(&scene, 3)?],
        "the writer is given cell 3's rectangle"
    );
    Ok(())
}

#[test]
fn empty_drawing_page_region_is_blank() -> TestResult {
    for format in FORMATS {
        let (application, _directory, id) = setup(both)?;
        transact(&application, &id, &[grid(200.0, 1, 1, (0.0, 0.0))])?;
        let reply = export(&application, export_parameters(format, &id, Some(page(0))))?;
        assert_eq!(
            reply["outcome"], "ok",
            "an empty cell is a blank picture, not a refusal: {format}: {reply}"
        );
        assert_eq!(reply["diagnostics"], json!([]), "{format}: {reply}");
        assert_eq!(reply["loss_report"], json!([]), "{format}: {reply}");
        match format {
            "svg" => {
                let content = reply["result"]["content"]
                    .as_str()
                    .ok_or("the SVG has no content")?;
                assert_eq!(
                    svg_root_geometry(content)?,
                    [200.0, 200.0, 0.0, 0.0, 200.0, 200.0],
                    "{reply}"
                );
            }
            "png" => {
                assert_eq!(reply["result"]["width_px"], json!(200), "{reply}");
                assert_eq!(reply["result"]["height_px"], json!(200), "{reply}");
                assert_eq!(
                    reply["result"]["view_box"],
                    json!({"x": 0.0, "y": 0.0, "width": 200.0, "height": 200.0}),
                    "{reply}"
                );
            }
            "pdf" => {
                assert_eq!(reply["result"]["page_count"], json!(1), "{reply}");
                assert_eq!(
                    reply["result"]["pages"],
                    json!([{"index": 0, "width_pt": 200.0, "height_pt": 200.0}]),
                    "{reply}"
                );
            }
            other => return Err(format!("no check for the format {other}").into()),
        }
    }
    Ok(())
}

#[test]
fn page_region_crossing_needs_consent() -> TestResult {
    for format in FORMATS {
        let (application, _directory, id) = setup(both)?;
        transact(&application, &id, &crossing_commands())?;
        let scene = render_scene(&application, &id)?;
        // The units that render.scene lists as crossing cell 0 are the units the loss must name.
        let expected = unit_names(&scene["result"]["pages"]["cells"][0]["crossing"])?;
        assert!(
            !expected.is_empty(),
            "the chain crosses cell 0 in render.scene: {scene}"
        );
        let parameters = export_parameters(format, &id, Some(page(0)));
        let refused = export(&application, parameters.clone())?;
        assert_eq!(refused["outcome"], "error", "{format}: {refused}");
        assert!(refused["result"].is_null(), "{format}: {refused}");
        assert_eq!(
            refused["diagnostics"][0]["code"], "loss_consent_required",
            "the crossing needs consent: {format}: {refused}"
        );
        assert_eq!(
            refused["diagnostics"][0]["details"]["features"],
            json!(["region_crossing"]),
            "{format}: {refused}"
        );
        let crossing = &refused["diagnostics"][0]["details"]["losses"][0];
        assert_eq!(
            crossing["feature"], "region_crossing",
            "{format}: {refused}"
        );
        assert_eq!(crossing["disposition"], "dropped", "{format}: {refused}");
        assert_eq!(
            crossing["semantic_impact"], "rendering",
            "{format}: {refused}"
        );
        assert_eq!(
            crossing["source_path"], "document.atoms[a1, a2, a3]",
            "{format}: {refused}"
        );
        let reason = reason_of(crossing)?;
        assert!(
            reason.contains(expected.as_str()),
            "the reason names the units that render.scene lists: {format}: {reason}"
        );
        let accepted = export(
            &application,
            with_digest(parameters, loss_digest(&refused)?),
        )?;
        assert_eq!(accepted["outcome"], "partial", "{format}: {accepted}");
        assert!(
            accepted["result"]["content"].is_string(),
            "{format}: {accepted}"
        );
        assert_eq!(
            features(&accepted)?,
            ["chemical_graph", "region_crossing"],
            "{format}: {accepted}"
        );
    }
    Ok(())
}

#[test]
fn unit_outside_cell_is_omitted_and_margin_unit_crosses() -> TestResult {
    // Cell 0 is 200 pt square from x = 0, so its printable area starts at x = 20 pt. The unit at
    // (300, 100) pt lies on cell 1 and is no part of cell 0.
    let (application, _directory, id) = setup(both)?;
    transact(
        &application,
        &id,
        &[
            grid(200.0, 2, 1, (0.0, 0.0)),
            carbon(100.0, 100.0),
            carbon(300.0, 100.0),
        ],
    )?;
    let inside = export(&application, export_parameters("svg", &id, Some(page(0))))?;
    assert_eq!(
        features(&inside)?,
        ["chemical_graph"],
        "no unit of cell 0 crosses, and the unit on cell 1 is omitted: {inside}"
    );

    // The ink of an atom reaches more than 3 pt past its point, so a unit at x = 3 pt crosses the
    // left edge of cell 0 at x = 0.
    let (application, _directory, id) = setup(both)?;
    transact(
        &application,
        &id,
        &[
            grid(200.0, 2, 1, (0.0, 0.0)),
            carbon(100.0, 100.0),
            carbon(300.0, 100.0),
            carbon(3.0, 100.0),
        ],
    )?;
    let refused = export(&application, export_parameters("svg", &id, Some(page(0))))?;
    assert_eq!(
        refused["diagnostics"][0]["code"], "loss_consent_required",
        "{refused}"
    );
    assert_eq!(
        refused["diagnostics"][0]["details"]["features"],
        json!(["region_crossing"]),
        "{refused}"
    );
    let crossing = &refused["diagnostics"][0]["details"]["losses"][0];
    assert_eq!(
        crossing["source_path"], "document.atoms[a3]",
        "only the unit at (3, 100) pt crosses: {refused}"
    );
    assert!(
        reason_of(crossing)?.contains("[a3]"),
        "the reason names that unit: {refused}"
    );
    Ok(())
}

#[test]
fn selection_region_is_the_rounded_ink_of_whole_units() -> TestResult {
    let chain_box = drawing_view_box(&chain())?;
    let carbon_box = drawing_view_box(&[carbon(500.0, 500.0)])?;
    let mut both_units = chain();
    both_units.push(carbon(500.0, 500.0));
    // Each row is the selection a request names, the selection its reply echoes with all three lists,
    // and the view box that the drawing of those units has.
    let rows = [
        (
            json!({"atoms": ["a2"]}),
            json!({"objects": [], "atoms": ["a2"], "bonds": []}),
            &chain_box,
        ),
        (
            json!({"bonds": ["b1"]}),
            json!({"objects": [], "atoms": [], "bonds": ["b1"]}),
            &chain_box,
        ),
        (
            json!({"atoms": ["a4"]}),
            json!({"objects": [], "atoms": ["a4"], "bonds": []}),
            &carbon_box,
        ),
    ];
    for format in FORMATS {
        let (application, _directory, id) = setup(both)?;
        transact(&application, &id, &both_units)?;
        for (request, echo, expected) in &rows {
            let reply = export(
                &application,
                export_parameters(format, &id, Some(selection(request.clone()))),
            )?;
            assert_eq!(reply["outcome"], "partial", "{format}: {reply}");
            assert_eq!(
                reply["result"]["region"],
                selection(echo.clone()),
                "{format}: the reply echoes the selection with all three lists: {reply}"
            );
            assert_draws_box(format, &reply, expected)?;
            assert_eq!(features(&reply)?, ["chemical_graph"], "{format}: {reply}");
        }
    }
    Ok(())
}

#[test]
fn object_selects_outermost_unit() -> TestResult {
    // The drawing of the two lines alone, which is the drawing of their group.
    let (oracle, _oracle_directory, oracle_id) = setup(base)?;
    grouped_pair(&oracle, &oracle_id)?;
    let group_box = svg(&oracle, &oracle_id)?["result"]["view_box"].clone();
    assert!(group_box.is_object(), "{group_box}");
    for format in FORMATS {
        let (application, _directory, id) = setup(both)?;
        let (first, _second, group) = grouped_pair(&application, &id)?;
        // A third line, far from the group, so that it is no part of the region.
        transact_at(&application, &id, 2, &[line(500.0, 500.0, 510.0, 500.0)])?;
        // A line selects the group it is in, and the group selects itself.
        for object in [&first, &group] {
            let reply = export(
                &application,
                export_parameters(format, &id, Some(selection(json!({"objects": [object]})))),
            )?;
            assert_draws_box(format, &reply, &group_box)?;
            assert_eq!(reply["diagnostics"], json!([]), "{format}: {reply}");
            assert!(
                !features(&reply)?.contains(&"region_crossing"),
                "the far line crosses nothing: {format}: {reply}"
            );
        }
    }
    Ok(())
}

#[test]
fn selection_region_lists_unselected_overlapping_unit() -> TestResult {
    for format in FORMATS {
        let (application, _directory, id) = setup(both)?;
        let mut commands = chain();
        commands.push(line(40.0, -5.0, 300.0, -5.0));
        transact(&application, &id, &commands)?;
        let lines = ids_of_kind(&snapshot(&application, &id)?, "graphic")?;
        let [line_id] = lines.as_slice() else {
            return Err(format!("expected one line, found {}", lines.len()).into());
        };
        // The line reaches past the chain's region at x = 60 pt, and it is not selected.
        let refused = export(
            &application,
            export_parameters(format, &id, Some(selection(json!({"atoms": ["a1"]})))),
        )?;
        assert_eq!(refused["outcome"], "error", "{format}: {refused}");
        assert_eq!(
            refused["diagnostics"][0]["code"], "loss_consent_required",
            "{format}: {refused}"
        );
        assert_eq!(
            refused["diagnostics"][0]["details"]["features"],
            json!(["region_crossing"]),
            "{format}: {refused}"
        );
        let crossing = &refused["diagnostics"][0]["details"]["losses"][0];
        let expected_path = format!("document.scene.objects[{line_id}]");
        assert_eq!(
            crossing["source_path"],
            expected_path.as_str(),
            "{format}: {refused}"
        );
        assert!(
            reason_of(crossing)?.contains(line_id.as_str()),
            "{format}: {refused}"
        );
        let accepted = export(
            &application,
            with_digest(
                export_parameters(format, &id, Some(selection(json!({"atoms": ["a1"]})))),
                loss_digest(&refused)?,
            ),
        )?;
        assert_eq!(accepted["outcome"], "partial", "{format}: {accepted}");
        assert_eq!(
            features(&accepted)?,
            ["chemical_graph", "region_crossing"],
            "{format}: {accepted}"
        );
        // Selecting the line as well joins it to the region, so nothing crosses the region's edge.
        let joined = export(
            &application,
            export_parameters(
                format,
                &id,
                Some(selection(json!({"objects": [line_id], "atoms": ["a1"]}))),
            ),
        )?;
        assert_eq!(joined["diagnostics"], json!([]), "{format}: {joined}");
        assert!(
            !features(&joined)?.contains(&"region_crossing"),
            "{format}: {joined}"
        );
    }
    Ok(())
}

#[test]
fn stored_selection_is_never_read() -> TestResult {
    let chain_box = drawing_view_box(&chain())?;
    for format in FORMATS {
        let (application, _directory, id) = setup(both)?;
        let mut commands = chain();
        commands.push(carbon(500.0, 500.0));
        // The document stores the selection of the carbon a4, which a selection region must ignore.
        apply(
            &application,
            json!({
                "document_id": id,
                "expected_revision": 0,
                "commands": commands,
                "selection_after": {"objects": [], "atoms": ["a4"], "bonds": []},
            }),
        )?;
        let drawing = export(&application, export_parameters(format, &id, None))?;
        assert!(
            features(&drawing)?.contains(&"selection"),
            "the stored selection is a loss of the drawing: {format}: {drawing}"
        );
        let region = export(
            &application,
            export_parameters(format, &id, Some(selection(json!({"atoms": ["a2"]})))),
        )?;
        assert_draws_box(format, &region, &chain_box)?;
        assert_eq!(
            features(&region)?,
            ["chemical_graph", "selection"],
            "the selection loss needs no consent and stays: {format}: {region}"
        );
    }
    Ok(())
}

#[test]
fn region_drops_page_losses_keeps_others() -> TestResult {
    let (application, _directory, id) = setup(both)?;
    transact(&application, &id, &off_grid_commands())?;
    let drawing = export_accepting_consent(&application, export_parameters("pdf", &id, None))?;
    assert_eq!(drawing["outcome"], "partial", "{drawing}");
    assert!(
        features(&drawing)?.contains(&"pdf_off_grid"),
        "the drawing region still lists the unit off the grid: {drawing}"
    );
    let cell = export(&application, export_parameters("pdf", &id, Some(page(0))))?;
    assert_eq!(cell["outcome"], "partial", "{cell}");
    assert_eq!(
        features(&cell)?,
        ["chemical_graph"],
        "a page region has none of the page losses: {cell}"
    );

    for format in ["png", "pdf"] {
        let (application, _directory, id) = setup(both)?;
        let mut commands = vec![grid(200.0, 2, 2, (-60.0, -60.0))];
        commands.extend(serif_chain());
        transact(&application, &id, &commands)?;
        let reply = export(&application, export_parameters(format, &id, Some(page(0))))?;
        assert_eq!(reply["outcome"], "partial", "{format}: {reply}");
        assert_eq!(
            features(&reply)?,
            ["chemical_graph", "raster_font_substituted"],
            "{format}: the raster losses are kept in a page region: {reply}"
        );
    }
    Ok(())
}

#[test]
fn refusals_for_each_format() -> TestResult {
    let (application, _plain_directory, plain) = setup(both)?;
    transact(&application, &plain, &chain())?;
    let paged = create(&application)?;
    let mut paged_commands = vec![grid(200.0, 2, 2, (-60.0, -60.0))];
    paged_commands.extend(chain());
    transact(&application, &paged, &paged_commands)?;
    for format in FORMATS {
        for refusal in refusals() {
            let id = if refusal.paged { &paged } else { &plain };
            let reply = export(
                &application,
                export_parameters(format, id, Some(refusal.region.clone())),
            )?;
            assert_eq!(reply["outcome"], "error", "{format}: {reply}");
            assert!(reply["result"].is_null(), "{format}: {reply}");
            assert_eq!(
                reply["diagnostics"].as_array().map(Vec::len),
                Some(1),
                "{format}: {reply}"
            );
            assert_eq!(
                reply["diagnostics"][0]["code"], refusal.code,
                "{format}: {reply}"
            );
            assert_eq!(
                reply["diagnostics"][0]["path"], refusal.path,
                "{format}: {reply}"
            );
            assert_eq!(
                reply["diagnostics"][0]["details"], refusal.details,
                "{format}: {reply}"
            );
            assert_eq!(
                revision(&application, id)?,
                json!(1),
                "a refused export changes no revision: {format}: {reply}"
            );
        }
    }
    Ok(())
}

#[test]
fn pdf_selection_region_over_page_limit() -> TestResult {
    let (application, _directory, id) = setup(both)?;
    transact(
        &application,
        &id,
        &[
            carbon(0.0, 0.0),
            json!({"op": "add_atom", "element": "C", "position": {"x": 15_000, "y": 0}, "bond_to": {"atom": "a1", "order": "single"}}),
        ],
    )?;
    let region = Some(selection(json!({"atoms": ["a1"]})));
    let pdf = export(&application, export_parameters("pdf", &id, region.clone()))?;
    assert_eq!(pdf["outcome"], "error", "{pdf}");
    assert_eq!(pdf["diagnostics"][0]["code"], "pdf_too_large", "{pdf}");
    assert!(pdf["result"].is_null(), "{pdf}");
    let vector = export(&application, export_parameters("svg", &id, region))?;
    assert_eq!(
        vector["outcome"], "partial",
        "the SVG has no page limit: {vector}"
    );
    assert_eq!(vector["diagnostics"], json!([]), "{vector}");
    Ok(())
}
