//! The page duplicate over the operation contract (P40 S2). `document.page_duplicate_plan` says what
//! copying one page cell into an empty cell would do without changing the document, and
//! `document.page_duplicate` does it as one undoable transaction. The chemistry goes through the
//! graph clipboard paste path and the graphics through the scene clipboard paste path, so each
//! refusal keeps the reason code of the path that raised it. The tests run against the real file
//! store, with one document per test.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::Application;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities};
use serde_json::{Value, json};
use tempfile::TempDir;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
type App = Application<LocalCapabilities, FileDocumentRepository>;

/// A one-pixel PNG, the same bytes the image tests use.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";

/// The two forms of the page duplicate, each with the name that a failure message gives it.
const FORMS: [(&str, &str); 2] = [
    ("plan", "document.page_duplicate_plan"),
    ("commit", "document.page_duplicate"),
];

/// A reused request ID with other parameters is refused, so every request takes the next number.
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);

fn new_app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
        .with_image_decoder(EmbeddedPngDecoder)
}

/// One request through `Application::execute`, as its JSON reply.
fn send(app: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    let request_id = format!(
        "page-duplicate-{}",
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

/// The ID of a new, empty document.
fn new_document(app: &App) -> TestResult<String> {
    let reply = send(app, "document.create", json!({}))?;
    let id = reply["result"]["document"]["id"]
        .as_str()
        .ok_or_else(|| format!("document.create named no document: {reply}"))?;
    Ok(id.to_owned())
}

/// The `result` of `document.snapshot`: the document and its session.
fn snapshot_of(app: &App, id: &str) -> TestResult<Value> {
    let reply = send(app, "document.snapshot", json!({"document_id": id}))?;
    if reply["outcome"] != "ok" {
        return Err(format!("the snapshot was refused: {reply}").into());
    }
    Ok(reply["result"].clone())
}

/// Applies `commands` to document `id` at `revision` as one transaction, and returns the revision
/// it leaves. A refused transaction is an error here, because every setup must be accepted.
fn accept(app: &App, id: &str, revision: u64, commands: Value) -> TestResult<u64> {
    let reply = send(
        app,
        "document.transaction",
        json!({"document_id": id, "expected_revision": revision, "commands": commands}),
    )?;
    if reply["outcome"] != "ok" {
        return Err(format!("the setup transaction was refused: {reply}").into());
    }
    reply["result"]["document"]["revision"]
        .as_u64()
        .ok_or_else(|| format!("the reply names no revision: {reply}").into())
}

/// The page setup of two cells side by side: 200 x 200 pt each, with 20 pt margins and the origin
/// at (0, 0). Cell 0 therefore covers 0 to 200 pt on both axes, and its printable rectangle covers
/// 20 to 180 pt. Cell 1 starts at x = 200 pt.
fn two_cells() -> Value {
    json!({"op": "set_page_setup", "page_setup": {
        "preset": "custom",
        "size_pt": {"width": 200.0, "height": 200.0},
        "margins_pt": {"top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0},
        "origin_pt": {"x": 0.0, "y": 0.0},
        "columns": 2,
        "rows": 1
    }})
}

/// Cell 0's content: a two-carbon chain (a1, a2), two lines (s2, s3) and the group of them (s4).
/// Every unit lies inside the printable rectangle of cell 0.
fn cell_zero_content() -> Vec<Value> {
    vec![
        json!({"op": "add_atom", "element": "C", "position": {"x": 60, "y": 60}}),
        json!({"op": "add_atom", "element": "C", "position": {"x": 86, "y": 75}, "bond_to": {"atom": "a1", "order": "single"}}),
        json!({"op": "add_graphic", "shape": "line", "points": [{"x": 30, "y": 100}, {"x": 60, "y": 100}]}),
        json!({"op": "add_graphic", "shape": "line", "points": [{"x": 70, "y": 120}, {"x": 110, "y": 120}]}),
        json!({"op": "group", "objects": ["s2", "s3"]}),
    ]
}

/// A new document with the page setup, and then `content` as a second transaction when there is
/// some. The document owns its file store until the test ends.
struct Page {
    _directory: TempDir,
    app: App,
    id: String,
    revision: u64,
}

impl Page {
    fn with_content(content: Vec<Value>) -> TestResult<Self> {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let id = new_document(&app)?;
        let mut page = Self {
            _directory: directory,
            app,
            id,
            revision: 0,
        };
        page.transact(json!([two_cells()]))?;
        if !content.is_empty() {
            page.transact(Value::Array(content))?;
        }
        Ok(page)
    }

    /// One transaction at the current revision. The revision it leaves becomes the current one.
    fn transact(&mut self, commands: Value) -> TestResult {
        self.revision = accept(&self.app, &self.id, self.revision, commands)?;
        Ok(())
    }

    fn snapshot(&self) -> TestResult<Value> {
        snapshot_of(&self.app, &self.id)
    }

    /// One page duplicate request at the current revision, from cell `from` to cell `to`.
    fn duplicate(&self, operation: &str, from: u64, to: u64) -> TestResult<Value> {
        send(
            &self.app,
            operation,
            json!({"document_id": self.id, "expected_revision": self.revision, "from": from, "to": to}),
        )
    }
}

/// Asks the plan and then the commit to duplicate cell `from` onto cell `to`. Each one must refuse
/// with `reason`, with the invalid-command code, and must leave the document as it was.
fn assert_refused(page: &Page, from: u64, to: u64, reason: &str) -> TestResult {
    let before = page.snapshot()?;
    for (form, operation) in FORMS {
        let reply = page.duplicate(operation, from, to)?;
        assert_eq!(
            reply["outcome"], "error",
            "{form}: the duplicate is refused: {reply}"
        );
        let diagnostic = &reply["diagnostics"][0];
        assert_eq!(diagnostic["code"], "invalid_command", "{form}: {reply}");
        assert_eq!(diagnostic["details"]["reason"], reason, "{form}: {reply}");
        assert_eq!(
            page.snapshot()?,
            before,
            "{form}: a refused duplicate changes no document: {reply}"
        );
    }
    Ok(())
}

/// The items of a JSON list, which must be an array.
fn items<'a>(value: &'a Value, what: &str) -> TestResult<&'a [Value]> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("{what} is not a list: {value}").into())
}

/// `value` as text.
fn text<'a>(value: &'a Value, what: &str) -> TestResult<&'a str> {
    value
        .as_str()
        .ok_or_else(|| format!("{what} is not text: {value}").into())
}

