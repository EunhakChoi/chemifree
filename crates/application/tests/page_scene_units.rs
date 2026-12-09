//! The page cells and the units they hold in `render.scene` (P40 S2), placed from the laid-out ink.
//! Each test draws a document through `document.transaction`, reads the `pages` of `render.scene`,
//! and compares them with cells and units written out by hand rather than computed by the code
//! under test.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::Application;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities};
use serde_json::{Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// A reused request ID with other parameters is refused, so every request takes the next number.
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);

/// The application over `directory`, with the file store that keeps the documents.
fn new_app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
}

/// One request through `Application::execute`, as its JSON reply.
fn send(app: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    let request_id = format!(
        "page-scene-units-{}",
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

/// `value` as text; `meaning` names what it should have been in the error.
fn text<'a>(value: &'a Value, meaning: &str) -> TestResult<&'a str> {
    value
        .as_str()
        .ok_or_else(|| format!("{meaning} is not text: {value}").into())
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

/// Applies `commands` to the new document `id` as its one transaction, which must be accepted.
fn draw(app: &App, id: &str, commands: Value) -> TestResult {
    let reply = send(
        app,
        "document.transaction",
        json!({"document_id": id, "expected_revision": 0, "commands": commands}),
    )?;
    expect_outcome(&reply, "ok")
}

/// `render.scene` of document `id`, as its JSON reply.
fn render_scene(app: &App, id: &str) -> TestResult<Value> {
    send(app, "render.scene", json!({"document_id": id}))
}

/// The page cell at row-major `index` of a `pages` reply.
fn cell(pages: &Value, index: usize) -> TestResult<&Value> {
    pages["cells"]
        .get(index)
        .ok_or_else(|| format!("the page grid has no cell {index}: {pages}").into())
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

/// Every unit that a `pages` reply lists: the members and then the crossing units of each cell,
/// and then the units of `off_grid`. A unit that the reply lists twice appears twice here.
fn listed_units(pages: &Value) -> TestResult<Vec<Value>> {
    let cells = pages["cells"]
        .as_array()
        .ok_or_else(|| format!("the page grid has no cells list: {pages}"))?;
    let mut units = Vec::new();
    for page_cell in cells {
        for list in ["members", "crossing"] {
            let listed = page_cell[list]
                .as_array()
                .ok_or_else(|| format!("a cell has no {list} list: {page_cell}"))?;
            units.extend(listed.iter().cloned());
        }
    }
    let off_grid = pages["off_grid"]
        .as_array()
        .ok_or_else(|| format!("the page grid has no off_grid list: {pages}"))?;
    units.extend(off_grid.iter().cloned());
    Ok(units)
}

/// The id of the one group in document `id`, read from its snapshot.
fn group_id(app: &App, id: &str) -> TestResult<String> {
    let snapshot = snapshot_of(app, id)?;
    let objects = snapshot["document"]["scene"]["objects"]
        .as_array()
        .ok_or_else(|| format!("the snapshot lists no scene objects: {snapshot}"))?;
    let groups: Vec<&Value> = objects
        .iter()
        .filter(|object| object["kind"] == "group")
        .collect();
    let count = groups.len();
    let [group] = groups.as_slice() else {
        return Err(format!("expected one group, found {count}: {snapshot}").into());
    };
    Ok(text(&group["id"], "the group's id")?.to_owned())
}

/// The `set_page_setup` command that sets `page_setup`.
fn set_page_setup(page_setup: Value) -> Value {
    json!({"op": "set_page_setup", "page_setup": page_setup})
}

/// The command for a page grid of `columns` by `rows` cells, each `width` by `height` pt, from the
/// origin `origin`, with 20 pt margins on every side.
fn page_grid(width: f64, height: f64, columns: u16, rows: u16, origin: (f64, f64)) -> Value {
    set_page_setup(json!({
        "preset": "custom",
        "size_pt": {"width": width, "height": height},
        "margins_pt": {"top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0},
        "origin_pt": {"x": origin.0, "y": origin.1},
        "columns": columns,
        "rows": rows,
    }))
}

/// The `add_graphic` command for a `shape` (line, arrow, rectangle or ellipse) from `from` to `to`.
fn graphic(shape: &str, from: (f64, f64), to: (f64, f64)) -> Value {
    json!({
        "op": "add_graphic",
        "shape": shape,
        "points": [{"x": from.0, "y": from.1}, {"x": to.0, "y": to.1}],
    })
}

/// The `set_graphic_line_width` command that gives the graphic `object` a stroke of `width` pt.
fn line_width(object: &str, width: f64) -> Value {
    json!({"op": "set_graphic_line_width", "object": object, "line_width_pt": width})
}

/// The commands that draw a zigzag chain of `count` carbons in the one instance. The first atom is
/// at (60, 60), and each next atom is 26 pt to the right, alternately at y = 60 and y = 75. Each
/// atom after the first is bonded to the one before it, so the chain is one component whose atoms
/// are a1 to a`count` in chain order.
fn zigzag_chain(count: u16) -> Vec<Value> {
    let mut commands = Vec::new();
    let mut high = false;
    for index in 0..count {
        let y = if high { 75.0 } else { 60.0 };
        let mut command = json!({
            "op": "add_atom",
            "element": "C",
            "position": {"x": 60.0 + 26.0 * f64::from(index), "y": y},
        });
        if index > 0 {
            command["bond_to"] = json!({"atom": format!("a{index}"), "order": "single"});
        }
        commands.push(command);
        high = !high;
    }
    commands
}

/// The cell of an empty page grid of 200 pt cells with 20 pt margins, at row-major `index`, column
/// `column` and row `row`: its rectangle at `rect` and its printable rectangle at `printable`.
fn empty_cell(
    index: usize,
    column: usize,
    row: usize,
    rect: (f64, f64),
    printable: (f64, f64),
) -> Value {
    json!({
        "index": index,
        "column": column,
        "row": row,
        "rect_pt": {"x": rect.0, "y": rect.1, "width": 200.0, "height": 200.0},
        "printable_rect_pt": {"x": printable.0, "y": printable.1, "width": 160.0, "height": 160.0},
        "members": [],
        "crossing": [],
    })
}

#[test]
fn render_scene_names_its_model_and_states_pages_as_null_without_a_page_setup() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    draw(&app, &id, Value::Array(zigzag_chain(3)))?;
    let reply = render_scene(&app, &id)?;
    expect_outcome(&reply, "ok")?;
    assert_eq!(reply["model_id"], "chemifree-scene-10", "{reply}");
    assert_eq!(reply["result"]["model"], "chemifree-scene-10", "{reply}");
    assert_eq!(
        reply["result"].get("pages"),
        Some(&Value::Null),
        "a document without a page setup states pages as null: {reply}"
    );
    Ok(())
}

#[test]
fn page_cells_are_row_major_from_the_origin_and_their_printable_rectangles_are_inset() -> TestResult
{
    // Each origin is checked with a 2 by 2 grid of 200 pt cells, so every cell's index, column,
    // row, rectangle and printable rectangle is written out by hand.
    let cases = [
        (
            (0.0, 0.0),
            [
                empty_cell(0, 0, 0, (0.0, 0.0), (20.0, 20.0)),
                empty_cell(1, 1, 0, (200.0, 0.0), (220.0, 20.0)),
                empty_cell(2, 0, 1, (0.0, 200.0), (20.0, 220.0)),
                empty_cell(3, 1, 1, (200.0, 200.0), (220.0, 220.0)),
            ],
        ),
        (
            (36.0, 50.0),
            [
                empty_cell(0, 0, 0, (36.0, 50.0), (56.0, 70.0)),
                empty_cell(1, 1, 0, (236.0, 50.0), (256.0, 70.0)),
                empty_cell(2, 0, 1, (36.0, 250.0), (56.0, 270.0)),
                empty_cell(3, 1, 1, (236.0, 250.0), (256.0, 270.0)),
            ],
        ),
    ];
    for (origin, cells) in cases {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let id = new_document(&app)?;
        draw(
            &app,
            &id,
            Value::Array(vec![page_grid(200.0, 200.0, 2, 2, origin)]),
        )?;
        let reply = render_scene(&app, &id)?;
        expect_outcome(&reply, "ok")?;
        assert_eq!(
            reply["result"]["pages"],
            json!({"cells": cells, "off_grid": []}),
            "origin {origin:?}: four cells in row-major order, each at the origin plus its grid position: {reply}"
        );
    }
    Ok(())
}

#[test]
fn a_chemistry_component_is_a_unit_of_its_instance_in_the_cell_it_lies_in() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    draw(
        &app,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 60.0, "y": 60.0}},
            {"op": "add_atom", "element": "C", "position": {"x": 86.0, "y": 75.0}, "bond_to": {"atom": "a1", "order": "single"}},
            {"op": "add_atom", "element": "C", "position": {"x": 260.0, "y": 60.0}},
            {"op": "add_atom", "element": "C", "position": {"x": 286.0, "y": 75.0}, "bond_to": {"atom": "a3", "order": "single"}},
            page_grid(200.0, 200.0, 2, 1, (0.0, 0.0))
        ]),
    )?;
    let reply = render_scene(&app, &id)?;
    expect_outcome(&reply, "ok")?;
    let pages = &reply["result"]["pages"];
    assert_eq!(
        cell(pages, 0)?["members"],
        json!([{"instance": "s1", "atoms": ["a1", "a2"]}]),
        "the first chain lies in cell 0 as one unit of instance s1: {reply}"
    );
    assert_eq!(
        cell(pages, 1)?["members"],
        json!([{"instance": "s1", "atoms": ["a3", "a4"]}]),
        "the second chain lies in cell 1 as its own unit: {reply}"
    );
    assert_eq!(cell(pages, 0)?["crossing"], json!([]), "{reply}");
    assert_eq!(cell(pages, 1)?["crossing"], json!([]), "{reply}");
    assert_eq!(pages["off_grid"], json!([]), "{reply}");
    Ok(())
}

