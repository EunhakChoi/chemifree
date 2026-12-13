//! Geometry objects drawn by SVG, PNG, PDF and `render.scene` (P37 S2a2). Each check reads the reply of a
//! request through `Application::execute`. Each expected mark is hand arithmetic written beside its
//! assertion: a point mark is three 8 pt strokes through the point at 90, 30 and 150 degrees, a line spans
//! its extreme projections extended by 10% at each end, a plane is a 12 by 8 pt parallelogram with a 3 pt
//! shear, a normal is a 10 pt base with a 10 pt rise, and each mark's ink grows by 0.4 pt. The writer rounds
//! every number to the hundredth, and the literals below carry at most two decimals.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};

#[path = "support/image_wire.rs"]
mod image_wire;

use image_wire::{
    App, TestResult, app, call, content_bytes, content_of, create, line_command, snapshot, transact,
};

/// How far a computed or rounded number may differ from its literal.
const TOLERANCE: f64 = 1e-9;
/// The environment variable that rewrites the golden files. A run with it set fails by design.
const BLESS: &str = "CHEMIFREE_BLESS_SVG";
/// The model ids that this slice pins: the SVG writer, render.scene, the PNG and the PDF.
const SVG_MODEL: &str = "chemifree-svg-13";
const SCENE_MODEL: &str = "chemifree-scene-12";
const PNG_MODEL: &str = "chemifree-png-1";
const PDF_MODEL: &str = "chemifree-pdf-1";
/// Three carbons in s1: a1 at (100, 100), a2 at (140, 100) and a3 at (120, 130) pt.
const TRIANGLE: [(f64, f64); 3] = [(100.0, 100.0), (140.0, 100.0), (120.0, 130.0)];
/// Coordinates for a1 to a3 that are not collinear, as exact binary fractions.
const NON_COLLINEAR: [[f64; 3]; 3] = [[1.5, -2.25, 0.125], [0.5, 0.25, -0.75], [-7.0, 4.0, 0.0]];
/// Coordinates for a1 to a3 on the x axis at 0, 1 and 2.
const COLLINEAR: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];

/// An application over a fresh directory. The caller keeps the directory alive while it uses the application.
fn fresh() -> TestResult<(App, tempfile::TempDir)> {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    Ok((application, directory))
}

/// `add_atom` of a carbon at (x, y) pt in the first instance.
fn carbon(x: f64, y: f64) -> Value {
    json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": y}})
}

/// `add_atom` of a carbon at (x, y) pt bonded to atom `to`.
fn bonded_carbon(x: f64, y: f64, to: &str) -> Value {
    json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": y},
           "bond_to": {"atom": to, "order": "single"}})
}

/// The name of atom `number`, counted from 1 in creation order.
fn atom(number: usize) -> String {
    format!("a{number}")
}

/// The basis entry of atom `name` in instance s1.
fn placed(name: &str) -> Value {
    json!({"instance": "s1", "atom": name})
}

/// The basis entries of the atoms `names` in instance s1, in order.
fn on(names: &[&str]) -> Vec<Value> {
    names.iter().map(|&name| placed(name)).collect()
}

/// The basis entry of the geometry object `id`.
fn object_entry(id: &str) -> Value {
    json!({"object": id})
}

/// `add_geometry` of `kind` over `basis`, with `value` and `color` when they are given.
fn geometry(kind: &str, basis: Vec<Value>, value: Option<f64>, color: Option<&str>) -> Value {
    let mut command = json!({"op": "add_geometry", "geometry": kind, "basis": basis});
    if let Some(value) = value {
        command["value"] = json!(value);
    }
    if let Some(color) = color {
        command["color"] = json!(color);
    }
    command
}

/// `command` with `index` set, which places the object at that position among the roots of the scene.
fn at_index(mut command: Value, index: usize) -> Value {
    command["index"] = json!(index);
    command
}

/// One transaction of `set_atom_coordinates_3d` for the atoms `entries` of s1. A `None` clears that atom's
/// coordinates.
fn xyz_command(entries: Vec<(String, Option<[f64; 3]>)>) -> Value {
    let atoms: Vec<Value> = entries
        .into_iter()
        .map(|(name, xyz)| {
            let xyz = xyz.map(|[x, y, z]| json!({"x": x, "y": y, "z": z}));
            json!({"atom": name, "xyz": xyz})
        })
        .collect();
    json!([{"op": "set_atom_coordinates_3d", "instance": "s1", "atoms": atoms}])
}

/// The coordinates of a1 to a3 as `xyz_command` entries.
fn stored(coordinates: [[f64; 3]; 3]) -> Vec<(String, Option<[f64; 3]>)> {
    (1_usize..=3)
        .zip(coordinates)
        .map(|(number, xyz)| (atom(number), Some(xyz)))
        .collect()
}

/// The `xyz_command` entries that clear the coordinates of a1 to a3.
fn cleared() -> Vec<(String, Option<[f64; 3]>)> {
    (1_usize..=3).map(|number| (atom(number), None)).collect()
}

/// Sends `commands` to document `id` as one transaction, which must be accepted, and returns its reply.
fn accepted(application: &App, id: &str, commands: Value) -> TestResult<Value> {
    let reply = transact(application, id, commands)?;
    if reply["outcome"] != "ok" {
        return Err(format!("the transaction was refused: {reply}").into());
    }
    Ok(reply)
}

/// A new document with one carbon at each of `positions` in s1, bonded to none, and its id.
fn carbons_at(application: &App, positions: &[(f64, f64)]) -> TestResult<String> {
    let id = create(application)?;
    let commands: Vec<Value> = positions.iter().map(|&(x, y)| carbon(x, y)).collect();
    accepted(application, &id, Value::Array(commands))?;
    Ok(id)
}

/// A new document with the three carbons of `TRIANGLE`, and its id.
fn triangle(application: &App) -> TestResult<String> {
    carbons_at(application, &TRIANGLE)
}

/// A new document with a1 at (100, 100) and a2 at (140, 100) pt bonded to it, and its id.
fn bonded_pair(application: &App) -> TestResult<String> {
    let id = create(application)?;
    let commands = json!([carbon(100.0, 100.0), bonded_carbon(140.0, 100.0, "a1")]);
    accepted(application, &id, commands)?;
    Ok(id)
}