/// The strings of a JSON list.
fn strings(value: &Value, what: &str) -> TestResult<Vec<String>> {
    items(value, what)?
        .iter()
        .map(|item| text(item, what).map(str::to_owned))
        .collect()
}

/// The `id` of each item, in order.
fn ids_of<'a>(list: impl IntoIterator<Item = &'a Value>) -> TestResult<Vec<String>> {
    list.into_iter()
        .map(|item| text(&item["id"], "an id").map(str::to_owned))
        .collect()
}

/// The items of `list` split into those whose `id` is in `known`, and the new ones.
fn split<'a>(list: &'a [Value], known: &[String]) -> TestResult<(Vec<&'a Value>, Vec<&'a Value>)> {
    let mut kept = Vec::new();
    let mut added = Vec::new();
    for item in list {
        let id = text(&item["id"], "an id")?;
        if known.iter().any(|old| old.as_str() == id) {
            kept.push(item);
        } else {
            added.push(item);
        }
    }
    Ok((kept, added))
}

/// The atoms of a document snapshot.
fn atoms(snapshot: &Value) -> TestResult<&[Value]> {
    items(&snapshot["document"]["atoms"], "the atoms")
}

/// The bonds of a document snapshot.
fn bonds(snapshot: &Value) -> TestResult<&[Value]> {
    items(&snapshot["document"]["bonds"], "the bonds")
}

/// The scene objects of a document snapshot.
fn objects(snapshot: &Value) -> TestResult<&[Value]> {
    items(
        &snapshot["document"]["scene"]["objects"],
        "the scene objects",
    )
}

/// The scene object `id` of a document snapshot.
fn object<'a>(snapshot: &'a Value, id: &str) -> TestResult<&'a Value> {
    objects(snapshot)?
        .iter()
        .find(|item| item["id"] == id)
        .ok_or_else(|| format!("no scene object {id}").into())
}

/// An `{x, y}` point, in pt.
fn point(value: &Value) -> TestResult<(f64, f64)> {
    let x = value["x"]
        .as_f64()
        .ok_or_else(|| format!("no x coordinate in {value}"))?;
    let y = value["y"]
        .as_f64()
        .ok_or_else(|| format!("no y coordinate in {value}"))?;
    Ok((x, y))
}

/// The first-instance position of an atom, in pt.
fn position(atom: &Value) -> TestResult<(f64, f64)> {
    point(&atom["position"])
}

/// The points of a graphic, in pt.
fn points(graphic: &Value) -> TestResult<Vec<(f64, f64)>> {
    items(&graphic["points"], "the points")?
        .iter()
        .map(point)
        .collect()
}