#[test]
fn a_component_lists_its_atoms_in_ascending_serial_order() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    let mut commands = zigzag_chain(10);
    commands.push(page_grid(500.0, 500.0, 1, 1, (0.0, 0.0)));
    draw(&app, &id, Value::Array(commands))?;
    let reply = render_scene(&app, &id)?;
    expect_outcome(&reply, "ok")?;
    assert_eq!(
        cell(&reply["result"]["pages"], 0)?["members"],
        json!([{"instance": "s1", "atoms": ["a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9", "a10"]}]),
        "the atoms of one component are in serial order, a9 before a10, not in text order: {reply}"
    );
    Ok(())
}

#[test]
fn ink_that_leaves_the_printable_rectangle_is_crossing_not_a_member() -> TestResult {
    // Each shape reaches left of cell 0's printable rectangle, which starts 20 pt in, so it is
    // crossing. The chain inside the cell is a member, so the two lists are disjoint.
    let shapes = [
        ("line", "line", (10.0, 100.0), (60.0, 100.0)),
        ("arrow", "arrow", (10.0, 100.0), (60.0, 100.0)),
        ("rectangle", "rectangle", (10.0, 50.0), (60.0, 80.0)),
        ("ellipse", "ellipse", (10.0, 100.0), (60.0, 120.0)),
    ];
    for (name, shape, from, to) in shapes {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let id = new_document(&app)?;
        let mut commands = zigzag_chain(2);
        commands.push(graphic(shape, from, to));
        commands.push(page_grid(200.0, 200.0, 2, 1, (0.0, 0.0)));
        draw(&app, &id, Value::Array(commands))?;
        let reply = render_scene(&app, &id)?;
        expect_outcome(&reply, "ok")?;
        let pages = &reply["result"]["pages"];
        assert_eq!(
            cell(pages, 0)?["crossing"],
            json!([{"object": "s2"}]),
            "{name}: its ink reaches past the printable left edge, so it is crossing and not a member: {reply}"
        );
        assert_eq!(
            cell(pages, 0)?["members"],
            json!([{"instance": "s1", "atoms": ["a1", "a2"]}]),
            "{name}: the chain inside the printable rectangle is a member, and the shape is not: {reply}"
        );
        assert_eq!(cell(pages, 1)?["members"], json!([]), "{name}: {reply}");
        assert_eq!(cell(pages, 1)?["crossing"], json!([]), "{name}: {reply}");
        assert_eq!(pages["off_grid"], json!([]), "{name}: {reply}");
    }
    Ok(())
}

