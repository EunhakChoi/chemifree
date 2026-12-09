//! `render.scene` (P38, track T3 step 1): the layout that the SVG export draws, returned as data.
//! The parity fixture documents lay out as the fixture and the export say; the reply has exactly
//! its keys and only finite numbers; a refusal changes nothing; unsaved edits are read without a
//! change to the document, its session or its history; and `not_laid_out` lists the SVG losses
//! without the graph.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;

use chemifree_application::Application;
use chemifree_application::svg::{
    ADVANCE_TABLE_ID, SCENE_MODEL, SVG_MODEL, layout_drawing, render_drawing,
};
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec};
use serde_json::{Value, json};

#[path = "support/svg_goldens.rs"]
mod svg_goldens;

use svg_goldens::{
    attachment_point_commands, bond_order_commands, caption_commands, chain_commands,
    ethyl_display_commands, ethyl_display_mixed_commands, ethyl_display_serif_commands,
    graphics_only_commands, label_commands, marks_hydrogens_left_commands, monospace_commands,
    radical_commands, scene_graphics_commands, scene_image_commands, serif_commands,
    stereo_mark_commands, two_instance_commands,
};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult = Result<(), Box<dyn Error>>;
/// A parity case: its name, and the transaction that builds it (`None` for the empty document).
type Case = (&'static str, Option<Value>);

/// The id that the parity fixture pins for each document. The layout does not read it.
const PARITY_ID: &str = "parity-fixture";
/// The one loss that `not_laid_out` leaves out. The layout keeps the atoms and bonds; the loss says
/// only that an SVG file does not keep the graph as data.
const CHEMICAL_GRAPH: &str = "chemical_graph";

/// An application with the PNG decoder that the image commands need, and no format codec: without
/// one, `document.export` is not executable, while `render.scene` needs none.
fn app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
        .with_image_decoder(EmbeddedPngDecoder)
}

/// `app` with the SMILES codec connected, which makes `document.export` executable.
fn exporting_app(directory: &Path) -> App {
    app(directory).with_smiles_codec(OpenSmilesCodec)
}

