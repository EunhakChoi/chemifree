//! The page setup over the operation contract (P40 S1): `set_page_setup` as an undoable transaction
//! command, its snapshot and refusals, its saved form, the loss rows that the exports report for it,
//! and the page grid that `render.scene` lays out from it. The application runs against the real
//! file store, the format codecs and the bundled-font rasterizer that the export tests attach.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::Application;
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::raster::ResvgRasterizer;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec, V2000Codec};
use serde_json::{Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// The feature that the SVG, PNG, CDXML, CDX and SMILES loss rows report for a page setup.
const FEATURE: &str = "page_setup";
/// The source path of a page setup's loss row.
const SOURCE_PATH: &str = "document.page_setup";
/// The reason code of a page setup that the domain refuses.
const REASON: &str = "page_setup_invalid";
/// A reused request ID with other parameters is refused, so every request takes the next number.
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);

/// The application over `directory`, with every codec and the rasterizer that the exports need.
fn new_app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
        .with_rasterizer(ResvgRasterizer::new())
}

/// One request through `Application::execute`, as its JSON reply.
fn send(app: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    let request_id = format!(
        "page-setup-{}",
        NEXT_REQUEST.fetch_add(1, Ordering::Relaxed)
    );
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

/// Fails unless `reply` has the outcome `expected`, and shows the reply when it does not.
fn expect_outcome(reply: &Value, expected: &str) -> TestResult {
    if reply["outcome"] == expected {
        return Ok(());
    }
    Err(format!("expected the outcome {expected}: {reply}").into())
}

/// Fails unless an export was accepted: `ok` without losses, `partial` with some.
fn expect_accepted(reply: &Value) -> TestResult {
    if reply["outcome"] == "ok" || reply["outcome"] == "partial" {
        return Ok(());
    }
    Err(format!("the export was refused: {reply}").into())
}

/// `value` as text; `meaning` names what it should have been in the error.
fn text<'a>(value: &'a Value, meaning: &str) -> TestResult<&'a str> {
    value
        .as_str()
        .ok_or_else(|| format!("{meaning} is not text: {value}").into())
}

/// The revision of the document that a reply carries.
fn revision_of(reply: &Value) -> TestResult<u64> {
    reply["result"]["document"]["revision"]
        .as_u64()
        .ok_or_else(|| format!("the reply carries no document revision: {reply}").into())
}

/// The ID of a new, empty document.
fn new_document(app: &App) -> TestResult<String> {
    let reply = send(app, "document.create", json!({}))?;
    expect_outcome(&reply, "ok")?;
    Ok(text(&reply["result"]["document"]["id"], "the new document's id")?.to_owned())
}

/// The `result` of `document.snapshot` for document `id`: its document and its session.
fn snapshot_of(app: &App, id: &str) -> TestResult<Value> {
    let reply = send(app, "document.snapshot", json!({"document_id": id}))?;
    expect_outcome(&reply, "ok")?;
    Ok(reply["result"].clone())
}

/// Applies `commands` to document `id` at `revision` as one transaction, and returns its reply.
fn transact(app: &App, id: &str, revision: u64, commands: Value) -> TestResult<Value> {
    send(
        app,
        "document.transaction",
        json!({"document_id": id, "expected_revision": revision, "commands": commands}),
    )
}

/// Applies `commands` at `revision`, which must be accepted, and returns the revision it leaves.
fn accept(app: &App, id: &str, revision: u64, commands: Value) -> TestResult<u64> {
    let reply = transact(app, id, revision, commands)?;
    expect_outcome(&reply, "ok")?;
    revision_of(&reply)
}

/// `document.export` of document `id` in `format`, with the parameters that format takes.
fn export(app: &App, format: &str, id: &str) -> TestResult<Value> {
    let parameters = match format {
        "mol" | "sdf" => json!({"format": format, "records": [{"document_id": id}]}),
        "smiles" => json!({"format": format, "document_id": id, "style": "recorded"}),
        _ => json!({"format": format, "document_id": id}),
    };
    send(app, "document.export", parameters)
}