/// One transaction that sets a page grid of `columns` 200 pt cells in one row, with 20 pt margins.
fn page_grid(columns: u64) -> Value {
    json!([{"op": "set_page_setup", "page_setup": {
        "preset": "custom",
        "size_pt": {"width": 200.0, "height": 200.0},
        "margins_pt": {"top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0},
        "origin_pt": {"x": 0.0, "y": 0.0},
        "columns": columns,
        "rows": 1
    }}])
}

/// The ids of the scene objects of a snapshot, in scene order.
fn object_ids(snapshot: &Value) -> TestResult<Vec<String>> {
    let mut ids = Vec::new();
    for object in scene_objects(snapshot)? {
        ids.push(text_of(object, "id")?);
    }
    Ok(ids)
}

/// The scene objects of a snapshot or a document view, in scene order.
fn scene_objects(view: &Value) -> TestResult<&[Value]> {
    view["document"]["scene"]["objects"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("the view lists no scene objects: {view}").into())
}

/// The text under `key` of a JSON object.
fn text_of(value: &Value, key: &str) -> TestResult<String> {
    value[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{key} is missing or is not text in {value}").into())
}

/// Adds `command` to document `id` as one transaction and returns the id of the object that it creates.
fn add_object(application: &App, id: &str, command: Value) -> TestResult<String> {
    let before = object_ids(&snapshot(application, id)?)?;
    accepted(application, id, json!([command]))?;
    let created: Vec<String> = object_ids(&snapshot(application, id)?)?
        .into_iter()
        .filter(|object| !before.contains(object))
        .collect();
    match created.as_slice() {
        [only] => Ok(only.clone()),
        _ => Err(format!("one object was expected, found {created:?}").into()),
    }
}

/// The reply of `render.scene` for document `id`, which must be accepted.
fn render(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(application, "render.scene", json!({"document_id": id}))?;
    if reply["outcome"] != "ok" {
        return Err(format!("render.scene was refused: {reply}").into());
    }
    Ok(reply)
}

/// The reply of `document.geometry_inspect` for every geometry object of document `id`.
fn inspect(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(
        application,
        "document.geometry_inspect",
        json!({"document_id": id}),
    )?;
    if reply["outcome"] != "ok" {
        return Err(format!("document.geometry_inspect was refused: {reply}").into());
    }
    Ok(reply)
}

/// The layout objects of a `render.scene` reply, in paint order.
fn layout_objects(reply: &Value) -> TestResult<&[Value]> {
    reply["result"]["layout"]["objects"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "render.scene lists no layout objects".into())
}

/// The kind of each layout object of a `render.scene` reply, in paint order.
fn kinds_of(reply: &Value) -> TestResult<Vec<&str>> {
    let mut kinds = Vec::new();
    for object in layout_objects(reply)? {
        kinds.push(
            object["kind"]
                .as_str()
                .ok_or("a layout object has no kind")?,
        );
    }
    Ok(kinds)
}

/// The layout entries of the geometry objects of a `render.scene` reply, in paint order.
fn geometry_entries(reply: &Value) -> TestResult<Vec<&Value>> {
    Ok(layout_objects(reply)?
        .iter()
        .filter(|object| object["kind"] == "geometry")
        .collect())
}

/// The layout entry of geometry object `id` in a `render.scene` reply, which must be the only one.
fn entry_of<'a>(reply: &'a Value, id: &str) -> TestResult<&'a Value> {
    let matching: Vec<&Value> = geometry_entries(reply)?
        .into_iter()
        .filter(|entry| entry["id"] == id)
        .collect();
    match matching.as_slice() {
        [only] => Ok(*only),
        _ => Err(format!("{id} has {} layout entries in {reply}", matching.len()).into()),
    }
}

/// The inspection item of geometry object `id` in a `document.geometry_inspect` reply.
fn item_of<'a>(inspected: &'a Value, id: &str) -> TestResult<&'a Value> {
    inspected["result"]["objects"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["id"] == id))
        .ok_or_else(|| format!("no inspection item for {id} in {inspected}").into())
}

/// The state code of the `space` ("d2" or "d3") of inspection item `id`.
fn state_of(inspected: &Value, id: &str, space: &str) -> TestResult<String> {
    text_of(&item_of(inspected, id)?[space], "state")
}

/// The layout entry that `render.scene` must give geometry object `id`.
fn expected_entry(
    id: &str,
    kind: &str,
    state: &str,
    color: Option<&str>,
    marks: Vec<Value>,
) -> Value {
    json!({"kind": "geometry", "id": id, "geometry": kind, "state": state, "marks": marks, "color": color})
}

/// Asserts that the layout entry of `id` in `reply` equals `want`, with `label` in the message.
fn assert_entry(label: &str, reply: &Value, id: &str, want: &Value) -> TestResult {
    assert_close(&format!("{label}: {id}"), entry_of(reply, id)?, want);
    Ok(())
}

/// A stroke from (x1, y1) to (x2, y2) pt, as `render.scene` writes a line mark.
fn stroke(x1: f64, y1: f64, x2: f64, y2: f64) -> Value {
    json!({"shape": "line", "x1": x1, "y1": y1, "x2": x2, "y2": y2})
}

/// A polygon mark through `points`, in stored order.
fn polygon(points: &[(f64, f64)]) -> Value {
    let points: Vec<Value> = points
        .iter()
        .map(|&(x, y)| json!({"x": x, "y": y}))
        .collect();
    json!({"shape": "polygon", "points": points})
}

/// The three strokes of a point mark at (x, y) pt, in drawing order: 4 pt either side of the point at 90
/// degrees (vertical), then at 30 degrees (3.46 pt across, 2 pt up) and at 150 degrees (the mirror image).
fn asterisk(x: f64, y: f64) -> Vec<Value> {
    vec![
        stroke(x, y - 4.0, x, y + 4.0),
        stroke(x - 3.46, y - 2.0, x + 3.46, y + 2.0),
        stroke(x + 3.46, y - 2.0, x - 3.46, y + 2.0),
    ]
}

/// The outline of a plane mark centred at (x, y) pt: 12 pt wide and 8 pt tall, its top edge 1.5 pt right of
/// centre and its bottom edge 1.5 pt left (a 3 pt shear), so its four vertices average to the centre.
fn plane_outline(x: f64, y: f64) -> Vec<Value> {
    vec![polygon(&[
        (x - 4.5, y - 4.0),
        (x + 7.5, y - 4.0),
        (x + 4.5, y + 4.0),
        (x - 7.5, y + 4.0),
    ])]
}

