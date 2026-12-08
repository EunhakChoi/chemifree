//! Page move over the operation contract (P40 S2): `document.page_move_plan` previews the swap of
//! two page cells and `document.page_move` commits it as one undoable transaction. The cells are
//! the page grid that `render.scene` lays out, so each test places its drawing by where its ink
//! lands. The application runs against the real file store, as the other operation tests do.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::Application;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities};
use serde_json::{Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// The preview and the commit of a page move, which take the same parameters.
const PLAN: &str = "document.page_move_plan";
const COMMIT: &str = "document.page_move";
/// The behaviors that the preview and the commit share are checked for both.
const MOVES: [&str; 2] = [PLAN, COMMIT];
/// Gives each request that names no request ID its own ID.
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);

/// The application over `directory`.
fn new_app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
}

/// One request through `Application::execute` under `request_id`, as its JSON reply.
fn send_as(app: &App, request_id: &str, operation: &str, parameters: Value) -> TestResult<Value> {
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

/// One request under a request ID that no earlier request of this process used.
fn send(app: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    let request_id = format!("page-move-{}", NEXT_REQUEST.fetch_add(1, Ordering::Relaxed));
    send_as(app, &request_id, operation, parameters)
}

/// The `result` of `document.snapshot` for document `id`: its document, session and recovery.
fn snapshot_of(app: &App, id: &str) -> TestResult<Value> {
    let reply = send(app, "document.snapshot", json!({"document_id": id}))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply["result"].clone())
}

/// The document revision that a reply's `result` carries.
fn revision_of(reply: &Value) -> TestResult<u64> {
    reply["result"]["document"]["revision"]
        .as_u64()
        .ok_or_else(|| format!("no document revision in {reply}").into())
}

/// A new document with `commands` applied as one transaction; returns its ID and its revision.
fn open(app: &App, commands: Value) -> TestResult<(String, u64)> {
    let created = send(app, "document.create", json!({}))?;
    assert_eq!(created["outcome"], "ok", "{created}");
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or_else(|| format!("no document id in {created}"))?
        .to_owned();
    let drawn = send(
        app,
        "document.transaction",
        json!({"document_id": id, "expected_revision": 0, "commands": commands}),
    )?;
    assert_eq!(drawn["outcome"], "ok", "{drawn}");
    Ok((id, revision_of(&drawn)?))
}

/// `value` as a number; a value that is not one is a failed test.
fn number(value: &Value) -> TestResult<f64> {
    value
        .as_f64()
        .ok_or_else(|| format!("{value} is not a number").into())
}

/// The position of atom `id` in `document`, which is a document of a reply.
fn atom_at(document: &Value, id: &str) -> TestResult<(f64, f64)> {
    let atom = document["atoms"]
        .as_array()
        .ok_or_else(|| format!("no atoms in {document}"))?
        .iter()
        .find(|atom| atom["id"] == id)
        .ok_or_else(|| format!("no atom {id} in {document}"))?;
    Ok((
        number(&atom["position"]["x"])?,
        number(&atom["position"]["y"])?,
    ))
}

/// The points of the one graphic in `document`, in order.
fn graphic_points(document: &Value) -> TestResult<Vec<(f64, f64)>> {
    let graphic = document["scene"]["objects"]
        .as_array()
        .ok_or_else(|| format!("no scene objects in {document}"))?
        .iter()
        .find(|object| object["kind"] == "graphic")
        .ok_or_else(|| format!("no graphic in {document}"))?;
    graphic["points"]
        .as_array()
        .ok_or_else(|| format!("the graphic has no points: {graphic}"))?
        .iter()
        .map(|point| -> TestResult<(f64, f64)> { Ok((number(&point["x"])?, number(&point["y"])?)) })
        .collect()
}