/// The loss rows of an export reply that name the page setup.
fn page_setup_rows(reply: &Value) -> TestResult<Vec<&Value>> {
    let losses = reply["loss_report"]
        .as_array()
        .ok_or_else(|| format!("the reply has no loss_report list: {reply}"))?;
    Ok(losses
        .iter()
        .filter(|loss| loss["feature"] == FEATURE)
        .collect())
}

/// The `not_laid_out` features of a `render.scene` reply.
fn not_laid_out(reply: &Value) -> TestResult<Vec<String>> {
    let features = reply["result"]["not_laid_out"]
        .as_array()
        .ok_or_else(|| format!("the reply has no not_laid_out list: {reply}"))?;
    features
        .iter()
        .map(|feature| text(feature, "a not_laid_out feature").map(str::to_owned))
        .collect()
}

/// A4 portrait with 36 pt margins and one cell at (36, 36) pt, in the form `set_page_setup` takes.
fn a4_portrait() -> Value {
    json!({
        "preset": "a4",
        "size_pt": {"width": 595.2756, "height": 841.8898},
        "margins_pt": {"top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0},
        "origin_pt": {"x": 36.0, "y": 36.0},
        "columns": 1,
        "rows": 1
    })
}

/// US Letter sent as 792 x 612 pt, which is landscape, in a 2 x 3 grid.
fn letter_landscape() -> Value {
    json!({
        "preset": "letter",
        "size_pt": {"width": 792.0, "height": 612.0},
        "margins_pt": {"top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0},
        "origin_pt": {"x": 36.0, "y": 36.0},
        "columns": 2,
        "rows": 3
    })
}

/// A custom 500 x 500 pt square in a 4 x 2 grid.
fn custom_square() -> Value {
    json!({
        "preset": "custom",
        "size_pt": {"width": 500.0, "height": 500.0},
        "margins_pt": {"top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0},
        "origin_pt": {"x": 36.0, "y": 36.0},
        "columns": 4,
        "rows": 2
    })
}

/// `a4_portrait` with `change` applied to it.
fn a4_with(change: impl FnOnce(&mut Value)) -> Value {
    let mut setup = a4_portrait();
    change(&mut setup);
    setup
}

/// The `set_page_setup` command that sets `page_setup`; `Value::Null` removes the setup.
fn set_page_setup(page_setup: Value) -> Value {
    json!({"op": "set_page_setup", "page_setup": page_setup})
}

/// The snapshot's `page_setup` for `setup` as it was sent, with the orientation it derives.
fn expected_view(setup: &Value, orientation: &str) -> Value {
    let mut view = setup.clone();
    view["orientation"] = json!(orientation);
    view
}

/// A three-atom chain: two carbons and an oxygen, drawn by `add_atom` commands.
fn chain() -> Value {
    json!([
        {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}},
        {"op": "add_atom", "element": "C", "position": {"x": 26, "y": -15}, "bond_to": {"atom": "a1", "order": "single"}},
        {"op": "add_atom", "element": "O", "position": {"x": 52, "y": 0}, "bond_to": {"atom": "a2", "order": "single"}}
    ])
}

#[test]
fn a_new_document_has_a_null_page_setup_key() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    let snapshot = snapshot_of(&app, &id)?;
    assert_eq!(
        snapshot["document"].get("page_setup"),
        Some(&Value::Null),
        "a document without a setup states its page_setup as null: {snapshot}"
    );
    Ok(())
}

#[test]
fn set_page_setup_reads_back_with_the_sent_values_and_the_derived_orientation() -> TestResult {
    let cases = [
        ("A4 portrait", a4_portrait(), "portrait"),
        ("Letter landscape", letter_landscape(), "landscape"),
        ("custom square", custom_square(), "portrait"),
    ];
    for (name, setup, orientation) in cases {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let id = new_document(&app)?;
        let revision = accept(&app, &id, 0, json!([set_page_setup(setup.clone())]))?;
        assert_eq!(revision, 1, "{name}: one transaction is one revision");
        let snapshot = snapshot_of(&app, &id)?;
        assert_eq!(
            snapshot["document"]["page_setup"],
            expected_view(&setup, orientation),
            "{name}: the snapshot reads the sent values back with the derived orientation"
        );
    }
    Ok(())
}

#[test]
fn resending_the_same_setup_changes_no_revision_or_history() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    let revision = accept(&app, &id, 0, json!([set_page_setup(a4_portrait())]))?;
    let before = snapshot_of(&app, &id)?;
    assert_eq!(before["session"]["undo_depth"], 1, "{before}");
    let reply = transact(&app, &id, revision, json!([set_page_setup(a4_portrait())]))?;
    expect_outcome(&reply, "ok")?;
    let after = snapshot_of(&app, &id)?;
    assert_eq!(after, before, "an unchanged setup is a no-op: {reply}");
    Ok(())
}