/// Asserts that `actual` equals `expected`: objects have the same keys, arrays the same length, numbers
/// agree within `TOLERANCE`, and any other value is equal.
fn assert_close(label: &str, actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Object(found), Value::Object(wanted)) => {
            let found_keys: BTreeSet<&str> = found.keys().map(String::as_str).collect();
            let wanted_keys: BTreeSet<&str> = wanted.keys().map(String::as_str).collect();
            assert_eq!(
                found_keys, wanted_keys,
                "{label}: the keys differ in {actual}"
            );
            for (key, want) in wanted {
                assert_close(&format!("{label}.{key}"), &found[key.as_str()], want);
            }
        }
        (Value::Array(found), Value::Array(wanted)) => {
            assert_eq!(
                found.len(),
                wanted.len(),
                "{label}: the length differs in {actual}"
            );
            for (index, (got, want)) in found.iter().zip(wanted).enumerate() {
                assert_close(&format!("{label}[{index}]"), got, want);
            }
        }
        (Value::Number(_), Value::Number(_)) => {
            let (Some(found), Some(wanted)) = (actual.as_f64(), expected.as_f64()) else {
                panic!("{label}: {actual} is not a number");
            };
            assert_number(label, found, wanted);
        }
        _ => assert_eq!(actual, expected, "{label}"),
    }
}

/// Asserts that `actual` is `expected` within `TOLERANCE`.
fn assert_number(label: &str, actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= TOLERANCE,
        "{label}: expected {expected}, found {actual}"
    );
}

/// `document.export` of `format` for document `id`, drawing `region` when one is given. When the first
/// answer asks for the losses to be accepted, the export is repeated with that loss digest. It returns the
/// reply and whether the first answer asked for consent.
fn export_of(
    application: &App,
    id: &str,
    format: &str,
    region: Option<Value>,
) -> TestResult<(Value, bool)> {
    let mut parameters = json!({"format": format, "document_id": id});
    if let Some(region) = region {
        parameters["region"] = region;
    }
    let first = call(application, "document.export", parameters.clone())?;
    if first["diagnostics"][0]["code"] != "loss_consent_required" {
        return Ok((first, false));
    }
    parameters["accepted_losses"] = first["diagnostics"][0]["details"]["loss_digest"].clone();
    Ok((call(application, "document.export", parameters)?, true))
}

/// Fails unless an export reply is ok or partial.
fn check_exported(reply: &Value) -> TestResult {
    if matches!(reply["outcome"].as_str(), Some("ok" | "partial")) {
        Ok(())
    } else {
        Err(format!("the export was refused: {reply}").into())
    }
}

/// The SVG text of document `id`, which must export.
fn svg_text(application: &App, id: &str) -> TestResult<String> {
    let (reply, _) = export_of(application, id, "svg", None)?;
    check_exported(&reply)?;
    Ok(content_of(&reply)?.to_owned())
}

/// The bytes that an export of `format` draws: the SVG text, or the decoded PNG or PDF content.
fn drawn_bytes(reply: &Value, format: &str) -> TestResult<Vec<u8>> {
    check_exported(reply)?;
    if format == "svg" {
        Ok(content_of(reply)?.as_bytes().to_vec())
    } else {
        content_bytes(reply)
    }
}

/// The four numbers of the root `viewBox` of an SVG text: x, y, width and height.
fn view_box_of(text: &str) -> TestResult<[f64; 4]> {
    let document = roxmltree::Document::parse(text)?;
    let value = document
        .root_element()
        .attribute("viewBox")
        .ok_or("the SVG has no viewBox")?;
    let numbers = value
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<f64>, _>>()?;
    match numbers.as_slice() {
        [x, y, width, height] => Ok([*x, *y, *width, *height]),
        _ => Err(format!("viewBox has {} numbers: {value}", numbers.len()).into()),
    }
}

/// The element children of an SVG node, in document order.
fn element_children<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
) -> Vec<roxmltree::Node<'a, 'input>> {
    node.children().filter(|child| child.is_element()).collect()
}

/// The element children of the root of an SVG document, in document order.
fn top_level<'a, 'input>(
    document: &'a roxmltree::Document<'input>,
) -> Vec<roxmltree::Node<'a, 'input>> {
    element_children(document.root_element())
}

/// The kind of each top-level element of an SVG text: "geometry" for a group of stroke width 0.8, "graphic"
/// for a group whose first element is the line from (0, 50) to (20, 50), and "other" for the rest.
fn element_kinds(text: &str) -> TestResult<Vec<&'static str>> {
    let document = roxmltree::Document::parse(text)?;
    let mut kinds = Vec::new();
    for element in top_level(&document) {
        let first = element_children(element).first().copied();
        let kind = if element.attribute("stroke-width") == Some("0.8") {
            "geometry"
        } else if first.is_some_and(|line| {
            line.attribute("x1") == Some("0") && line.attribute("y1") == Some("50")
        }) {
            "graphic"
        } else {
            "other"
        };
        kinds.push(kind);
    }
    Ok(kinds)
}

/// The sorted features of the losses that an export reply reports.
fn loss_features(reply: &Value) -> TestResult<Vec<String>> {
    let losses = reply["loss_report"]
        .as_array()
        .ok_or("the export reply has no loss_report")?;
    let mut features = Vec::new();
    for loss in losses {
        features.push(text_of(loss, "feature")?);
    }
    features.sort();
    Ok(features)
}

/// Whether a list of page units (`members`, `crossing` or `off_grid`) names geometry object `id`.
fn lists_unit(units: &Value, id: &str) -> bool {
    units
        .as_array()
        .is_some_and(|units| units.iter().any(|unit| unit["object"] == id))
}

/// How many times the page lists of a `render.scene` reply name geometry object `id`.
fn listed_count(pages: &Value, id: &str) -> TestResult<usize> {
    let cells = pages["cells"]
        .as_array()
        .ok_or("render.scene lists no page cells")?;
    let mut count = 0;
    for cell in cells {
        for list in ["members", "crossing"] {
            if lists_unit(&cell[list], id) {
                count += 1;
            }
        }
    }
    if lists_unit(&pages["off_grid"], id) {
        count += 1;
    }
    Ok(count)
}