/// Two 200 x 200 pt cells in one row from the origin, with 20 pt margins. Cell 0 holds x 0..200
/// and cell 1 holds x 200..400, so their printable rectangles hold x 20..180 and x 220..380, each
/// with y 20..180.
fn two_cells() -> Value {
    json!({
        "preset": "custom",
        "size_pt": {"width": 200.0, "height": 200.0},
        "margins_pt": {"top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0},
        "origin_pt": {"x": 0.0, "y": 0.0},
        "columns": 2,
        "rows": 1
    })
}

/// The `set_page_setup` command that sets the two-cell grid.
fn set_page_setup() -> Value {
    json!({"op": "set_page_setup", "page_setup": two_cells()})
}

/// Two bonded carbons in cell 0, drawn at (60, 60) and (86, 75): atoms a1 and a2.
fn chain() -> Vec<Value> {
    vec![
        json!({"op": "add_atom", "element": "C", "position": {"x": 60, "y": 60}}),
        json!({"op": "add_atom", "element": "C", "position": {"x": 86, "y": 75},
            "bond_to": {"atom": "a1", "order": "single"}}),
    ]
}

/// A line graphic from (`x1`, 100) to (`x2`, 100) pt.
fn line(x1: i64, x2: i64) -> Value {
    json!({"op": "add_graphic", "shape": "line",
        "points": [{"x": x1, "y": 100}, {"x": x2, "y": 100}]})
}

/// A page with the setup, the chain in cell 0, the line from x 260 to 300 in cell 1, then `extra`.
fn paged(extra: &[Value]) -> Value {
    let mut commands = vec![set_page_setup()];
    commands.extend(chain());
    commands.push(line(260, 300));
    commands.extend_from_slice(extra);
    Value::Array(commands)
}

/// The chain and the line, with no page setup.
fn unpaged() -> Value {
    let mut commands = chain();
    commands.push(line(260, 300));
    Value::Array(commands)
}

/// The parameters of a page move of document `id` from cell `from` to cell `to`.
fn page_request(id: &str, revision: u64, from: u64, to: u64) -> Value {
    json!({"document_id": id, "expected_revision": revision, "from": from, "to": to})
}

#[test]
fn the_plan_shows_the_swap_and_leaves_the_document_as_it_was() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let (id, revision) = open(&app, paged(&[]))?;
    let before = snapshot_of(&app, &id)?;
    let plan = send(&app, PLAN, page_request(&id, revision, 0, 1))?;
    assert_eq!(plan["outcome"], "ok", "{plan}");
    assert_eq!(
        snapshot_of(&app, &id)?,
        before,
        "a plan changes no revision, position, history or dirty state: {plan}"
    );
    assert_eq!(plan["document_revision"], revision, "{plan}");
    assert_eq!(
        plan["result"]["source"]["document"], before["document"],
        "the source is the document as it was: {plan}"
    );
    assert_eq!(plan["result"]["from"], 0, "{plan}");
    assert_eq!(plan["result"]["to"], 1, "{plan}");
    assert_eq!(
        plan["result"]["delta"],
        json!({"dx": 200.0, "dy": 0.0}),
        "{plan}"
    );
    let candidate = &plan["result"]["snapshot"]["document"];
    assert_eq!(atom_at(candidate, "a1")?, (260.0, 60.0), "{plan}");
    assert_eq!(atom_at(candidate, "a2")?, (286.0, 75.0), "{plan}");
    assert_eq!(
        graphic_points(candidate)?,
        vec![(60.0, 100.0), (100.0, 100.0)],
        "{plan}"
    );
    Ok(())
}

