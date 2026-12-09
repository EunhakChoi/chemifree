//! T3 R4b image transforms through the operation boundary. The plan reports each image's box and
//! orientation without editing, the transaction applies that plan with its history, an off-quarter
//! turn refuses the whole transaction, a zero turn changes nothing, and a saved version 37 file
//! reopens with the same orientation while `render.scene` keeps the `chemifree-scene-10` model.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::Application;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities};
use serde_json::{Value, json};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
type App = Application<LocalCapabilities, FileDocumentRepository>;

/// A one-pixel PNG, the same bytes the image tests use.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";

fn new_app(root: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(root))
        .with_image_decoder(EmbeddedPngDecoder)
}

/// Sends one request with a fresh request id, so no two calls of a test replay each other.
fn call(app: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let request_id = format!("image-plan-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let request = json!({
        "contract": 1,
        "request_id": request_id,
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    Ok(serde_json::to_value(
        app.execute(request.to_string().as_bytes()),
    )?)
}

fn create(app: &App) -> TestResult<String> {
    let created = call(
        app,
        "document.create",
        json!({"title": "Image transform plan"}),
    )?;
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or_else(|| format!("document.create replied without an id: {created}"))?;
    Ok(id.to_owned())
}

fn snapshot(app: &App, id: &str) -> TestResult<Value> {
    let reply = call(app, "document.snapshot", json!({"document_id": id}))?;
    Ok(reply["result"].clone())
}

/// One transaction at the document's current revision.
fn edit(app: &App, id: &str, commands: Value) -> TestResult<Value> {
    let revision = snapshot(app, id)?["document"]["revision"].clone();
    call(
        app,
        "document.transaction",
        json!({"document_id": id, "expected_revision": revision, "commands": commands}),
    )
}

/// Adds the test image, which is `s2` in a new document: origin (1, 2), size (10, 20).
fn add_image(app: &App, id: &str) -> TestResult {
    let added = edit(
        app,
        id,
        json!([{"op": "add_image", "mime_type": "image/png", "data_base64": PNG,
            "origin": {"x": 1, "y": 2}, "size_pt": {"x": 10, "y": 20}}]),
    )?;
    assert_eq!(added["outcome"], "ok", "{added}");
    Ok(())
}

/// The scene object `id` of a snapshot or of a reply that carries one.
fn scene_object(snapshot: &Value, id: &str) -> TestResult<Value> {
    let objects = snapshot["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the snapshot has no scene objects")?;
    objects
        .iter()
        .find(|object| object["id"] == id)
        .cloned()
        .ok_or_else(|| format!("no scene object {id}").into())
}

/// The `transform_plan` parameters for `selection`, turned about the origin.
fn plan_parameters(id: &str, selection: &Value, transform: &Value) -> Value {
    json!({"document_id": id, "selection": selection, "pivot": {"x": 0, "y": 0}, "transform": transform})
}

/// The `transform_selection` command for `selection`, turned about the origin.
fn transform_command(selection: &Value, transform: &Value) -> Value {
    json!({"op": "transform_selection", "selection": selection, "pivot": {"x": 0, "y": 0}, "transform": transform})
}

/// The test image before any turn: its box and the identity orientation.
fn unturned_box() -> Value {
    json!({
        "origin": {"x": 1.0, "y": 2.0},
        "size_pt": {"x": 10.0, "y": 20.0},
        "orientation": {"quarter_turns": 0, "reflected": false},
    })
}

#[test]
fn transform_plan_reports_image_box_and_orientation_without_editing() -> TestResult {
    let root = tempfile::tempdir()?;
    let app = new_app(root.path());
    let id = create(&app)?;
    add_image(&app, &id)?;
    let before = snapshot(&app, &id)?;
    // The box corners are (1, 2) to (11, 22) about the pivot (0, 0). A clockwise quarter turn maps
    // (x, y) to (-y, x), the mirror that keeps the vertical axis maps (x, y) to (-x, y), and the
    // mirror that keeps the horizontal axis maps (x, y) to (x, -y). The new origin is the smallest
    // mapped x and y, and an odd quarter turn swaps the size.
    for (transform, after) in [
        (
            json!({"type": "rotate", "degrees": 90}),
            json!({
                "origin": {"x": -22.0, "y": 1.0},
                "size_pt": {"x": 20.0, "y": 10.0},
                "orientation": {"quarter_turns": 1, "reflected": false},
            }),
        ),
        (
            json!({"type": "reflect_horizontal"}),
            json!({
                "origin": {"x": 1.0, "y": -22.0},
                "size_pt": {"x": 10.0, "y": 20.0},
                "orientation": {"quarter_turns": 2, "reflected": true},
            }),
        ),
        (
            json!({"type": "reflect_vertical"}),
            json!({
                "origin": {"x": -11.0, "y": 2.0},
                "size_pt": {"x": 10.0, "y": 20.0},
                "orientation": {"quarter_turns": 0, "reflected": true},
            }),
        ),
    ] {
        let preview = call(
            &app,
            "document.transform_plan",
            plan_parameters(&id, &json!({"objects": ["s2"]}), &transform),
        )?;
        assert_eq!(preview["outcome"], "ok", "{transform}: {preview}");
        assert_eq!(preview["document_revision"], 1, "{transform}: {preview}");
        assert_eq!(
            preview["result"]["images"],
            json!([{"object": "s2", "before": unturned_box(), "after": after}]),
            "{transform}: {preview}"
        );
        assert_eq!(preview["result"]["positions"], json!([]), "{transform}");
        assert_eq!(
            preview["result"]["graphics"],
            json!([]),
            "an image is not a graphic: {transform}"
        );
        assert_eq!(preview["result"]["snapshot"], before, "{transform}");
        assert_eq!(
            snapshot(&app, &id)?,
            before,
            "a preview must not edit the document: {transform}"
        );
    }
    Ok(())
}

#[test]
fn transaction_applies_the_plan_and_history_restores_it() -> TestResult {
    let root = tempfile::tempdir()?;
    let app = new_app(root.path());
    let id = create(&app)?;
    add_image(&app, &id)?;
    let original = snapshot(&app, &id)?;
    let selection = json!({"objects": ["s2"]});
    let transform = json!({"type": "rotate", "degrees": 90});
    let plan = call(
        &app,
        "document.transform_plan",
        plan_parameters(&id, &selection, &transform),
    )?;
    assert_eq!(plan["outcome"], "ok", "{plan}");
    let images = plan["result"]["images"]
        .as_array()
        .ok_or("the plan has no images array")?;
    let [planned] = images.as_slice() else {
        return Err(format!("expected exactly one planned image: {plan}").into());
    };
    let planned_after = planned["after"].clone();

    let committed = call(
        &app,
        "document.transaction",
        json!({"document_id": id, "expected_revision": 1,
            "commands": [transform_command(&selection, &transform)]}),
    )?;
    assert_eq!(committed["outcome"], "ok", "{committed}");
    assert_eq!(committed["document_revision"], 2, "{committed}");
    let transformed_snapshot = snapshot(&app, &id)?;
    let transformed = scene_object(&transformed_snapshot, "s2")?;
    assert_eq!(transformed["origin"], planned_after["origin"], "{plan}");
    assert_eq!(transformed["size_pt"], planned_after["size_pt"], "{plan}");
    assert_eq!(
        transformed["orientation"], planned_after["orientation"],
        "{plan}"
    );
    assert_eq!(transformed["origin"], json!({"x": -22.0, "y": 1.0}));
    assert_eq!(transformed["size_pt"], json!({"x": 20.0, "y": 10.0}));
    assert_eq!(
        transformed["orientation"],
        json!({"quarter_turns": 1, "reflected": false})
    );

    let undone = call(
        &app,
        "history.undo",
        json!({"document_id": id, "expected_revision": 2}),
    )?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    assert_eq!(
        scene_object(&undone["result"], "s2")?,
        scene_object(&original, "s2")?,
        "undo restores the box and the identity orientation"
    );

    let redone = call(
        &app,
        "history.redo",
        json!({"document_id": id, "expected_revision": 3}),
    )?;
    assert_eq!(redone["outcome"], "ok", "{redone}");
    assert_eq!(
        scene_object(&redone["result"], "s2")?,
        scene_object(&transformed_snapshot, "s2")?,
        "redo restores the transformed box and orientation"
    );
    Ok(())
}

#[test]
fn off_quarter_rotation_refuses_preview_and_transaction_atomically() -> TestResult {
    for degrees in [45, -30] {
        let root = tempfile::tempdir()?;
        let app = new_app(root.path());
        let id = create(&app)?;
        add_image(&app, &id)?;
        let before = snapshot(&app, &id)?;
        let selection = json!({"objects": ["s2"]});
        let transform = json!({"type": "rotate", "degrees": degrees});

        let preview = call(
            &app,
            "document.transform_plan",
            plan_parameters(&id, &selection, &transform),
        )?;
        assert_eq!(preview["outcome"], "error", "{degrees}: {preview}");
        assert_eq!(
            preview["diagnostics"][0]["details"]["reason"], "image_unsupported",
            "{degrees}: {preview}"
        );
        assert_eq!(
            snapshot(&app, &id)?,
            before,
            "a refused preview edits nothing: {degrees}"
        );

        let failed = edit(
            &app,
            &id,
            json!([
                {"op": "rename", "title": "Rolled back"},
                transform_command(&selection, &transform),
            ]),
        )?;
        assert_eq!(failed["outcome"], "error", "{degrees}: {failed}");
        assert_eq!(
            failed["diagnostics"][0]["details"]["reason"], "image_unsupported",
            "{degrees}: {failed}"
        );
        assert_eq!(
            failed["diagnostics"][0]["details"]["command_index"], 1,
            "{degrees}: {failed}"
        );
        assert_eq!(
            snapshot(&app, &id)?,
            before,
            "the rename before the refused turn is rolled back: {degrees}"
        );
    }
    Ok(())
}

#[test]
fn identity_rotation_with_an_image_is_unchanged() -> TestResult {
    let root = tempfile::tempdir()?;
    let app = new_app(root.path());
    let id = create(&app)?;
    add_image(&app, &id)?;
    let before = snapshot(&app, &id)?;
    let selection = json!({"objects": ["s2"]});
    let transform = json!({"type": "rotate", "degrees": 0});

    let plan = call(
        &app,
        "document.transform_plan",
        plan_parameters(&id, &selection, &transform),
    )?;
    assert_eq!(plan["outcome"], "ok", "{plan}");
    assert_eq!(
        plan["result"]["images"],
        json!([{"object": "s2", "before": unturned_box(), "after": unturned_box()}]),
        "{plan}"
    );

    let identity = call(
        &app,
        "document.transaction",
        json!({"document_id": id, "expected_revision": 1,
            "commands": [transform_command(&selection, &transform)]}),
    )?;
    assert_eq!(identity["outcome"], "ok", "{identity}");
    assert_eq!(
        identity["document_revision"], 1,
        "a zero turn leaves the revision unchanged: {identity}"
    );
    assert_eq!(identity["result"], before, "{identity}");
    let after = snapshot(&app, &id)?;
    assert_eq!(after, before);
    assert_eq!(
        after["session"]["undo_depth"], before["session"]["undo_depth"],
        "a zero turn adds no undo step"
    );
    Ok(())
}

#[test]
fn saved_orientation_reopens_and_render_scene_keeps_its_model() -> TestResult {
    let root = tempfile::tempdir()?;
    let app = new_app(root.path());
    let id = create(&app)?;
    add_image(&app, &id)?;
    let selection = json!({"objects": ["s2"]});
    let rotated = edit(
        &app,
        &id,
        json!([transform_command(
            &selection,
            &json!({"type": "rotate", "degrees": 90})
        )]),
    )?;
    assert_eq!(rotated["outcome"], "ok", "{rotated}");
    let mirrored = edit(
        &app,
        &id,
        json!([transform_command(
            &selection,
            &json!({"type": "reflect_vertical"})
        )]),
    )?;
    assert_eq!(mirrored["outcome"], "ok", "{mirrored}");
    app.save(&id, None, 3)?;

    let path = root.path().join("documents").join(format!("{id}.json"));
    let stored: Value = serde_json::from_slice(&fs::read(&path)?)?;
    assert_eq!(stored["format_version"], 37, "{}", path.display());
    let stored_objects = stored["document"]["objects"]
        .as_array()
        .ok_or("the saved document has no objects array")?;
    let saved = stored_objects
        .iter()
        .find(|entry| entry["id"] == "s2")
        .ok_or("the saved document has no object s2")?;
    assert_eq!(saved["state"]["kind"], "image", "{saved}");
    assert_eq!(
        saved["state"]["orientation"],
        json!({"quarter_turns": 3, "reflected": true}),
        "{saved}"
    );

    app.close(&id, None, false, None)?;
    let reopened = scene_object(&snapshot(&app, &id)?, "s2")?;
    assert_eq!(reopened["origin"], json!({"x": 2.0, "y": 1.0}));
    assert_eq!(reopened["size_pt"], json!({"x": 20.0, "y": 10.0}));
    assert_eq!(
        reopened["orientation"],
        json!({"quarter_turns": 3, "reflected": true})
    );

    let scene = call(&app, "render.scene", json!({"document_id": id}))?;
    assert_eq!(scene["model_id"], "chemifree-scene-10", "{scene}");
    assert_eq!(scene["result"]["model"], "chemifree-scene-10", "{scene}");
    let layout = scene["result"]["layout"]["objects"]
        .as_array()
        .ok_or("render.scene has no layout objects")?;
    let images: Vec<&Value> = layout
        .iter()
        .filter(|entry| entry["kind"] == "image")
        .collect();
    let [laid_out] = images.as_slice() else {
        return Err(format!("expected exactly one laid out image: {scene}").into());
    };
    assert_eq!(
        laid_out["orientation"],
        json!({"quarter_turns": 3, "reflected": true}),
        "{scene}"
    );
    Ok(())
}