/// Compares each golden file with its committed text under tests/fixtures/svg. A blessing run writes every
/// file and then fails, so a passing run never changes a file.
fn check_goldens(files: &[(&str, String)]) -> TestResult {
    let bless = std::env::var_os(BLESS).is_some();
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svg");
    let mut problems = Vec::new();
    for (name, content) in files {
        let path = directory.join(name);
        if bless {
            std::fs::create_dir_all(&directory)?;
            std::fs::write(&path, content)?;
            problems.push(format!("blessed {name}"));
            continue;
        }
        match std::fs::read_to_string(&path) {
            Ok(committed) if committed == *content => {}
            Ok(_) => problems.push(format!(
                "{name} differs from the drawing; review the change, then bless with {BLESS}=1"
            )),
            Err(error) => problems.push(format!("{name} cannot be read: {error}")),
        }
    }
    if bless {
        problems.push(format!(
            "{BLESS} is set, so the files were written; this run fails by design, rerun without it"
        ));
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    Ok(())
}

/// Each kind draws the marks of its own rule in page coordinates, with its state and colour, and the
/// geometry objects of one reply are listed once each.
#[test]
fn each_kind_draws_its_marks_in_page_coordinates() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = triangle(&application)?;
    accepted(&application, &id, xyz_command(stored(NON_COLLINEAR)))?;
    let centroid = add_object(
        &application,
        &id,
        geometry("centroid", on(&["a1", "a2", "a3"]), None, Some("#FF0000")),
    )?;
    let fraction = add_object(
        &application,
        &id,
        geometry("point_at_fraction", on(&["a1", "a2"]), Some(0.25), None),
    )?;
    let distance = add_object(
        &application,
        &id,
        geometry("point_at_distance", on(&["a1", "a2"]), Some(1.523), None),
    )?;
    let line = add_object(
        &application,
        &id,
        geometry("line", on(&["a1", "a2"]), None, None),
    )?;
    let plane = add_object(
        &application,
        &id,
        geometry("plane", on(&["a1", "a2", "a3"]), None, None),
    )?;
    let normal = add_object(
        &application,
        &id,
        geometry(
            "normal",
            vec![placed("a1"), object_entry(&plane)],
            None,
            None,
        ),
    )?;
    // The plane and the normal were added with coordinates; clearing them leaves them in needs_3d.
    accepted(&application, &id, xyz_command(cleared()))?;
    let reply = render(&application, &id)?;
    // Centroid of (100, 100), (140, 100) and (120, 130): (120, 110). Fraction 0.25 along a1 to a2: (110, 100).
    // Distance 1.523 angstrom is one bond length of 30 pt along a1 to a2: (130, 100).
    let rows = [
        (
            &centroid,
            expected_entry(
                &centroid,
                "centroid",
                "ok",
                Some("#FF0000"),
                asterisk(120.0, 110.0),
            ),
        ),
        (
            &fraction,
            expected_entry(
                &fraction,
                "point_at_fraction",
                "ok",
                None,
                asterisk(110.0, 100.0),
            ),
        ),
        (
            &distance,
            expected_entry(
                &distance,
                "point_at_distance",
                "ok",
                None,
                asterisk(130.0, 100.0),
            ),
        ),
        (
            &line,
            expected_entry(
                &line,
                "line",
                "ok",
                None,
                // The projections of a1 and a2 are -20 and 20 from their mean (120, 100); 10% of the span
                // of 40 is 4, so the segment runs from x = 96 to x = 144.
                vec![stroke(96.0, 100.0, 144.0, 100.0)],
            ),
        ),
        (
            &plane,
            expected_entry(
                &plane,
                "plane",
                "needs_3d",
                None,
                plane_outline(120.0, 110.0),
            ),
        ),
        (
            &normal,
            expected_entry(
                &normal,
                "normal",
                "needs_3d",
                None,
                // The base is 10 pt centred on a1 (100, 100); the rise runs from its midpoint to y = 90.
                vec![
                    stroke(95.0, 100.0, 105.0, 100.0),
                    stroke(100.0, 100.0, 100.0, 90.0),
                ],
            ),
        ),
    ];
    for (object, want) in &rows {
        assert_entry("each kind", &reply, object.as_str(), want)?;
    }
    assert_eq!(
        geometry_entries(&reply)?.len(),
        rows.len(),
        "one entry per geometry object: {reply}"
    );
    Ok(())
}

/// A point, centroid or line that is not ok in 2D has no layout entry and no ink: the drawing equals the one
/// of the same atoms without the objects.
#[test]
fn a_point_centroid_or_line_that_is_not_ok_in_2d_has_no_entry() -> TestResult {
    /// The objects of one row, added to the document in order. Each returns the ids it creates.
    type Build = fn(&App, &str) -> TestResult<Vec<String>>;
    fn centroid_of_coincident(application: &App, id: &str) -> TestResult<Vec<String>> {
        let centroid = add_object(
            application,
            id,
            geometry("centroid", on(&["a1", "a2"]), None, None),
        )?;
        Ok(vec![centroid])
    }
    fn line_through_coincident(application: &App, id: &str) -> TestResult<Vec<String>> {
        let line = add_object(
            application,
            id,
            geometry("line", on(&["a1", "a2"]), None, None),
        )?;
        Ok(vec![line])
    }
    fn fraction_on_coincident_centroid(application: &App, id: &str) -> TestResult<Vec<String>> {
        let centroid = add_object(
            application,
            id,
            geometry("centroid", on(&["a1", "a2"]), None, None),
        )?;
        let fraction = add_object(
            application,
            id,
            geometry(
                "point_at_fraction",
                vec![object_entry(&centroid), placed("a3")],
                Some(0.5),
                None,
            ),
        )?;
        Ok(vec![centroid, fraction])
    }
    // Atoms a1 and a2 both sit at (100, 100) pt, so their centroid and the line through them have no 2D value.
    // The fraction rests on that centroid, which has no point value, so it is basis_degenerate.
    let rows: [(&str, Build, &[&str]); 3] = [
        (
            "a centroid of two coincident atoms",
            centroid_of_coincident,
            &["coincident_points"],
        ),
        (
            "a line through two coincident atoms",
            line_through_coincident,
            &["coincident_points"],
        ),
        (
            "a point_at_fraction on that centroid",
            fraction_on_coincident_centroid,
            &["coincident_points", "basis_degenerate"],
        ),
    ];
    for (label, build, states) in rows {
        let (application, _directory) = fresh()?;
        let bare = carbons_at(
            &application,
            &[(100.0, 100.0), (100.0, 100.0), (140.0, 100.0)],
        )?;
        let with = carbons_at(
            &application,
            &[(100.0, 100.0), (100.0, 100.0), (140.0, 100.0)],
        )?;
        let ids = build(&application, &with)?;
        assert_eq!(
            ids.len(),
            states.len(),
            "{label}: the row creates one object per state"
        );
        let inspected = inspect(&application, &with)?;
        for (id, state) in ids.iter().zip(states) {
            assert_eq!(
                state_of(&inspected, id, "d2")?,
                *state,
                "{label}: the 2D state of {id}"
            );
        }
        let reply = render(&application, &with)?;
        assert!(
            geometry_entries(&reply)?.is_empty(),
            "{label}: a non-ok object has no layout entry: {reply}"
        );
        assert_eq!(
            svg_text(&application, &with)?,
            svg_text(&application, &bare)?,
            "{label}: the drawing changes when only non-ok objects are added"
        );
    }
    Ok(())
}