#[test]
fn the_commit_swaps_both_cells_in_one_undoable_transaction() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let (id, revision) = open(&app, paged(&[]))?;
    let before = snapshot_of(&app, &id)?;
    let plan = send(&app, PLAN, page_request(&id, revision, 0, 1))?;
    assert_eq!(plan["outcome"], "ok", "{plan}");
    let committed = send(&app, COMMIT, page_request(&id, revision, 0, 1))?;
    assert_eq!(committed["outcome"], "ok", "{committed}");
    assert_eq!(
        committed["document_revision"],
        revision + 1,
        "one transaction is one revision: {committed}"
    );
    assert!(
        committed["result"].get("source").is_none(),
        "a commit reports no source: {committed}"
    );
    assert_eq!(
        committed["result"]["delta"],
        json!({"dx": 200.0, "dy": 0.0}),
        "{committed}"
    );
    assert_eq!(committed["result"]["from"], 0, "{committed}");
    assert_eq!(committed["result"]["to"], 1, "{committed}");
    let moved = &committed["result"]["snapshot"]["document"];
    let shown = &plan["result"]["snapshot"]["document"];
    assert_eq!(
        moved["atoms"], shown["atoms"],
        "the commit moves the atoms as the plan showed them: {committed}"
    );
    assert_eq!(
        moved["scene"]["objects"], shown["scene"]["objects"],
        "the commit moves the objects as the plan showed them: {committed}"
    );
    assert_eq!(atom_at(moved, "a1")?, (260.0, 60.0), "{committed}");
    assert_eq!(atom_at(moved, "a2")?, (286.0, 75.0), "{committed}");
    assert_eq!(
        graphic_points(moved)?,
        vec![(60.0, 100.0), (100.0, 100.0)],
        "{committed}"
    );

    let undone = send(
        &app,
        "history.undo",
        json!({"document_id": id, "expected_revision": revision + 1}),
    )?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    assert_eq!(
        undone["result"]["document"]["atoms"], before["document"]["atoms"],
        "undo restores the exact original atoms: {undone}"
    );
    assert_eq!(
        undone["result"]["document"]["scene"]["objects"], before["document"]["scene"]["objects"],
        "undo restores the exact original objects: {undone}"
    );

    let redone = send(
        &app,
        "history.redo",
        json!({"document_id": id, "expected_revision": revision_of(&undone)?}),
    )?;
    assert_eq!(redone["outcome"], "ok", "{redone}");
    assert_eq!(
        redone["result"]["document"]["atoms"], moved["atoms"],
        "redo reapplies the swap: {redone}"
    );
    assert_eq!(
        redone["result"]["document"]["scene"]["objects"], moved["scene"]["objects"],
        "redo reapplies the swap to the objects: {redone}"
    );
    Ok(())
}

#[test]
fn an_empty_target_makes_the_move_one_way() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let mut commands = vec![set_page_setup()];
    commands.extend(chain());
    let (id, revision) = open(&app, Value::Array(commands))?;
    let moved = send(&app, COMMIT, page_request(&id, revision, 0, 1))?;
    assert_eq!(moved["outcome"], "ok", "{moved}");
    assert_eq!(moved["document_revision"], revision + 1, "{moved}");
    let document = &moved["result"]["snapshot"]["document"];
    assert_eq!(atom_at(document, "a1")?, (260.0, 60.0), "{moved}");
    assert_eq!(atom_at(document, "a2")?, (286.0, 75.0), "{moved}");
    Ok(())
}

#[test]
fn two_empty_cells_change_nothing_for_the_plan_or_the_commit() -> TestResult {
    for operation in MOVES {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let (id, revision) = open(&app, Value::Array(vec![set_page_setup()]))?;
        let before = snapshot_of(&app, &id)?;
        let reply = send(&app, operation, page_request(&id, revision, 0, 1))?;
        assert_eq!(reply["outcome"], "ok", "{operation}: {reply}");
        assert_eq!(
            reply["document_revision"], revision,
            "{operation}: an empty swap leaves the revision: {reply}"
        );
        assert_eq!(
            reply["result"]["snapshot"]["document"], before["document"],
            "{operation}: an empty swap changes no document: {reply}"
        );
        assert_eq!(
            snapshot_of(&app, &id)?,
            before,
            "{operation}: an empty swap records nothing in history"
        );
    }
    Ok(())
}