/// Sends one request and returns its reply as JSON.
fn call(application: &App, request_id: &str, operation: &str, parameters: Value) -> Value {
    let request = json!({
        "contract": 1,
        "request_id": request_id,
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    match serde_json::to_value(application.execute(request.to_string().as_bytes())) {
        Ok(reply) => reply,
        Err(error) => panic!("the reply to {operation} is not JSON: {error}"),
    }
}

/// Creates an empty document and returns its id.
fn create(application: &App) -> Result<String, Box<dyn Error>> {
    let created = call(application, "create", "document.create", json!({}));
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or("document.create replied without a document id")?;
    Ok(id.to_owned())
}

/// Applies `commands` to the document `id` in one transaction, which must succeed.
fn transact(application: &App, id: &str, commands: Value) {
    let parameters = json!({"document_id": id, "expected_revision": 0, "commands": commands});
    let reply = call(
        application,
        "transaction",
        "document.transaction",
        parameters,
    );
    assert_eq!(reply["outcome"], "ok", "{reply}");
}

/// The `result` of `document.snapshot` for `id`: the working copy, its session and its recovery.
fn snapshot(application: &App, request_id: &str, id: &str) -> Value {
    let reply = call(
        application,
        request_id,
        "document.snapshot",
        json!({"document_id": id}),
    );
    assert_eq!(reply["outcome"], "ok", "{reply}");
    reply["result"].clone()
}

/// The reply of `render.scene` for `id`.
fn scene(application: &App, request_id: &str, id: &str) -> Value {
    call(
        application,
        request_id,
        "render.scene",
        json!({"document_id": id}),
    )
}

/// The loss codes that the SVG export of `id` reports, in the export's order. The export refuses
/// until the losses that need consent are accepted, so the refusal's digest is repeated once.
fn svg_export_losses(application: &App, id: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let mut reply = call(
        application,
        "export",
        "document.export",
        json!({"format": "svg", "document_id": id}),
    );
    if reply["outcome"] == "error" && reply["diagnostics"][0]["code"] == "loss_consent_required" {
        let digest = reply["diagnostics"][0]["details"]["loss_digest"].clone();
        let accepted = json!({"format": "svg", "document_id": id, "accepted_losses": digest});
        reply = call(application, "export-accepted", "document.export", accepted);
    }
    assert!(
        matches!(reply["outcome"].as_str(), Some("ok" | "partial")),
        "{reply}"
    );
    let mut codes = Vec::new();
    for loss in reply["loss_report"]
        .as_array()
        .ok_or("the export reply has no loss_report")?
    {
        let code = loss["feature"]
            .as_str()
            .ok_or("a reported loss names no feature")?;
        codes.push(code.to_owned());
    }
    Ok(codes)
}

/// The parity fixture's cases, in the fixture's order, each with the transaction that builds it;
/// `None` builds the empty document. The scene-object-order case moves the second instance to the
/// front in the same transaction, which reverses the objects that the fixture's document holds.
fn cases() -> Result<Vec<Case>, Box<dyn Error>> {
    let mut reordered = two_instance_commands();
    reordered
        .as_array_mut()
        .ok_or("the two-instance commands are a list")?
        .push(json!({"op": "reorder", "object": "s2", "index": 0}));
    Ok(vec![
        ("chain-bare-vertices", Some(chain_commands())),
        ("bond-orders", Some(bond_order_commands())),
        ("stereo-marks", Some(stereo_mark_commands())),
        ("labels", Some(label_commands())),
        ("settings-wide-serif", Some(serif_commands())),
        ("monospace-small", Some(monospace_commands())),
        ("two-instances", Some(two_instance_commands())),
        ("scene-object-order", Some(reordered)),
        ("empty", None),
        ("scene-graphics", Some(scene_graphics_commands())),
        ("scene-image", Some(scene_image_commands())),
        ("graphics-only", Some(graphics_only_commands())),
        ("captions", Some(caption_commands())),
        ("radicals", Some(radical_commands())),
        ("attachment-points", Some(attachment_point_commands())),
        (
            "marks-hydrogens-left",
            Some(marks_hydrogens_left_commands()),
        ),
        ("ethyl-display", Some(ethyl_display_commands())),
        ("ethyl-display-serif", Some(ethyl_display_serif_commands())),
        ("ethyl-display-mixed", Some(ethyl_display_mixed_commands())),
    ])
}

/// The parity fixture file, which `svg_render.rs` writes and the web check reads.
fn parity_fixture() -> Result<Value, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svg/parity.json");
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

/// `document` without `scene.roots`. The layout does not read the roots. The scene-object-order
/// transaction moves them along with the objects, while the fixture's document (`svg_render.rs`)
/// reverses only `scene.objects`, so the roots are left out of the document comparison.
fn without_roots(document: &Value) -> Value {
    let mut copy = document.clone();
    if let Some(scene) = copy.get_mut("scene").and_then(Value::as_object_mut) {
        scene.remove("roots");
    }
    copy
}

/// Checks that every number under `value` is finite. A non-finite float serializes as `null`, so a
/// `null` is allowed only directly under an `outline` key, the one optional number of a layout,
/// directly under a graphic's `style` key, which is `null` for the default style (P36 S2a),
/// directly under an image's `crop` key, which is `null` for an uncropped image (P36 S5a), and as
/// the reply's `pages`, which is `null` without a page setup (P40 S2).
fn check_finite(value: &Value, pointer: &str) -> Result<(), String> {
    match value {
        Value::Number(number) if number.as_f64().is_some_and(f64::is_finite) => Ok(()),
        Value::Number(number) => Err(format!("{pointer} holds {number}, which is not finite")),
        Value::Null
            if pointer.ends_with("/outline")
                || pointer.ends_with("/style")
                || pointer.ends_with("/crop")
                || pointer == "/result/pages" =>
        {
            Ok(())
        }
        Value::Null => Err(format!(
            "{pointer} is null, where a non-finite number would be"
        )),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .try_for_each(|(index, item)| check_finite(item, &format!("{pointer}/{index}"))),
        Value::Object(fields) => fields
            .iter()
            .try_for_each(|(key, item)| check_finite(item, &format!("{pointer}/{key}"))),
        Value::Bool(_) | Value::String(_) => Ok(()),
    }
}

#[test]
fn every_parity_document_lays_out_as_the_svg_export() -> TestResult {
    let fixture = parity_fixture()?;
    let fixture_cases = fixture["cases"]
        .as_array()
        .ok_or("the parity fixture has no cases")?;
    let mut fixture_names = Vec::new();
    for case in fixture_cases {
        fixture_names.push(case["name"].as_str().ok_or("a parity case has no name")?);
    }
    let table = cases()?;
    let names: Vec<&str> = table.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names, fixture_names,
        "the table lists the fixture's cases in its order"
    );

    for ((name, commands), case) in table.into_iter().zip(fixture_cases) {
        let directory = tempfile::tempdir()?;
        let application = exporting_app(directory.path());
        let id = create(&application)?;
        if let Some(commands) = commands {
            transact(&application, &id, commands);
        }
        let mut view = application.document(&id)?.document;
        let revision = view.revision;
        let expected_layout = serde_json::to_value(layout_drawing(&view))?;
        let expected_view_box = serde_json::to_value(render_drawing(&view).view_box)?;
        view.id = PARITY_ID.to_owned();
        assert_eq!(
            without_roots(&serde_json::to_value(&view)?),
            without_roots(&case["document"]),
            "{name}: the rebuilt document is the fixture's"
        );

        let reply = scene(&application, "scene", &id);
        assert_eq!(reply["outcome"], "ok", "{name}: {reply}");
        assert_eq!(reply["model_id"], "chemifree-scene-10", "{name}: {reply}");
        assert_eq!(reply["model_id"], SCENE_MODEL, "{name}: {reply}");
        assert_eq!(reply["document_revision"], revision, "{name}: {reply}");
        assert_eq!(reply["loss_report"], json!([]), "{name}: {reply}");
        assert_eq!(reply["diagnostics"], json!([]), "{name}: {reply}");

        let result = &reply["result"];
        check_finite(result, "/result").map_err(|problem| format!("{name}: {problem}"))?;
        let mut keys: Vec<&str> = result
            .as_object()
            .ok_or("the scene result is not an object")?
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "font_table",
                "layout",
                "model",
                "not_laid_out",
                "pages",
                "snapshot",
                "view_box"
            ],
            "{name}: the result has exactly these keys"
        );
        assert_eq!(
            result["pages"],
            Value::Null,
            "{name}: no page setup, no pages"
        );
        assert_eq!(result["model"], SCENE_MODEL, "{name}");
        assert_eq!(result["font_table"], ADVANCE_TABLE_ID, "{name}");
        let expected_snapshot = json!({"document_id": id, "revision": revision});
        assert_eq!(result["snapshot"], expected_snapshot, "{name}");
        assert_eq!(
            result["layout"], expected_layout,
            "{name}: layout_drawing's layout"
        );
        assert_eq!(
            result["layout"], case["layout"],
            "{name}: the fixture's layout"
        );
        assert_eq!(
            result["view_box"], expected_view_box,
            "{name}: render_drawing's view box"
        );

        let reported: Vec<String> = serde_json::from_value(result["not_laid_out"].clone())?;
        let distinct: BTreeSet<&String> = reported.iter().collect();
        assert_eq!(
            distinct.len(),
            reported.len(),
            "{name}: each loss is listed once"
        );
        assert!(
            reported.iter().all(|code| code.as_str() != CHEMICAL_GRAPH),
            "{name}: the graph is not an unlaid-out loss"
        );
        let expected: Vec<String> = svg_export_losses(&application, &id)?
            .into_iter()
            .filter(|code| code.as_str() != CHEMICAL_GRAPH)
            .collect();
        assert_eq!(
            reported, expected,
            "{name}: the SVG export's losses, without the graph"
        );
    }
    Ok(())
}