/// Planes and normals draw their marks in every 3D state, and their layout state is that 3D state.
#[test]
fn planes_and_normals_draw_in_every_3d_state() -> TestResult {
    // The coordinates the atoms hold when the objects are added, whether they are cleared afterwards, and the
    // 3D state of the plane. A plane cannot be added without coordinates, so a missing one is cleared later.
    let rows: [(&str, [[f64; 3]; 3], bool, &str); 3] = [
        ("no coordinates", NON_COLLINEAR, true, "needs_3d"),
        (
            "three non-collinear coordinates",
            NON_COLLINEAR,
            false,
            "ok",
        ),
        (
            "three collinear coordinates",
            COLLINEAR,
            false,
            "collinear_points",
        ),
    ];
    for (label, coordinates, clear, plane_state) in rows {
        let (application, _directory) = fresh()?;
        let id = triangle(&application)?;
        accepted(&application, &id, xyz_command(stored(coordinates)))?;
        let plane = add_object(
            &application,
            &id,
            geometry("plane", on(&["a1", "a2", "a3"]), None, None),
        )?;
        let normal = add_object(
            &application,
            &id,
            geometry(
                "normal",
                vec![placed("a1"), object_entry(&plane)],
                None,
                None,
            ),
        )?;
        if clear {
            accepted(&application, &id, xyz_command(cleared()))?;
        }
        let inspected = inspect(&application, &id)?;
        let reply = render(&application, &id)?;
        assert_eq!(
            state_of(&inspected, &plane, "d3")?,
            plane_state,
            "{label}: the plane's 3D state"
        );
        let normal_state = state_of(&inspected, &normal, "d3")?;
        assert_entry(
            label,
            &reply,
            &plane,
            &expected_entry(
                &plane,
                "plane",
                plane_state,
                None,
                plane_outline(120.0, 110.0),
            ),
        )?;
        assert_entry(
            label,
            &reply,
            &normal,
            &expected_entry(
                &normal,
                "normal",
                &normal_state,
                None,
                // The normal stands on a1 at (100, 100), whatever its 3D state.
                vec![
                    stroke(95.0, 100.0, 105.0, 100.0),
                    stroke(100.0, 100.0, 100.0, 90.0),
                ],
            ),
        )?;
    }
    Ok(())
}

/// A normal whose point is a point object without a 2D value has no entry, and its plane still draws.
#[test]
fn a_normal_on_a_point_object_without_a_2d_value_has_no_entry() -> TestResult {
    let (application, _directory) = fresh()?;
    // a1 and a2 coincide in 2D, so their centroid has no 2D value. a1, a3 and a4 are not collinear in 3D.
    let id = carbons_at(
        &application,
        &[
            (100.0, 100.0),
            (100.0, 100.0),
            (140.0, 100.0),
            (120.0, 130.0),
        ],
    )?;
    accepted(
        &application,
        &id,
        xyz_command(vec![
            ("a1".to_owned(), Some(NON_COLLINEAR[0])),
            ("a3".to_owned(), Some(NON_COLLINEAR[1])),
            ("a4".to_owned(), Some(NON_COLLINEAR[2])),
        ]),
    )?;
    let centroid = add_object(
        &application,
        &id,
        geometry("centroid", on(&["a1", "a2"]), None, None),
    )?;
    // The plane's atoms are (100, 100), (140, 100) and (120, 130) pt, so its centroid is (120, 110).
    let plane = add_object(
        &application,
        &id,
        geometry("plane", on(&["a1", "a3", "a4"]), None, None),
    )?;
    let normal = add_object(
        &application,
        &id,
        geometry(
            "normal",
            vec![object_entry(&centroid), object_entry(&plane)],
            None,
            None,
        ),
    )?;
    let reply = render(&application, &id)?;
    assert_eq!(
        geometry_entries(&reply)?.len(),
        1,
        "only the plane has an entry, so the normal {normal} has none: {reply}"
    );
    assert_entry(
        "the plane beside a normal without a point",
        &reply,
        &plane,
        &expected_entry(&plane, "plane", "ok", None, plane_outline(120.0, 110.0)),
    )?;
    Ok(())
}

/// Point and plane marks keep their size under any line width, and a point_at_distance moves with the bond
/// length only.
#[test]
fn marks_keep_their_size_under_any_line_width_or_bond_length() -> TestResult {
    // The setting, and the centre of the point_at_distance mark: one bond length (30 pt) from a1, or two.
    let rows: [(&str, Value, (f64, f64)); 2] = [
        (
            "line width 2.0 pt",
            json!({"op": "update_settings", "line_width_pt": 2.0}),
            (130.0, 100.0),
        ),
        (
            "bond length 60 pt",
            json!({"op": "update_settings", "bond_length_pt": 60.0}),
            (160.0, 100.0),
        ),
    ];
    for (label, setting, distance_at) in rows {
        let (application, _directory) = fresh()?;
        let id = triangle(&application)?;
        accepted(&application, &id, xyz_command(stored(NON_COLLINEAR)))?;
        let centroid = add_object(
            &application,
            &id,
            geometry("centroid", on(&["a1", "a2", "a3"]), None, None),
        )?;
        let fraction = add_object(
            &application,
            &id,
            geometry("point_at_fraction", on(&["a1", "a2"]), Some(0.25), None),
        )?;
        let distance = add_object(
            &application,
            &id,
            geometry("point_at_distance", on(&["a1", "a2"]), Some(1.523), None),
        )?;
        let plane = add_object(
            &application,
            &id,
            geometry("plane", on(&["a1", "a2", "a3"]), None, None),
        )?;
        // With coordinates, point_at_distance takes its 3D distance, which no bond length changes. Clearing them
        // puts the plane in needs_3d, and its marks are drawn all the same.
        accepted(&application, &id, xyz_command(cleared()))?;
        accepted(&application, &id, json!([setting]))?;
        let reply = render(&application, &id)?;
        assert_entry(
            label,
            &reply,
            &centroid,
            &expected_entry(&centroid, "centroid", "ok", None, asterisk(120.0, 110.0)),
        )?;
        assert_entry(
            label,
            &reply,
            &fraction,
            &expected_entry(
                &fraction,
                "point_at_fraction",
                "ok",
                None,
                asterisk(110.0, 100.0),
            ),
        )?;
        assert_entry(
            label,
            &reply,
            &distance,
            &expected_entry(
                &distance,
                "point_at_distance",
                "ok",
                None,
                asterisk(distance_at.0, distance_at.1),
            ),
        )?;
        assert_entry(
            label,
            &reply,
            &plane,
            &expected_entry(
                &plane,
                "plane",
                "needs_3d",
                None,
                plane_outline(120.0, 110.0),
            ),
        )?;
    }
    Ok(())
}