/// `points` moved by `dx` along x.
fn shifted(points: &[(f64, f64)], dx: f64) -> Vec<(f64, f64)> {
    points.iter().map(|(x, y)| (x + dx, *y)).collect()
}

#[test]
fn duplicate_commit_copies_the_chain_as_new_atoms_and_a_bond_at_the_cell_delta() -> TestResult {
    let page = Page::with_content(cell_zero_content())?;
    let before = page.snapshot()?;
    let reply = page.duplicate("document.page_duplicate", 0, 1)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let after = page.snapshot()?;
    let old_atoms = ids_of(atoms(&before)?)?;
    let old_bonds = ids_of(bonds(&before)?)?;
    let (kept_atoms, new_atoms) = split(atoms(&after)?, &old_atoms)?;
    let (kept_bonds, new_bonds) = split(bonds(&after)?, &old_bonds)?;
    assert_eq!(
        kept_atoms,
        atoms(&before)?.iter().collect::<Vec<_>>(),
        "the original atoms are unchanged: {after}"
    );
    assert_eq!(
        kept_bonds,
        bonds(&before)?.iter().collect::<Vec<_>>(),
        "the original bond is unchanged: {after}"
    );
    assert_eq!(new_atoms.len(), 2, "two atoms are copied: {after}");
    assert!(
        new_atoms.iter().all(|atom| atom["element"] == "C"),
        "the copies keep the element: {after}"
    );
    let mut positions = new_atoms
        .iter()
        .copied()
        .map(position)
        .collect::<TestResult<Vec<_>>>()?;
    positions.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(
        positions,
        [(260.0, 60.0), (286.0, 75.0)],
        "the copies sit one cell delta, 200 pt, to the right: {after}"
    );
    let [bond] = new_bonds.as_slice() else {
        return Err(format!("expected one new bond: {after}").into());
    };
    let new_atom_ids = ids_of(new_atoms.iter().copied())?;
    let begin = text(&bond["begin"], "the copied bond's first atom")?;
    let end = text(&bond["end"], "the copied bond's second atom")?;
    assert!(
        new_atom_ids.iter().any(|id| id.as_str() == begin)
            && new_atom_ids.iter().any(|id| id.as_str() == end),
        "the copied bond joins two copied atoms: {bond}"
    );
    assert_eq!(
        bond["order"], "single",
        "the copied bond keeps its order: {bond}"
    );
    Ok(())
}

#[test]
fn duplicate_commit_copies_the_group_and_its_lines_at_the_cell_delta() -> TestResult {
    let page = Page::with_content(cell_zero_content())?;
    let before = page.snapshot()?;
    let reply = page.duplicate("document.page_duplicate", 0, 1)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let after = page.snapshot()?;
    let old_objects = ids_of(objects(&before)?)?;
    let (kept, added) = split(objects(&after)?, &old_objects)?;
    assert_eq!(
        kept,
        objects(&before)?.iter().collect::<Vec<_>>(),
        "the original objects are unchanged: {after}"
    );
    assert_eq!(
        added.len(),
        3,
        "a group and its two lines are copied: {after}"
    );
    let groups: Vec<&Value> = added
        .iter()
        .copied()
        .filter(|item| item["kind"] == "group")
        .collect();
    let [group] = groups.as_slice() else {
        return Err(format!("expected one new group: {after}").into());
    };
    let group_id = text(&group["id"], "the new group's id")?;
    let children = strings(&group["children"], "the new group's children")?;
    let original_children = strings(
        &object(&before, "s4")?["children"],
        "the original group's children",
    )?;
    assert_eq!(
        children.len(),
        2,
        "the copied group keeps two children: {after}"
    );
    for (original, copy) in original_children.iter().zip(&children) {
        assert!(
            !old_objects.contains(copy),
            "the copy {copy} of {original} is a new object"
        );
        let copy_object = object(&after, copy)?;
        assert_eq!(copy_object["kind"], "graphic", "{after}");
        assert_eq!(copy_object["shape"], "line", "{after}");
        assert_eq!(
            copy_object["parent"], group_id,
            "the copied line stays in the copied group: {after}"
        );
        let original_points = points(object(&before, original)?)?;
        assert_eq!(
            points(copy_object)?,
            shifted(&original_points, 200.0),
            "the copy of {original} is offset by the cell delta: {after}"
        );
    }
    Ok(())
}