#[test]
fn ink_over_no_cell_is_off_grid() -> TestResult {
    let shapes = [
        ("line", "line", (500.0, 500.0), (520.0, 500.0)),
        ("ellipse", "ellipse", (500.0, 500.0), (520.0, 520.0)),
    ];
    for (name, shape, from, to) in shapes {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let id = new_document(&app)?;
        let mut commands = zigzag_chain(2);
        commands.push(graphic(shape, from, to));
        commands.push(page_grid(200.0, 200.0, 1, 1, (0.0, 0.0)));
        draw(&app, &id, Value::Array(commands))?;
        let reply = render_scene(&app, &id)?;
        expect_outcome(&reply, "ok")?;
        let pages = &reply["result"]["pages"];
        assert_eq!(
            pages["off_grid"],
            json!([{"object": "s2"}]),
            "{name}: its ink overlaps no cell, so it is off_grid: {reply}"
        );
        assert_eq!(
            cell(pages, 0)?["members"],
            json!([{"instance": "s1", "atoms": ["a1", "a2"]}]),
            "{name}: the chain is still in its cell: {reply}"
        );
        assert_eq!(cell(pages, 0)?["crossing"], json!([]), "{name}: {reply}");
    }
    Ok(())
}

#[test]
fn an_exact_tie_between_two_cells_goes_to_the_lower_index() -> TestResult {
    // The line's ink overlaps cell 0 and cell 1 by 10.5 pt each. The stroke is 1 pt wide, so its
    // half width is an exact binary fraction and the two overlaps are equal: a tie.
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    draw(
        &app,
        &id,
        json!([
            graphic("line", (190.0, 100.0), (210.0, 100.0)),
            line_width("s2", 1.0),
            page_grid(200.0, 200.0, 2, 1, (0.0, 0.0))
        ]),
    )?;
    let reply = render_scene(&app, &id)?;
    expect_outcome(&reply, "ok")?;
    let pages = &reply["result"]["pages"];
    assert_eq!(
        cell(pages, 0)?["crossing"],
        json!([{"object": "s2"}]),
        "the tie goes to cell 0, where the line is crossing: {reply}"
    );
    assert_eq!(cell(pages, 0)?["members"], json!([]), "{reply}");
    assert_eq!(cell(pages, 1)?["members"], json!([]), "{reply}");
    assert_eq!(cell(pages, 1)?["crossing"], json!([]), "{reply}");
    assert_eq!(pages["off_grid"], json!([]), "{reply}");
    Ok(())
}