#[test]
fn removing_an_absent_setup_changes_no_revision_or_history() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    let before = snapshot_of(&app, &id)?;
    let reply = transact(&app, &id, 0, json!([set_page_setup(Value::Null)]))?;
    expect_outcome(&reply, "ok")?;
    let after = snapshot_of(&app, &id)?;
    assert_eq!(after, before, "a null setup over none is a no-op: {reply}");
    Ok(())
}

#[test]
fn null_removes_the_setup_as_one_undoable_edit_and_history_moves_it_both_ways() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    let set = accept(&app, &id, 0, json!([set_page_setup(a4_portrait())]))?;
    let removed = accept(&app, &id, set, json!([set_page_setup(Value::Null)]))?;
    let after_removal = snapshot_of(&app, &id)?;
    assert_eq!(
        after_removal["document"]["page_setup"],
        Value::Null,
        "{after_removal}"
    );
    assert_eq!(after_removal["session"]["undo_depth"], 2, "{after_removal}");

    let undone = send(
        &app,
        "history.undo",
        json!({"document_id": id, "expected_revision": removed}),
    )?;
    expect_outcome(&undone, "ok")?;
    assert_eq!(
        undone["result"]["document"]["page_setup"],
        expected_view(&a4_portrait(), "portrait"),
        "undo restores the removed setup: {undone}"
    );
    assert_eq!(undone["result"]["session"]["undo_depth"], 1, "{undone}");
    assert_eq!(undone["result"]["session"]["redo_depth"], 1, "{undone}");

    let redone = send(
        &app,
        "history.redo",
        json!({"document_id": id, "expected_revision": revision_of(&undone)?}),
    )?;
    expect_outcome(&redone, "ok")?;
    assert_eq!(
        redone["result"]["document"]["page_setup"],
        Value::Null,
        "{redone}"
    );
    assert_eq!(redone["result"]["session"]["undo_depth"], 2, "{redone}");
    assert_eq!(redone["result"]["session"]["redo_depth"], 0, "{redone}");
    Ok(())
}

#[test]
fn a_refused_setup_names_its_field_and_leaves_the_transaction_unchanged() -> TestResult {
    let too_narrow = a4_with(|setup| setup["size_pt"]["width"] = json!(50.0));
    let no_columns = a4_with(|setup| setup["columns"] = json!(0));
    let wide_margins = a4_with(|setup| {
        setup["margins_pt"]["left"] = json!(300.0);
        setup["margins_pt"]["right"] = json!(300.0);
    });
    let cases = [
        ("a width below 72 pt", too_narrow, "size_pt.width"),
        ("zero columns", no_columns, "columns"),
        ("margins that leave no width", wide_margins, "margins_pt"),
    ];
    for (name, setup, field) in cases {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let id = new_document(&app)?;
        let valid = accept(&app, &id, 0, json!([set_page_setup(a4_portrait())]))?;
        let before = snapshot_of(&app, &id)?;
        let commands = json!([{"op": "rename", "title": "Renamed"}, set_page_setup(setup)]);
        let reply = transact(&app, &id, valid, commands)?;
        expect_outcome(&reply, "error")?;
        let diagnostic = &reply["diagnostics"][0];
        assert_eq!(diagnostic["code"], "invalid_command", "{name}: {reply}");
        assert_eq!(
            diagnostic["path"], "parameters.commands[1]",
            "{name}: {reply}"
        );
        assert_eq!(diagnostic["details"]["command_index"], 1, "{name}: {reply}");
        assert_eq!(diagnostic["details"]["reason"], REASON, "{name}: {reply}");
        let message = text(&diagnostic["message"], "the message")?;
        assert!(
            message.contains(&format!("page_setup.{field}")),
            "{name}: the message names the field: {message}"
        );
        let after = snapshot_of(&app, &id)?;
        assert_eq!(
            after, before,
            "{name}: a refused transaction changes no title, revision or setup"
        );
    }
    Ok(())
}