#[test]
fn duplicate_commit_is_revision_plus_one_and_selects_the_copies() -> TestResult {
    let page = Page::with_content(cell_zero_content())?;
    let before = page.snapshot()?;
    let revision = page.revision;
    let reply = page.duplicate("document.page_duplicate", 0, 1)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(
        reply["document_revision"],
        revision + 1,
        "one transaction is one revision: {reply}"
    );
    let after = page.snapshot()?;
    assert_eq!(after["document"]["revision"], revision + 1, "{after}");
    let old_atoms = ids_of(atoms(&before)?)?;
    let old_bonds = ids_of(bonds(&before)?)?;
    let old_objects = ids_of(objects(&before)?)?;
    let (_, new_atoms) = split(atoms(&after)?, &old_atoms)?;
    let (_, new_bonds) = split(bonds(&after)?, &old_bonds)?;
    let (_, new_objects) = split(objects(&after)?, &old_objects)?;
    let groups: Vec<&Value> = new_objects
        .iter()
        .copied()
        .filter(|item| item["kind"] == "group")
        .collect();
    let [group] = groups.as_slice() else {
        return Err(format!("expected one new group: {after}").into());
    };
    let mut expected_atoms = ids_of(new_atoms.iter().copied())?;
    expected_atoms.sort();
    let mut expected_bonds = ids_of(new_bonds.iter().copied())?;
    expected_bonds.sort();
    let selection = &after["document"]["selection"];
    let mut selected_atoms = strings(&selection["atoms"], "the selected atoms")?;
    selected_atoms.sort();
    let mut selected_bonds = strings(&selection["bonds"], "the selected bonds")?;
    selected_bonds.sort();
    assert_eq!(
        selected_atoms, expected_atoms,
        "the copied atoms are selected: {after}"
    );
    assert_eq!(
        selected_bonds, expected_bonds,
        "the copied bond is selected: {after}"
    );
    let group_id = text(&group["id"], "the new group's id")?;
    assert_eq!(
        strings(&selection["objects"], "the selected objects")?,
        [group_id],
        "only the copied group root is selected: {after}"
    );
    Ok(())
}

#[test]
fn duplicate_commit_is_one_undoable_edit_that_removes_every_copy() -> TestResult {
    let page = Page::with_content(cell_zero_content())?;
    let before = page.snapshot()?;
    let reply = page.duplicate("document.page_duplicate", 0, 1)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let after = page.snapshot()?;
    assert_eq!(
        atoms(&after)?.len(),
        4,
        "the copies are in the document before the undo: {after}"
    );
    let undone = send(
        &page.app,
        "history.undo",
        json!({"document_id": page.id, "expected_revision": page.revision + 1}),
    )?;
    assert_eq!(undone["outcome"], "ok", "{undone}");
    assert_eq!(
        undone["result"]["document"]["atoms"], before["document"]["atoms"],
        "one undo removes the copied atoms: {undone}"
    );
    assert_eq!(
        undone["result"]["document"]["bonds"], before["document"]["bonds"],
        "one undo removes the copied bond: {undone}"
    );
    assert_eq!(
        undone["result"]["document"]["scene"]["objects"], before["document"]["scene"]["objects"],
        "one undo removes the copied objects: {undone}"
    );
    assert_eq!(
        undone["result"]["session"]["undo_depth"], before["session"]["undo_depth"],
        "the undo leaves the history where it was before the duplicate: {undone}"
    );
    assert_eq!(undone["result"]["session"]["redo_depth"], 1, "{undone}");
    Ok(())
}

#[test]
fn duplicate_plan_shows_the_copies_and_changes_no_document() -> TestResult {
    let page = Page::with_content(cell_zero_content())?;
    let before = page.snapshot()?;
    let plan = page.duplicate("document.page_duplicate_plan", 0, 1)?;
    assert_eq!(plan["outcome"], "ok", "{plan}");
    assert_eq!(
        plan["result"]["delta"],
        json!({"dx": 200.0, "dy": 0.0}),
        "the delta is the origin of cell 1 minus the origin of cell 0: {plan}"
    );
    assert_eq!(
        plan["result"]["source"]["document"], before["document"],
        "the plan names the document it was planned against: {plan}"
    );
    let candidate = &plan["result"]["snapshot"];
    assert_eq!(
        atoms(candidate)?.len(),
        4,
        "the candidate holds the copied atoms: {plan}"
    );
    assert_eq!(
        objects(candidate)?.len(),
        objects(&before)?.len() + 3,
        "the candidate holds the copied group and its two lines: {plan}"
    );
    assert_eq!(
        page.snapshot()?,
        before,
        "a following snapshot is unchanged: {plan}"
    );
    Ok(())
}