/// Asserts that the view box `actual` (x, y, width, height) is the view box `bare` of the same atoms, with each
/// edge pushed out to the ink box `ink` (left, top, right, bottom) where that box reaches further.
fn assert_view_box(label: &str, actual: [f64; 4], bare: [f64; 4], ink: [f64; 4]) {
    let [x, y, width, height] = actual;
    let [bare_x, bare_y, bare_width, bare_height] = bare;
    let [left, top, right, bottom] = ink;
    assert_number(&format!("{label}: the view box left"), x, bare_x.min(left));
    assert_number(&format!("{label}: the view box top"), y, bare_y.min(top));
    assert_number(
        &format!("{label}: the view box right"),
        x + width,
        (bare_x + bare_width).max(right),
    );
    assert_number(
        &format!("{label}: the view box bottom"),
        y + height,
        (bare_y + bare_height).max(bottom),
    );
}

/// Each entry's ink is its marks grown by 0.4 pt, and the SVG view box holds it: each edge of the view box is
/// the outer one of the atoms' box and the ink box, rounded outward to the hundredth.
#[test]
fn each_entry_ink_is_its_marks_grown_by_0_4_pt_and_the_view_box_holds_it() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = triangle(&application)?;
    accepted(&application, &id, xyz_command(stored(NON_COLLINEAR)))?;
    let plane = add_object(
        &application,
        &id,
        geometry("plane", on(&["a1", "a2", "a3"]), None, None),
    )?;
    add_object(
        &application,
        &id,
        geometry(
            "normal",
            vec![placed("a1"), object_entry(&plane)],
            None,
            None,
        ),
    )?;
    // The atoms alone give the view box of the same triangle. The normal on a1 rises from y = 100 to y = 90 and
    // its base spans x = 95 to 105, so its ink is x 94.6 to 105.4 and y 89.6 to 100.4.
    let bare = triangle(&application)?;
    let [x, y, width, height] = view_box_of(&svg_text(&application, &id)?)?;
    assert_view_box(
        "the normal",
        [x, y, width, height],
        view_box_of(&svg_text(&application, &bare)?)?,
        [94.6, 89.6, 105.4, 100.4],
    );

    // The atoms a1 at (100, 100) and a2 at (200, 100) give one view box. The line between them runs from x = 90
    // to 210, 10% of the 100 pt span past each end, so its ink is x 89.6 to 210.4 and y 99.6 to 100.4.
    let far_bare = carbons_at(&application, &[(100.0, 100.0), (200.0, 100.0)])?;
    let far = carbons_at(&application, &[(100.0, 100.0), (200.0, 100.0)])?;
    add_object(
        &application,
        &far,
        geometry("line", on(&["a1", "a2"]), None, None),
    )?;
    assert_view_box(
        "the line",
        view_box_of(&svg_text(&application, &far)?)?,
        view_box_of(&svg_text(&application, &far_bare)?)?,
        [89.6, 99.6, 210.4, 100.4],
    );
    Ok(())
}

/// The layout and the SVG follow the scene order: the centroid between the instance and the graphic, then
/// before the instance.
#[test]
fn geometry_paints_in_scene_order_in_render_scene_and_svg() -> TestResult {
    let (application, _directory) = fresh()?;
    // The bonded pair draws elements of its own, so the order can be read from the element positions.
    let bare = bonded_pair(&application)?;
    let base = element_kinds(&svg_text(&application, &bare)?)?.len();

    // Roots: instance, centroid, graphic.
    let between = bonded_pair(&application)?;
    accepted(
        &application,
        &between,
        json!([line_command((0.0, 50.0), (20.0, 50.0))]),
    )?;
    add_object(
        &application,
        &between,
        at_index(geometry("centroid", on(&["a1", "a2"]), None, None), 1),
    )?;
    // Roots: centroid, instance, graphic.
    let first = bonded_pair(&application)?;
    accepted(
        &application,
        &first,
        json!([line_command((0.0, 50.0), (20.0, 50.0))]),
    )?;
    add_object(
        &application,
        &first,
        at_index(geometry("centroid", on(&["a1", "a2"]), None, None), 0),
    )?;

    let between_reply = render(&application, &between)?;
    assert_eq!(
        kinds_of(&between_reply)?,
        ["instance", "geometry", "graphic"],
        "render.scene order for instance, centroid, graphic: {between_reply}"
    );
    let first_reply = render(&application, &first)?;
    assert_eq!(
        kinds_of(&first_reply)?,
        ["geometry", "instance", "graphic"],
        "render.scene order for centroid, instance, graphic: {first_reply}"
    );

    let between_expected: Vec<&str> = std::iter::repeat_n("other", base)
        .chain(["geometry", "graphic"])
        .collect();
    assert_eq!(
        element_kinds(&svg_text(&application, &between)?)?,
        between_expected,
        "the SVG draws the centroid after the instance and before the graphic"
    );
    let first_expected: Vec<&str> = std::iter::once("geometry")
        .chain(std::iter::repeat_n("other", base))
        .chain(std::iter::once("graphic"))
        .collect();
    assert_eq!(
        element_kinds(&svg_text(&application, &first)?)?,
        first_expected,
        "the SVG draws the centroid before the instance"
    );
    Ok(())
}