#[test]
fn a_malformed_set_page_setup_is_refused_at_parse_and_changes_nothing() -> TestResult {
    let with_orientation = a4_with(|setup| setup["orientation"] = json!("portrait"));
    let cases = [
        (
            "no page_setup key",
            json!({"op": "set_page_setup"}),
            "missing field `page_setup`",
        ),
        (
            "an orientation key inside the setup",
            set_page_setup(with_orientation),
            "unknown field `orientation`",
        ),
        (
            "an orientation key beside the setup",
            json!({"op": "set_page_setup", "page_setup": a4_portrait(), "orientation": "portrait"}),
            "unknown field `orientation`",
        ),
    ];
    for (name, command, fragment) in cases {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let id = new_document(&app)?;
        let before = snapshot_of(&app, &id)?;
        let reply = transact(&app, &id, 0, json!([command]))?;
        expect_outcome(&reply, "error")?;
        let diagnostic = &reply["diagnostics"][0];
        assert_eq!(diagnostic["code"], "invalid_request", "{name}: {reply}");
        assert_eq!(diagnostic["path"], "parameters", "{name}: {reply}");
        let message = text(&diagnostic["message"], "the message")?;
        assert!(
            message.starts_with("Invalid parameters") && message.contains(fragment),
            "{name}: the body is read and names the field: {message}"
        );
        assert!(
            !message.contains("unknown variant"),
            "{name}: the command is read as set_page_setup, not as an unknown op: {message}"
        );
        let after = snapshot_of(&app, &id)?;
        assert_eq!(after, before, "{name}: a malformed body changes nothing");
    }
    Ok(())
}

#[test]
fn set_page_setup_leaves_the_settings_as_they_were() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    let revision = accept(
        &app,
        &id,
        0,
        json!([{"op": "update_settings", "bond_length_pt": 30.0}]),
    )?;
    let before = snapshot_of(&app, &id)?;
    assert_eq!(
        before["document"]["settings"]["bond_length_pt"], 30.0,
        "{before}"
    );
    accept(&app, &id, revision, json!([set_page_setup(a4_portrait())]))?;
    let after = snapshot_of(&app, &id)?;
    assert_eq!(
        after["document"]["page_setup"],
        expected_view(&a4_portrait(), "portrait"),
        "{after}"
    );
    assert_eq!(
        after["document"]["settings"], before["document"]["settings"],
        "{after}"
    );
    Ok(())
}

#[test]
fn the_page_setup_loss_row_is_reported_where_the_title_is_and_nowhere_else() -> TestResult {
    let formats = [
        ("svg", true),
        ("png", true),
        ("cdxml", true),
        ("cdx", true),
        ("smiles", true),
        ("mol", false),
        ("sdf", false),
    ];
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let plain = new_document(&app)?;
    accept(&app, &plain, 0, chain())?;
    let paged = new_document(&app)?;
    let drawn = accept(&app, &paged, 0, chain())?;
    accept(&app, &paged, drawn, json!([set_page_setup(a4_portrait())]))?;
    for (format, carries_row) in formats {
        let reply = export(&app, format, &paged)?;
        expect_accepted(&reply)?;
        let rows = page_setup_rows(&reply)?;
        if carries_row {
            let [row] = rows.as_slice() else {
                return Err(format!(
                    "{format}: expected one page_setup row, found {}: {reply}",
                    rows.len()
                )
                .into());
            };
            assert_eq!(row["source_path"], SOURCE_PATH, "{format}: {reply}");
            assert_eq!(row["semantic_impact"], "document", "{format}: {reply}");
            assert_eq!(row["disposition"], "dropped", "{format}: {reply}");
        } else {
            assert!(
                rows.is_empty(),
                "{format}: a page setup is not reported here: {reply}"
            );
        }
        let without = export(&app, format, &plain)?;
        expect_accepted(&without)?;
        assert!(
            page_setup_rows(&without)?.is_empty(),
            "{format}: a document without a page setup reports none: {without}"
        );
    }
    Ok(())
}