#[test]
fn a_refused_move_names_its_reason_and_changes_nothing() -> TestResult {
    let cases = [
        ("no page setup", unpaged(), 0, 1, "page_setup_missing"),
        (
            "from 5 on two cells",
            paged(&[]),
            5,
            1,
            "page_index_out_of_range",
        ),
        ("from equal to", paged(&[]), 1, 1, "page_same_cell"),
        (
            "a crossing unit in from",
            paged(&[line(10, 60)]),
            0,
            1,
            "page_crossing_unit",
        ),
        (
            "a crossing unit in to",
            paged(&[line(205, 250)]),
            0,
            1,
            "page_crossing_unit",
        ),
    ];
    for (name, drawing, from, to, reason) in cases {
        for operation in MOVES {
            let directory = tempfile::tempdir()?;
            let app = new_app(directory.path());
            let (id, revision) = open(&app, drawing.clone())?;
            let before = snapshot_of(&app, &id)?;
            let reply = send(&app, operation, page_request(&id, revision, from, to))?;
            assert_eq!(reply["outcome"], "error", "{operation}, {name}: {reply}");
            assert_eq!(
                reply["diagnostics"][0]["code"], "invalid_command",
                "{operation}, {name}: {reply}"
            );
            assert_eq!(
                reply["diagnostics"][0]["details"]["reason"], reason,
                "{operation}, {name}: {reply}"
            );
            assert_eq!(
                reply["document_revision"], revision,
                "{operation}, {name}: the refusal names the unchanged revision: {reply}"
            );
            assert_eq!(
                snapshot_of(&app, &id)?,
                before,
                "{operation}, {name}: a refusal changes nothing"
            );
        }
    }
    Ok(())
}

#[test]
fn a_stale_expected_revision_is_a_revision_conflict_for_the_plan_and_the_commit() -> TestResult {
    for operation in MOVES {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let (id, revision) = open(&app, paged(&[]))?;
        let before = snapshot_of(&app, &id)?;
        let stale = revision - 1;
        let reply = send(&app, operation, page_request(&id, stale, 0, 1))?;
        assert_eq!(reply["outcome"], "error", "{operation}: {reply}");
        assert_eq!(
            reply["diagnostics"][0]["code"], "revision_conflict",
            "{operation}: {reply}"
        );
        assert_eq!(
            reply["diagnostics"][0]["details"]["current_revision"], revision,
            "{operation}: the conflict names the current revision: {reply}"
        );
        assert_eq!(
            snapshot_of(&app, &id)?,
            before,
            "{operation}: a stale request changes nothing"
        );
    }
    Ok(())
}

#[test]
fn a_replayed_commit_returns_the_same_reply_and_a_reused_id_is_refused() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let (id, revision) = open(&app, paged(&[]))?;
    let first = send_as(
        &app,
        "page-move-replay",
        COMMIT,
        page_request(&id, revision, 0, 1),
    )?;
    assert_eq!(first["outcome"], "ok", "{first}");
    let replayed = send_as(
        &app,
        "page-move-replay",
        COMMIT,
        page_request(&id, revision, 0, 1),
    )?;
    assert_eq!(
        replayed, first,
        "the same request ID and parameters replay the same reply"
    );
    let after_replay = snapshot_of(&app, &id)?;
    assert_eq!(
        after_replay["document"]["revision"],
        revision + 1,
        "the replay does not move the document again"
    );
    // `to` changes from 1 to 0. The reuse is refused before the cells are read.
    let reused = send_as(
        &app,
        "page-move-replay",
        COMMIT,
        page_request(&id, revision, 0, 0),
    )?;
    assert_eq!(
        reused["diagnostics"][0]["code"], "request_id_reused",
        "{reused}"
    );
    assert_eq!(
        snapshot_of(&app, &id)?,
        after_replay,
        "a reused request ID changes nothing"
    );
    Ok(())
}

#[test]
fn an_unknown_parameter_is_an_invalid_request_for_the_plan_and_the_commit() -> TestResult {
    for operation in MOVES {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let (id, revision) = open(&app, paged(&[]))?;
        let before = snapshot_of(&app, &id)?;
        let mut parameters = page_request(&id, revision, 0, 1);
        parameters["snap"] = json!(true);
        let reply = send(&app, operation, parameters)?;
        assert_eq!(reply["outcome"], "error", "{operation}: {reply}");
        assert_eq!(
            reply["diagnostics"][0]["code"], "invalid_request",
            "{operation}: {reply}"
        );
        let message = reply["diagnostics"][0]["message"]
            .as_str()
            .unwrap_or_default();
        assert!(
            message.contains("unknown field `snap`"),
            "{operation}: the closed input names the unknown key: {reply}"
        );
        assert_eq!(
            snapshot_of(&app, &id)?,
            before,
            "{operation}: a malformed request changes nothing"
        );
    }
    Ok(())
}