/// Each geometry object is one round-capped group of stroke width 0.8 in its colour, with one element per mark.
#[test]
fn svg_writes_each_geometry_as_a_round_capped_0_8_pt_group() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = triangle(&application)?;
    accepted(&application, &id, xyz_command(stored(NON_COLLINEAR)))?;
    add_object(
        &application,
        &id,
        geometry("centroid", on(&["a1", "a2", "a3"]), None, None),
    )?;
    add_object(
        &application,
        &id,
        geometry("centroid", on(&["a1", "a2", "a3"]), None, Some("#FF0000")),
    )?;
    add_object(
        &application,
        &id,
        geometry("plane", on(&["a1", "a2", "a3"]), None, None),
    )?;
    let text = svg_text(&application, &id)?;
    let document = roxmltree::Document::parse(&text)?;
    let groups: Vec<_> = top_level(&document)
        .into_iter()
        .filter(|node| node.attribute("stroke-linecap") == Some("round"))
        .collect();
    // The stroke colour, the element of each mark and the number of marks, in scene order: the black centroid
    // (three lines), the red centroid (three lines) and the black plane (one polygon).
    let expected = [
        ("#000000", "line", 3),
        ("#FF0000", "line", 3),
        ("#000000", "polygon", 1),
    ];
    assert_eq!(
        groups.len(),
        expected.len(),
        "one geometry group per object: {text}"
    );
    for (group, (colour, element, count)) in groups.iter().zip(expected) {
        assert_eq!(group.tag_name().name(), "g", "{text}");
        assert_eq!(group.attribute("fill"), Some("none"), "{text}");
        assert_eq!(group.attribute("stroke"), Some(colour), "{text}");
        assert_eq!(group.attribute("stroke-linecap"), Some("round"), "{text}");
        assert_eq!(group.attribute("stroke-linejoin"), Some("round"), "{text}");
        assert_eq!(group.attribute("stroke-width"), Some("0.8"), "{text}");
        let marks = element_children(*group);
        assert_eq!(marks.len(), count, "one element per mark in {text}");
        for mark in marks {
            assert_eq!(mark.tag_name().name(), element, "{text}");
        }
    }
    Ok(())
}

/// The model ids of the slice: the SVG writer, render.scene (both fields), the PNG and the PDF.
#[test]
fn model_ids_follow_the_slice() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = triangle(&application)?;
    add_object(
        &application,
        &id,
        geometry("centroid", on(&["a1", "a2", "a3"]), None, None),
    )?;
    let scene = render(&application, &id)?;
    assert_eq!(scene["model_id"], SCENE_MODEL, "render.scene model_id");
    assert_eq!(
        scene["result"]["model"], SCENE_MODEL,
        "render.scene result.model"
    );
    for (format, model) in [("svg", SVG_MODEL), ("png", PNG_MODEL), ("pdf", PDF_MODEL)] {
        let (reply, _) = export_of(&application, &id, format, None)?;
        check_exported(&reply)?;
        assert_eq!(reply["model_id"], model, "the {format} export model_id");
    }
    Ok(())
}

/// A geometry object changes the SVG, PNG and PDF bytes and adds one layout entry, but adds no loss and changes
/// neither the consent nor the outcome of an export.
#[test]
fn geometry_changes_the_drawing_but_adds_no_svg_png_or_pdf_loss() -> TestResult {
    let (application, _directory) = fresh()?;
    let bare = triangle(&application)?;
    let with = triangle(&application)?;
    add_object(
        &application,
        &with,
        geometry("centroid", on(&["a1", "a2", "a3"]), None, None),
    )?;
    for format in ["svg", "png", "pdf"] {
        let (bare_reply, bare_consent) = export_of(&application, &bare, format, None)?;
        let (with_reply, with_consent) = export_of(&application, &with, format, None)?;
        check_exported(&bare_reply)?;
        check_exported(&with_reply)?;
        assert_eq!(
            bare_consent, with_consent,
            "{format}: the consent the export asks for differs"
        );
        assert_eq!(
            bare_reply["outcome"], with_reply["outcome"],
            "{format}: the outcome differs"
        );
        assert_eq!(
            loss_features(&bare_reply)?,
            loss_features(&with_reply)?,
            "{format}: the geometry object adds a loss"
        );
        assert_ne!(
            drawn_bytes(&bare_reply, format)?,
            drawn_bytes(&with_reply, format)?,
            "{format}: the geometry object does not change the drawing"
        );
    }

    let bare_scene = render(&application, &bare)?;
    let with_scene = render(&application, &with)?;
    assert_eq!(
        bare_scene["result"]["layout"]["instances"], with_scene["result"]["layout"]["instances"],
        "the instances of the layout are unchanged"
    );
    assert_eq!(
        geometry_entries(&with_scene)?.len(),
        1,
        "the geometry object has one layout entry"
    );
    let without: Vec<Value> = layout_objects(&with_scene)?
        .iter()
        .filter(|object| object["kind"] != "geometry")
        .cloned()
        .collect();
    assert_eq!(
        without.as_slice(),
        layout_objects(&bare_scene)?,
        "the layout differs only by the geometry entry"
    );
    Ok(())
}

/// With a page setup, a geometry object is a unit of the cell its ink overlaps most (a tie goes to the lower
/// index), an ink edge on the printable edge is a member, ink past that edge is crossing, and no ink or no
/// overlap is off_grid.
#[test]
fn geometry_roots_are_page_units_by_their_ink() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = create(&application)?;
    // Each object rests on its own pair of atoms, a1 and a2 for the first and so on:
    // member (100, 100); tie (200, 100); edge (23.86, 105); crossing (19.86, 100); no ink; off grid (1000, 100).
    accepted(
        &application,
        &id,
        json!([
            carbon(90.0, 100.0),
            carbon(110.0, 100.0),
            carbon(190.0, 100.0),
            carbon(210.0, 100.0),
            carbon(23.86, 100.0),
            carbon(23.86, 110.0),
            carbon(9.86, 100.0),
            carbon(29.86, 100.0),
            carbon(300.0, 100.0),
            carbon(300.0, 100.0),
            carbon(990.0, 100.0),
            carbon(1010.0, 100.0),
        ]),
    )?;
    accepted(&application, &id, page_grid(2))?;
    let member = add_object(
        &application,
        &id,
        geometry("centroid", on(&["a1", "a2"]), None, None),
    )?;
    let tie = add_object(
        &application,
        &id,
        geometry("centroid", on(&["a3", "a4"]), None, None),
    )?;
    let edge = add_object(
        &application,
        &id,
        geometry("centroid", on(&["a5", "a6"]), None, None),
    )?;
    let crossing = add_object(
        &application,
        &id,
        geometry("centroid", on(&["a7", "a8"]), None, None),
    )?;
    let no_ink = add_object(
        &application,
        &id,
        geometry("centroid", on(&["a9", "a10"]), None, None),
    )?;
    let outside = add_object(
        &application,
        &id,
        geometry("centroid", on(&["a11", "a12"]), None, None),
    )?;
    let reply = render(&application, &id)?;
    let pages = &reply["result"]["pages"];
    let cells = pages["cells"]
        .as_array()
        .ok_or("render.scene lists no page cells")?;
    let (Some(first), Some(second)) = (cells.first(), cells.get(1)) else {
        return Err("the grid of two columns has fewer than two cells".into());
    };
    assert!(
        lists_unit(&first["members"], &member),
        "the centroid inside the printable area is a member of cell 0: {pages}"
    );
    assert!(
        lists_unit(&first["members"], &edge),
        "ink on the printable edge is a member of cell 0: {pages}"
    );
    assert!(
        lists_unit(&first["crossing"], &tie),
        "the tie overlaps cells 0 and 1 equally, so it is a crossing unit of cell 0: {pages}"
    );
    assert!(
        lists_unit(&first["crossing"], &crossing),
        "ink past the printable edge is crossing in cell 0: {pages}"
    );
    for id in [&member, &tie, &edge, &crossing] {
        assert!(
            !lists_unit(&second["members"], id) && !lists_unit(&second["crossing"], id),
            "cell 1 lists no unit of {id}: {pages}"
        );
    }
    assert_eq!(
        listed_count(pages, &no_ink)?,
        0,
        "a centroid without marks is not a page unit: {pages}"
    );
    assert!(
        lists_unit(&pages["off_grid"], &outside),
        "a centroid outside the grid is off_grid: {pages}"
    );
    for id in [&member, &tie, &edge, &crossing, &outside] {
        assert_eq!(
            listed_count(pages, id)?,
            1,
            "{id} is listed exactly once: {pages}"
        );
    }
    Ok(())
}