#[test]
fn a_group_is_one_unit_whose_ink_is_the_union_of_its_children() -> TestResult {
    // Inside: both lines lie in cell 1's printable rectangle. Spanning: the first line lies inside
    // but the second reaches past the printable right edge, so the union is crossing. In both
    // cases the children are not listed, only the group.
    let cases = [
        (
            "inside",
            ((250.0, 100.0), (300.0, 100.0)),
            ((250.0, 130.0), (300.0, 130.0)),
            true,
        ),
        (
            "spanning",
            ((240.0, 100.0), (260.0, 100.0)),
            ((370.0, 130.0), (390.0, 130.0)),
            false,
        ),
    ];
    for (name, first, second, inside) in cases {
        let directory = tempfile::tempdir()?;
        let app = new_app(directory.path());
        let id = new_document(&app)?;
        draw(
            &app,
            &id,
            json!([
                graphic("line", first.0, first.1),
                graphic("line", second.0, second.1),
                {"op": "group", "objects": ["s2", "s3"]},
                page_grid(200.0, 200.0, 2, 1, (0.0, 0.0))
            ]),
        )?;
        let group = group_id(&app, &id)?;
        let reply = render_scene(&app, &id)?;
        expect_outcome(&reply, "ok")?;
        let pages = &reply["result"]["pages"];
        let (members, crossing) = if inside {
            (json!([{"object": group}]), json!([]))
        } else {
            (json!([]), json!([{"object": group}]))
        };
        assert_eq!(cell(pages, 1)?["members"], members, "{name}: {reply}");
        assert_eq!(cell(pages, 1)?["crossing"], crossing, "{name}: {reply}");
        assert_eq!(cell(pages, 0)?["members"], json!([]), "{name}: {reply}");
        assert_eq!(cell(pages, 0)?["crossing"], json!([]), "{name}: {reply}");
        assert_eq!(
            listed_units(pages)?,
            [json!({"object": group})],
            "{name}: only the group is listed, not its children: {reply}"
        );
    }
    Ok(())
}

#[test]
fn a_rectangle_goes_to_the_cell_it_overlaps_most_even_though_it_crosses() -> TestResult {
    // The rectangle overlaps cell 0 for 50 pt and cell 1 for 60 pt, and the stroke adds the same
    // half width to both, so cell 1 takes it. Its left edge at x = 150 is outside cell 1's printable
    // rectangle, which starts at x = 220, so it is crossing there.
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    draw(
        &app,
        &id,
        json!([
            graphic("rectangle", (150.0, 50.0), (260.0, 80.0)),
            page_grid(200.0, 200.0, 2, 1, (0.0, 0.0))
        ]),
    )?;
    let reply = render_scene(&app, &id)?;
    expect_outcome(&reply, "ok")?;
    let pages = &reply["result"]["pages"];
    assert_eq!(
        cell(pages, 1)?["crossing"],
        json!([{"object": "s2"}]),
        "the rectangle is crossing in cell 1, which it overlaps most: {reply}"
    );
    assert_eq!(cell(pages, 1)?["members"], json!([]), "{reply}");
    assert_eq!(cell(pages, 0)?["members"], json!([]), "{reply}");
    assert_eq!(cell(pages, 0)?["crossing"], json!([]), "{reply}");
    assert_eq!(pages["off_grid"], json!([]), "{reply}");
    Ok(())
}

#[test]
fn render_scene_with_a_page_setup_never_lists_page_setup_as_not_laid_out() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(directory.path());
    let id = new_document(&app)?;
    let mut commands = zigzag_chain(2);
    commands.push(page_grid(200.0, 200.0, 2, 1, (0.0, 0.0)));
    draw(&app, &id, Value::Array(commands))?;
    let reply = render_scene(&app, &id)?;
    expect_outcome(&reply, "ok")?;
    assert!(
        !not_laid_out(&reply)?
            .iter()
            .any(|feature| feature.as_str() == "page_setup"),
        "the page grid is laid out, so page_setup is not listed as not laid out: {reply}"
    );
    assert!(
        reply["result"]["pages"].is_object(),
        "a page setup lays out its page grid: {reply}"
    );
    Ok(())
}