#[test]
fn duplicate_refuses_a_target_cell_that_holds_a_member_unit() -> TestResult {
    let mut content = cell_zero_content();
    content.push(json!({"op": "add_graphic", "shape": "line", "points": [{"x": 260, "y": 100}, {"x": 300, "y": 100}]}));
    let page = Page::with_content(content)?;
    assert_refused(&page, 0, 1, "page_target_not_empty")
}

#[test]
fn duplicate_refuses_a_target_cell_that_holds_a_crossing_unit() -> TestResult {
    let mut content = cell_zero_content();
    content.push(json!({"op": "add_graphic", "shape": "line", "points": [{"x": 205, "y": 100}, {"x": 250, "y": 100}]}));
    let page = Page::with_content(content)?;
    assert_refused(&page, 0, 1, "page_target_not_empty")
}

#[test]
fn duplicate_refuses_a_source_cell_that_holds_a_crossing_unit() -> TestResult {
    let mut content = cell_zero_content();
    content.push(json!({"op": "add_graphic", "shape": "line", "points": [{"x": 10, "y": 100}, {"x": 60, "y": 100}]}));
    let page = Page::with_content(content)?;
    assert_refused(&page, 0, 1, "page_crossing_unit")
}

#[test]
fn duplicate_refuses_the_same_source_and_target_cell() -> TestResult {
    let page = Page::with_content(cell_zero_content())?;
    assert_refused(&page, 0, 0, "page_same_cell")
}

#[test]
fn duplicate_refuses_an_image_in_the_source_cell_with_the_image_code() -> TestResult {
    let page = Page::with_content(vec![json!({
        "op": "add_image",
        "mime_type": "image/png",
        "data_base64": PNG,
        "origin": {"x": 40, "y": 40},
        "size_pt": {"x": 30, "y": 20}
    })])?;
    assert_refused(&page, 0, 1, "image_clipboard_unsupported")
}

#[test]
fn duplicate_refuses_an_et_display_in_the_source_cell_with_the_abbreviation_code() -> TestResult {
    let mut page = Page::with_content(vec![
        json!({"op": "add_atom", "element": "O", "position": {"x": 60, "y": 60}}),
        json!({"op": "add_atom", "element": "C", "position": {"x": 90, "y": 60}, "bond_to": {"atom": "a1", "order": "single"}}),
        json!({"op": "add_atom", "element": "C", "position": {"x": 105, "y": 85}, "bond_to": {"atom": "a2", "order": "single"}}),
    ])?;
    page.transact(json!([
        {"op": "collapse_ethyl", "instance": "s1", "anchor": "a2", "terminal": "a3"}
    ]))?;
    assert_refused(&page, 0, 1, "clipboard_abbreviation_display_unsupported")
}

#[test]
fn duplicate_refuses_a_caption_in_the_source_cell_with_the_caption_code() -> TestResult {
    let run = json!({
        "text": "Note",
        "script": "baseline",
        "weight": "normal",
        "style": "normal",
        "font": "sans-serif",
        "size_pt": null,
        "color": null,
        "underline": false,
        "shadow": false,
        "outline": false
    });
    let page = Page::with_content(vec![json!({
        "op": "add_caption",
        "anchor": {"x": 90, "y": 100},
        "alignment": "center",
        "runs": [run]
    })])?;
    assert_refused(&page, 0, 1, "clipboard_scene_caption_unsupported")
}

#[test]
fn duplicate_refuses_chemistry_from_two_instances_with_the_destination_code() -> TestResult {
    let mut page = Page::with_content(vec![
        json!({"op": "add_atom", "element": "C", "position": {"x": 60, "y": 60}}),
        json!({"op": "add_atom", "element": "C", "position": {"x": 86, "y": 75}, "bond_to": {"atom": "a1", "order": "single"}}),
    ])?;
    page.transact(json!([{"op": "add_instance", "offset": {"x": 0, "y": 40}}]))?;
    assert_refused(&page, 0, 1, "clipboard_destination_instances")
}

#[test]
fn duplicate_commit_of_an_empty_source_cell_changes_nothing() -> TestResult {
    let page = Page::with_content(Vec::new())?;
    let before = page.snapshot()?;
    let reply = page.duplicate("document.page_duplicate", 0, 1)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(
        reply["document_revision"], page.revision,
        "an empty source leaves the revision where it was: {reply}"
    );
    assert_eq!(
        page.snapshot()?,
        before,
        "an empty source is a no-op: {reply}"
    );
    Ok(())
}