/// A selection of a drawn geometry object exports its rounded ink box; a selection of an undrawn one is
/// refused as region_empty and changes nothing.
#[test]
fn a_selection_of_geometry_exports_its_ink_region() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = triangle(&application)?;
    let centroid = add_object(
        &application,
        &id,
        geometry("centroid", on(&["a1", "a2", "a3"]), None, None),
    )?;
    let region = json!({"kind": "selection", "selection": {"objects": [centroid]}});
    let (reply, _) = export_of(&application, &id, "svg", Some(region))?;
    check_exported(&reply)?;
    // The centroid (120, 110) draws x 116.54 to 123.46 and y 106 to 114; grown by 0.4 pt that is x 116.14 to
    // 123.86 and y 105.6 to 114.4. The writer prints the view box at the hundredth, so the width is 7.72 and
    // the height 8.8.
    let [x, y, width, height] = view_box_of(content_of(&reply)?)?;
    assert_number("the region's view box left", x, 116.14);
    assert_number("the region's view box top", y, 105.6);
    assert_number("the region's view box width", width, 7.72);
    assert_number("the region's view box height", height, 8.8);

    // Two coincident atoms make a centroid with no ink, so the selection of that object has no region.
    let coincident = carbons_at(&application, &[(100.0, 100.0), (100.0, 100.0)])?;
    let undrawn = add_object(
        &application,
        &coincident,
        geometry("centroid", on(&["a1", "a2"]), None, None),
    )?;
    let before = snapshot(&application, &coincident)?;
    let region = json!({"kind": "selection", "selection": {"objects": [undrawn]}});
    let (refused, _) = export_of(&application, &coincident, "svg", Some(region))?;
    assert!(
        !matches!(refused["outcome"].as_str(), Some("ok" | "partial")),
        "an undrawn selection has no region to export: {refused}"
    );
    let codes = refused["diagnostics"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["code"] == "region_empty"));
    assert!(codes, "the refusal names region_empty: {refused}");
    let after = snapshot(&application, &coincident)?;
    assert_eq!(
        after["document"], before["document"],
        "the refused export changes no document"
    );
    Ok(())
}

/// One of each kind, one of them coloured, as an SVG golden and a render.scene golden. A blessing run writes
/// both files; a normal run compares them byte for byte.
#[test]
fn geometry_goldens_match() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = triangle(&application)?;
    accepted(&application, &id, xyz_command(stored(NON_COLLINEAR)))?;
    add_object(
        &application,
        &id,
        geometry("centroid", on(&["a1", "a2", "a3"]), None, Some("#FF0000")),
    )?;
    add_object(
        &application,
        &id,
        geometry("point_at_fraction", on(&["a1", "a2"]), Some(0.25), None),
    )?;
    add_object(
        &application,
        &id,
        geometry("point_at_distance", on(&["a1", "a2"]), Some(1.523), None),
    )?;
    add_object(
        &application,
        &id,
        geometry("line", on(&["a1", "a2"]), None, None),
    )?;
    let plane = add_object(
        &application,
        &id,
        geometry("plane", on(&["a1", "a2", "a3"]), None, None),
    )?;
    add_object(
        &application,
        &id,
        geometry(
            "normal",
            vec![placed("a1"), object_entry(&plane)],
            None,
            None,
        ),
    )?;
    let (drawing, _) = export_of(&application, &id, "svg", None)?;
    check_exported(&drawing)?;
    let scene = render(&application, &id)?;
    let layout = json!({"model": SCENE_MODEL, "geometry": geometry_entries(&scene)?});
    let layout_text = format!("{}\n", serde_json::to_string_pretty(&layout)?);
    check_goldens(&[
        ("geometry-marks.svg", content_of(&drawing)?.to_owned()),
        ("geometry-marks-layout.json", layout_text),
    ])
}

/// A geometry object that draws no marks is not a page unit: a PDF export reports no `pdf_off_grid` loss
/// for it, and `render.scene` lists it nowhere.
#[test]
fn a_geometry_object_without_marks_is_no_page_unit_and_no_pdf_loss() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = carbons_at(&application, &[(100.0, 100.0), (100.0, 100.0)])?;
    accepted(&application, &id, page_grid(1))?;
    let undrawn = add_object(
        &application,
        &id,
        geometry("point_at_distance", on(&["a1", "a2"]), Some(1.0), None),
    )?;
    let reply = render(&application, &id)?;
    let pages = &reply["result"]["pages"];
    assert_eq!(
        listed_count(pages, &undrawn)?,
        0,
        "an undrawn geometry object is in no page list: {pages}"
    );
    let (exported, _) = export_of(&application, &id, "pdf", None)?;
    check_exported(&exported)?;
    assert!(
        !loss_features(&exported)?
            .iter()
            .any(|feature| feature == "pdf_off_grid"),
        "no pdf_off_grid loss for an undrawn geometry object: {exported}"
    );
    Ok(())
}