#[test]
fn an_empty_document_lays_out_its_one_instance_and_nothing_else() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    let reply = scene(&application, "empty", &id);
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(reply["document_revision"], 0, "{reply}");
    let result = &reply["result"];
    let layout = json!({
        "table": ADVANCE_TABLE_ID,
        "instances": [{"instance": "s1", "atoms": {}, "bonds": {}, "labels": {}}],
        "objects": [{"kind": "instance", "id": "s1"}],
    });
    assert_eq!(result["layout"], layout, "{reply}");
    let empty_box = json!({"x": 0.0, "y": 0.0, "width": 0.0, "height": 0.0});
    assert_eq!(result["view_box"], empty_box, "{reply}");
    assert_eq!(result["not_laid_out"], json!([]), "{reply}");
    assert_eq!(result["snapshot"]["revision"], 0, "{reply}");
    Ok(())
}

#[test]
fn refusals_change_nothing() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    transact(&application, &id, chain_commands());
    let before = snapshot(&application, "before", &id);
    let refusals = [
        (
            json!({"document_id": "missing-document"}),
            "document_not_found",
            Value::Null,
        ),
        (
            json!({"document_id": id, "expected_revision": 1}),
            "invalid_request",
            json!("parameters"),
        ),
        (
            json!({"document_id": id, "time_limit_ms": 10}),
            "invalid_request",
            json!("parameters"),
        ),
        (
            json!({"document_id": id, "selection": {}}),
            "invalid_request",
            json!("parameters"),
        ),
        (
            json!({"document_id": id, "instance": "s1"}),
            "invalid_request",
            json!("parameters"),
        ),
        (json!({}), "invalid_request", json!("parameters")),
    ];
    for (index, (parameters, code, path)) in refusals.into_iter().enumerate() {
        let label = parameters.to_string();
        let request_id = format!("refusal-{index}");
        let reply = call(&application, &request_id, "render.scene", parameters);
        assert_eq!(reply["outcome"], "error", "{label}: {reply}");
        assert_eq!(reply["result"], Value::Null, "{label}: {reply}");
        assert_eq!(reply["model_id"], Value::Null, "{label}: {reply}");
        assert_eq!(
            reply["diagnostics"].as_array().map(Vec::len),
            Some(1),
            "{label}: {reply}"
        );
        assert_eq!(reply["diagnostics"][0]["code"], code, "{label}: {reply}");
        assert_eq!(reply["diagnostics"][0]["path"], path, "{label}: {reply}");
    }
    let after = snapshot(&application, "after", &id);
    assert_eq!(
        after, before,
        "a refused request changes no document, session or recovery"
    );
    Ok(())
}