#[test]
fn render_scene_lays_out_a_page_setup_and_never_lists_it_as_not_laid_out() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let plain = new_document(&app)?;
    accept(&app, &plain, 0, chain())?;
    let paged = new_document(&app)?;
    let drawn = accept(&app, &paged, 0, chain())?;
    accept(&app, &paged, drawn, json!([set_page_setup(a4_portrait())]))?;
    let without = send(&app, "render.scene", json!({"document_id": plain}))?;
    expect_outcome(&without, "ok")?;
    assert!(
        !not_laid_out(&without)?
            .iter()
            .any(|feature| feature.as_str() == FEATURE),
        "a document without a setup lists no page_setup: {without}"
    );
    assert_eq!(
        without["result"].get("pages"),
        Some(&Value::Null),
        "a document without a setup states pages as null: {without}"
    );
    let with = send(&app, "render.scene", json!({"document_id": paged}))?;
    expect_outcome(&with, "ok")?;
    assert!(
        !not_laid_out(&with)?
            .iter()
            .any(|feature| feature.as_str() == FEATURE),
        "the page grid is laid out, so page_setup is never listed as not laid out: {with}"
    );
    let pages = &with["result"]["pages"];
    assert!(
        pages.is_object(),
        "a page setup lays out a page grid: {with}"
    );
    let cells = pages["cells"]
        .as_array()
        .ok_or_else(|| format!("the page grid has no cells list: {with}"))?;
    assert_eq!(
        cells.len(),
        1,
        "a4_portrait is one column by one row: {with}"
    );
    Ok(())
}

#[test]
fn a_saved_page_setup_reopens_with_its_history_and_undo_removes_it() -> TestResult {
    let directory = tempfile::tempdir()?;
    let id = {
        let app = new_app(directory.path());
        let id = new_document(&app)?;
        let drawn = accept(&app, &id, 0, chain())?;
        let set = accept(&app, &id, drawn, json!([set_page_setup(a4_portrait())]))?;
        let saved = send(
            &app,
            "document.save",
            json!({"document_id": id, "expected_revision": set}),
        )?;
        expect_outcome(&saved, "ok")?;
        assert_eq!(saved["result"]["session"]["saved_revision"], set, "{saved}");
        id
    };
    // The application that made the save is gone; this one reads only what the save wrote.
    let restarted = new_app(directory.path());
    let reopened = snapshot_of(&restarted, &id)?;
    assert_eq!(
        reopened["document"]["page_setup"],
        expected_view(&a4_portrait(), "portrait"),
        "{reopened}"
    );
    assert_eq!(
        reopened["document"]["atoms"].as_array().map(Vec::len),
        Some(3),
        "{reopened}"
    );
    assert_eq!(reopened["session"]["undo_depth"], 2, "{reopened}");

    let undone = send(
        &restarted,
        "history.undo",
        json!({"document_id": id, "expected_revision": 2}),
    )?;
    expect_outcome(&undone, "ok")?;
    assert_eq!(
        undone["result"]["document"]["page_setup"],
        Value::Null,
        "{undone}"
    );
    assert_eq!(
        undone["result"]["document"]["atoms"]
            .as_array()
            .map(Vec::len),
        Some(3),
        "undo keeps the drawing: {undone}"
    );
    Ok(())
}