#[test]
fn reads_unsaved_edits_and_changes_nothing() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    transact(&application, &id, chain_commands());
    let before = snapshot(&application, "before", &id);
    let first = scene(&application, "same", &id);
    let second = scene(&application, "same", &id);
    let other = scene(&application, "other", &id);
    for reply in [&first, &second, &other] {
        assert_eq!(reply["outcome"], "ok", "{reply}");
        assert_eq!(reply["document_revision"], 1, "{reply}");
        let expected_snapshot = json!({"document_id": id, "revision": 1});
        assert_eq!(reply["result"]["snapshot"], expected_snapshot, "{reply}");
    }
    assert_eq!(first, second, "the same request gets the same reply");
    assert_eq!(
        other["result"], first["result"],
        "the request id does not change the scene"
    );

    let view = application.document(&id)?.document;
    let layout = serde_json::to_value(layout_drawing(&view))?;
    assert_eq!(first["result"]["layout"], layout, "{first}");
    let mut atom_ids: Vec<&str> = first["result"]["layout"]["instances"][0]["atoms"]
        .as_object()
        .ok_or("the first instance has no atom map")?
        .keys()
        .map(String::as_str)
        .collect();
    atom_ids.sort_unstable();
    assert_eq!(
        atom_ids,
        ["a1", "a2", "a3"],
        "the chain's three atoms are laid out"
    );

    let after = snapshot(&application, "after", &id);
    assert_eq!(
        after, before,
        "render.scene changes no document, session or recovery"
    );
    let undo = json!({"document_id": id, "expected_revision": 1});
    let undone = call(&application, "undo", "history.undo", undo);
    assert_eq!(undone["outcome"], "ok", "{undone}");
    // Undo makes a revision of its own, so the revision is 2, and the content is empty again.
    assert_eq!(undone["document_revision"], 2, "{undone}");
    assert_eq!(undone["result"]["document"]["atoms"], json!([]), "{undone}");
    Ok(())
}

#[test]
fn not_laid_out_names_the_svg_losses_but_not_the_graph() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = create(&application)?;
    // Bold labels are the one layout loss left here: the layout draws the radical dot.
    let bold_radical_carbon_and_oxygen = json!([
        {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}, "radical": "doublet"},
        {"op": "add_atom", "element": "O", "position": {"x": 26, "y": 15},
         "bond_to": {"atom": "a1", "order": "single"}},
        {"op": "update_settings", "label_weight": "bold"},
    ]);
    transact(&application, &id, bold_radical_carbon_and_oxygen);
    let reply = scene(&application, "scene", &id);
    assert_eq!(reply["outcome"], "ok", "a scene asks no consent: {reply}");
    assert_eq!(reply["loss_report"], json!([]), "{reply}");
    assert_eq!(
        reply["result"]["not_laid_out"],
        json!(["label_typography"]),
        "{reply}"
    );

    let parameters = json!({"format": "svg", "document_id": id});
    let refused = call(
        &application,
        "refused-export",
        "document.export",
        parameters,
    );
    assert_eq!(refused["outcome"], "error", "{refused}");
    assert_eq!(
        refused["diagnostics"][0]["code"], "loss_consent_required",
        "{refused}"
    );
    let exported = svg_export_losses(&application, &id)?;
    assert_eq!(
        exported,
        ["chemical_graph", "label_typography"],
        "the export also reports the graph"
    );
    Ok(())
}

#[test]
fn the_svg_and_scene_model_ids_are_pinned() {
    assert_eq!(
        SVG_MODEL, "chemifree-svg-11",
        "the SVG markup version changes with its goldens"
    );
    assert_eq!(
        SCENE_MODEL, "chemifree-scene-10",
        "the scene layout has a version of its own"
    );
    assert_ne!(
        SCENE_MODEL, SVG_MODEL,
        "render.scene does not reuse the SVG model"
    );
}
