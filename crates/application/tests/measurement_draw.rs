//! Measurements drawn by SVG, PNG, PDF and `render.scene` (P37 S3b). Each check reads the reply of a request
//! through `Application::execute`, and each expected number is hand arithmetic written beside its assertion.
//! A 2D distance is its length in pt times 1.523 angstrom over the 30 pt bond length, so 30 pt reads 1.52
//! angstrom. A label is centred on its anchor, and its box is the advance sum of its text, plus twice the font's
//! overhang at its size, plus 4 pt. The sans-serif advances used here are 0.57 em for a 1, 0.66 em for a 5, 0.65
//! em for a 2 or a 3, 0.74 em for a D, and 1.1 em for each character that the table does not list (a dot, a
//! space, the angstrom sign, a bracket), with an overhang of 0.04 em. The serif advances are 0.65 em for a digit
//! and 0.82 em for a D, with an overhang of 0.11 em. A connector is a 0.8 pt dashed polyline whose ink grows by
//! 0.4 pt on each side. The writer rounds every number to the hundredth, so the literals carry at most two decimals.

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
/// The keys of a measurement's `render.scene` entry, and no others.
const ENTRY_KEYS: [&str; 9] = [
    "kind",
    "id",
    "measurement",
    "shown",
    "text",
    "anchor",
    "box",
    "marks",
    "color",
];
/// The atoms a1 to a4 of a dihedral in 2D, in pt: a1 (100, 100), a2 (130, 100), a3 (130, 130), a4 (160, 130).
const CHAIN_2D: [(f64, f64); 4] = [
    (100.0, 100.0),
    (130.0, 100.0),
    (130.0, 130.0),
    (160.0, 130.0),
];
/// Coordinates for a1 to a4 whose dihedral is -60 degrees: with b = (0, 0, 0) and c = (1, 0, 0), the dihedral
/// of d = c + (0, cos t, sin t) is t, and cos t = 0.5 and sin t = -0.866 give t of about -59.9993 degrees.
const STAGGERED: [[f64; 3]; 4] = [
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 0.5, -0.866],
];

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

/// `add_atom` of a carbon at (x, y) pt bonded to atom `to`. A bonded carbon that records nothing is a bare vertex,
/// so it draws no "C" label, and no label ink reaches the view box.
fn bonded_carbon(x: f64, y: f64, to: &str) -> Value {
    json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": y},
           "bond_to": {"atom": to, "order": "single"}})
}

/// A new document of a1 at (100, 100) and a2 at (130, 100) bonded to it, and its id.
fn bonded_pair(application: &App) -> TestResult<String> {
    let id = create(application)?;
    accepted(
        application,
        &id,
        json!([carbon(100.0, 100.0), bonded_carbon(130.0, 100.0, "a1")]),
    )?;
    Ok(id)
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

/// `add_geometry` of `kind` over `basis`.
fn geometry(kind: &str, basis: Vec<Value>) -> Value {
    json!({"op": "add_geometry", "geometry": kind, "basis": basis})
}

/// `add_geometry` of `kind` over `basis` with its value set to `value`.
fn valued_geometry(kind: &str, basis: Vec<Value>, value: f64) -> Value {
    let mut command = geometry(kind, basis);
    command["value"] = json!(value);
    command
}

/// `add_measurement` of `kind` over `basis`, with the default label offset and colour.
fn measure(kind: &str, basis: Vec<Value>) -> Value {
    json!({"op": "add_measurement", "measurement": kind, "basis": basis})
}

/// `command` with `key` set to `value`.
fn with(mut command: Value, key: &str, value: Value) -> Value {
    command[key] = value;
    command
}

/// `command` with its label offset set to (dx, dy) pt.
fn with_offset(command: Value, dx: f64, dy: f64) -> Value {
    with(command, "label_offset", json!({"dx": dx, "dy": dy}))
}

/// `command` placed at `index` among the roots of the scene.
fn at_index(command: Value, index: u64) -> Value {
    with(command, "index", json!(index))
}

/// The `set_atom_coordinates_3d` entries that store `xyz` on a1 to a4 in order, or clear them when `xyz` is None.
fn chain_entries(xyz: Option<[[f64; 3]; 4]>) -> Vec<(&'static str, Option<[f64; 3]>)> {
    let names = ["a1", "a2", "a3", "a4"];
    match xyz {
        Some(points) => names
            .into_iter()
            .zip(points)
            .map(|(name, point)| (name, Some(point)))
            .collect(),
        None => names.into_iter().map(|name| (name, None)).collect(),
    }
}

/// One transaction of `set_atom_coordinates_3d` for the atoms `entries` of s1. A `None` clears that atom's coordinates.
fn xyz_command(entries: &[(&str, Option<[f64; 3]>)]) -> Value {
    let atoms: Vec<Value> = entries
        .iter()
        .map(|&(name, xyz)| {
            let xyz = xyz.map(|[x, y, z]| json!({"x": x, "y": y, "z": z}));
            json!({"atom": name, "xyz": xyz})
        })
        .collect();
    json!([{"op": "set_atom_coordinates_3d", "instance": "s1", "atoms": atoms}])
}

/// Sends `commands` to document `id` as one transaction, which must be accepted, and returns its reply.
fn accepted(application: &App, id: &str, commands: Value) -> TestResult<Value> {
    let reply = transact(application, id, commands)?;
    if reply["outcome"] != "ok" {
        return Err(format!("the transaction was refused: {reply}").into());
    }
    Ok(reply)
}

/// Stores the coordinates `entries` of s1 in one accepted transaction.
fn set_xyz(application: &App, id: &str, entries: &[(&str, Option<[f64; 3]>)]) -> TestResult {
    accepted(application, id, xyz_command(entries))?;
    Ok(())
}

/// A new document with one carbon at each of `positions` in s1, bonded to none, and its id.
fn carbons_at(application: &App, positions: &[(f64, f64)]) -> TestResult<String> {
    let id = create(application)?;
    let commands: Vec<Value> = positions.iter().map(|&(x, y)| carbon(x, y)).collect();
    accepted(application, &id, Value::Array(commands))?;
    Ok(id)
}

/// A new document with carbons at `positions` and the page setup of `columns` 200 pt cells in one row, with 20 pt
/// margins, and its id.
fn paged_carbons(application: &App, positions: &[(f64, f64)], columns: u64) -> TestResult<String> {
    let id = carbons_at(application, positions)?;
    accepted(application, &id, page_grid(columns))?;
    Ok(id)
}

/// The page setup command of `columns` 200 pt cells in one row, with 20 pt margins.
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

/// A new document of the four atoms of `CHAIN_2D`, the coordinates `xyz` stored on them and one dihedral over them
/// with label offset `offset`. It returns the document id and the dihedral's id.
fn dihedral_document(
    application: &App,
    xyz: [[f64; 3]; 4],
    offset: (f64, f64),
) -> TestResult<(String, String)> {
    let id = carbons_at(application, &CHAIN_2D)?;
    set_xyz(application, &id, &chain_entries(Some(xyz)))?;
    let command = with_offset(
        measure("dihedral", on(&["a1", "a2", "a3", "a4"])),
        offset.0,
        offset.1,
    );
    let dihedral = add_object(application, &id, command)?;
    Ok((id, dihedral))
}

/// The ids of the scene objects of a document view, in scene order.
fn object_ids(view: &Value) -> TestResult<Vec<String>> {
    let objects = view["document"]["scene"]["objects"]
        .as_array()
        .ok_or_else(|| format!("the view lists no scene objects: {view}"))?;
    let mut ids = Vec::new();
    for object in objects {
        ids.push(text_of(object, "id")?);
    }
    Ok(ids)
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

/// The layout objects of a `render.scene` reply, in paint order.
fn layout_objects(reply: &Value) -> TestResult<&[Value]> {
    reply["result"]["layout"]["objects"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "render.scene lists no layout objects".into())
}

/// The kind of each layout object of a `render.scene` reply, in paint order.
fn kinds_of(reply: &Value) -> TestResult<Vec<String>> {
    let mut kinds = Vec::new();
    for object in layout_objects(reply)? {
        kinds.push(text_of(object, "kind")?);
    }
    Ok(kinds)
}

/// The layout entries of the measurements of a `render.scene` reply, in paint order.
fn measurement_entries(reply: &Value) -> TestResult<Vec<&Value>> {
    Ok(layout_objects(reply)?
        .iter()
        .filter(|object| object["kind"] == "measurement")
        .collect())
}

/// The layout entry of measurement `id` in a `render.scene` reply, which must be the only one.
fn entry_of<'a>(reply: &'a Value, id: &str) -> TestResult<&'a Value> {
    let matching: Vec<&Value> = measurement_entries(reply)?
        .into_iter()
        .filter(|entry| entry["id"] == id)
        .collect();
    match matching.as_slice() {
        [only] => Ok(*only),
        _ => Err(format!("{id} has {} layout entries in {reply}", matching.len()).into()),
    }
}

/// The layout entries of the measurements that a `render.scene` reply gives, as the golden layout file lists them.
fn golden_layout(reply: &Value) -> TestResult<String> {
    let entries: Vec<Value> = measurement_entries(reply)?.into_iter().cloned().collect();
    let layout = json!({"model": SCENE_MODEL, "measurements": entries});
    Ok(format!("{}\n", serde_json::to_string_pretty(&layout)?))
}

/// Asserts that each key of `want` has the value that `want` gives in `entry`, numbers within `TOLERANCE`.
fn assert_fields(label: &str, entry: &Value, want: &Value) -> TestResult {
    let wanted = want
        .as_object()
        .ok_or_else(|| format!("{label}: the expected fields are not an object"))?;
    for (key, expected) in wanted {
        assert_close(&format!("{label}: {key}"), &entry[key.as_str()], expected);
    }
    Ok(())
}

/// Asserts that `actual` equals `expected`: objects have the same keys, arrays the same length, numbers agree within
/// `TOLERANCE`, and any other value is equal.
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

/// Asserts that a box (x, y, width, height) or a view box equals `want`, each number within `TOLERANCE`.
fn assert_box(label: &str, actual: [f64; 4], want: [f64; 4]) {
    for ((name, found), expected) in ["x", "y", "width", "height"]
        .into_iter()
        .zip(actual)
        .zip(want)
    {
        assert_number(&format!("{label}: {name}"), found, expected);
    }
}

/// A stroke from (x1, y1) to (x2, y2) pt, as `render.scene` writes a line mark.
fn line_mark(x1: f64, y1: f64, x2: f64, y2: f64) -> Value {
    json!({"shape": "line", "x1": x1, "y1": y1, "x2": x2, "y2": y2})
}

/// The three connector marks of the dihedral over `CHAIN_2D`: a1 to a2, a2 to a3 and a3 to a4, in order.
fn chain_marks() -> Value {
    json!([
        line_mark(100.0, 100.0, 130.0, 100.0),
        line_mark(130.0, 100.0, 130.0, 130.0),
        line_mark(130.0, 130.0, 160.0, 130.0),
    ])
}

/// `document.export` of `format` for document `id`, drawing `region` when one is given. When the first answer asks
/// for the losses to be accepted, the export is repeated with that loss digest. It returns the reply and whether
/// the first answer asked for consent.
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

/// The pixel width and height of a PNG, from its IHDR chunk: four big-endian bytes each after the 16 bytes of
/// signature, chunk length and chunk type.
fn png_size(bytes: &[u8]) -> TestResult<(u32, u32)> {
    let width = bytes.get(16..20).ok_or("the PNG has no IHDR width")?;
    let height = bytes.get(20..24).ok_or("the PNG has no IHDR height")?;
    Ok((
        u32::from_be_bytes(width.try_into()?),
        u32::from_be_bytes(height.try_into()?),
    ))
}

/// The number under attribute `name` of an SVG element.
fn number_attribute(node: roxmltree::Node<'_, '_>, name: &str) -> TestResult<f64> {
    let text = node
        .attribute(name)
        .ok_or_else(|| format!("the element has no {name} attribute"))?;
    Ok(text.parse::<f64>()?)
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

/// The cells of a `render.scene` page result, in order.
fn cells_of(pages: &Value) -> TestResult<&[Value]> {
    pages["cells"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "render.scene lists no page cells".into())
}

/// Whether a list of page units (`members`, `crossing` or `off_grid`) names measurement `id`.
fn lists_unit(units: &Value, id: &str) -> bool {
    units
        .as_array()
        .is_some_and(|units| units.iter().any(|unit| unit["object"] == id))
}

/// How many times the page lists of a `render.scene` page result name measurement `id`.
fn listed_count(pages: &Value, id: &str) -> TestResult<usize> {
    let mut count = 0;
    for cell in cells_of(pages)? {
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

/// The document of a snapshot without its scene and revision: the atoms, bonds and the other fields that a
/// measurement must leave alone.
fn chemistry(snapshot: &Value) -> Value {
    let mut document = snapshot["document"].clone();
    if let Some(fields) = document.as_object_mut() {
        fields.remove("scene");
        fields.remove("revision");
    }
    document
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

/// Two atoms 30 pt apart in 2D, a distance between them and the reply: the 2D value reads 1.52 angstrom, the
/// connector is the line from a1 to a2 and the anchor is their midpoint (115, 100). Once 1.54 angstrom is stored
/// between them, the 3D value wins (D2) and the connector and anchor are the same.
#[test]
fn distance_points_2d_and_3d() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = carbons_at(&application, &[(100.0, 100.0), (130.0, 100.0)])?;
    let distance = add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
    // 30 pt x 1.523 angstrom / 30 pt = 1.523 angstrom in 2D, which reads 1.52.
    let scene = render(&application, &id)?;
    assert_fields(
        "the 2D distance",
        entry_of(&scene, &distance)?,
        &json!({
            "measurement": "distance",
            "shown": "2d",
            "text": "1.52 \u{00C5} (2D)",
            "anchor": {"x": 115.0, "y": 100.0},
            "marks": [line_mark(100.0, 100.0, 130.0, 100.0)],
            "color": null,
        }),
    )?;
    set_xyz(
        &application,
        &id,
        &[
            ("a1", Some([0.0, 0.0, 0.0])),
            ("a2", Some([1.54, 0.0, 0.0])),
        ],
    )?;
    let scene = render(&application, &id)?;
    assert_fields(
        "the 3D distance",
        entry_of(&scene, &distance)?,
        &json!({
            "shown": "3d",
            "text": "1.54 \u{00C5}",
            "anchor": {"x": 115.0, "y": 100.0},
            "marks": [line_mark(100.0, 100.0, 130.0, 100.0)],
        }),
    )
}

/// A dihedral of about +0.029 or -0.029 degrees (the atan of 0.0005). Both read 0.0, and the negative one is never
/// written -0.0 (D2): a negative zero result is written without its sign.
#[test]
fn near_zero_dihedral_is_unsigned() -> TestResult {
    for z in [0.0005, -0.0005] {
        let (application, _directory) = fresh()?;
        let xyz = [
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, z],
        ];
        let (id, dihedral) = dihedral_document(&application, xyz, (0.0, 0.0))?;
        let scene = render(&application, &id)?;
        // The B-C midpoint of CHAIN_2D is ((130 + 130) / 2, (100 + 130) / 2) = (130, 115).
        assert_fields(
            &format!("a dihedral with a4 z = {z}"),
            entry_of(&scene, &dihedral)?,
            &json!({
                "measurement": "dihedral",
                "shown": "3d",
                "text": "0.0\u{00B0}",
                "anchor": {"x": 130.0, "y": 115.0},
                "marks": chain_marks(),
            }),
        )?;
    }
    Ok(())
}

/// A staggered dihedral of -59.9993 degrees rounds to -60.0, written with the ASCII hyphen-minus (U+002D) and the
/// degree sign (U+00B0), never the minus sign (U+2212).
#[test]
fn negative_dihedral_uses_hyphen_minus() -> TestResult {
    let (application, _directory) = fresh()?;
    let (id, dihedral) = dihedral_document(&application, STAGGERED, (0.0, 0.0))?;
    let scene = render(&application, &id)?;
    let entry = entry_of(&scene, &dihedral)?;
    assert_fields(
        "the staggered dihedral",
        entry,
        &json!({
            "shown": "3d",
            "text": "-60.0\u{00B0}",
            "anchor": {"x": 130.0, "y": 115.0},
            "marks": chain_marks(),
        }),
    )?;
    let text = text_of(entry, "text")?;
    assert!(
        text.chars().all(|c| c != '\u{2212}'),
        "the minus sign is ASCII: {text:?}"
    );
    Ok(())
}

/// Rust formats a tie to the even digit: 0.125 is exact and reads 0.12 (the 2 is even), and 0.375 reads 0.38 (the
/// 8 is even). Each distance is a 3D value, from coordinates stored 0.125 or 0.375 angstrom apart on the x axis.
#[test]
fn tie_rounding_is_half_even() -> TestResult {
    for (length, text) in [(0.125, "0.12 \u{00C5}"), (0.375, "0.38 \u{00C5}")] {
        let (application, _directory) = fresh()?;
        let id = carbons_at(&application, &[(100.0, 100.0), (130.0, 100.0)])?;
        set_xyz(
            &application,
            &id,
            &[
                ("a1", Some([0.0, 0.0, 0.0])),
                ("a2", Some([length, 0.0, 0.0])),
            ],
        )?;
        let distance = add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
        let scene = render(&application, &id)?;
        assert_fields(
            &format!("a 3D distance of {length} angstrom"),
            entry_of(&scene, &distance)?,
            &json!({"shown": "3d", "text": text}),
        )?;
    }
    Ok(())
}

/// A dihedral with no coordinates has no value in 2D or in 3D, so its label reads n/a and shows nothing. Its
/// connector still joins a1 to a4 in order, and its anchor is the B-C midpoint with the offset: (130, 115) + (5, -7).
#[test]
fn dihedral_na_keeps_its_connector() -> TestResult {
    let (application, _directory) = fresh()?;
    let (id, dihedral) = dihedral_document(&application, STAGGERED, (5.0, -7.0))?;
    set_xyz(&application, &id, &chain_entries(None))?;
    let scene = render(&application, &id)?;
    assert_fields(
        "a dihedral without coordinates",
        entry_of(&scene, &dihedral)?,
        &json!({
            "shown": "none",
            "text": "n/a",
            "anchor": {"x": 135.0, "y": 108.0},
            "marks": chain_marks(),
        }),
    )
}

/// The angle at V (130, 100) between VA = (-30, 0) and VB = (0, 30) is 90 degrees in 2D. The unit bisector is
/// (-1, 1) / sqrt(2), so the anchor is V + 12 pt times it: (130 - 8.4853, 100 + 8.4853), which rounds to
/// (121.51, 108.49). The offset (5, -7) moves it to (126.51, 101.49), so dx and dy are both applied.
#[test]
fn vertex_angle_anchor() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = carbons_at(
        &application,
        &[(100.0, 100.0), (130.0, 100.0), (130.0, 130.0)],
    )?;
    let plain = add_object(&application, &id, measure("angle", on(&["a1", "a2", "a3"])))?;
    let shifted = add_object(
        &application,
        &id,
        with_offset(measure("angle", on(&["a1", "a2", "a3"])), 5.0, -7.0),
    )?;
    let scene = render(&application, &id)?;
    let marks = json!([
        line_mark(100.0, 100.0, 130.0, 100.0),
        line_mark(130.0, 100.0, 130.0, 130.0),
    ]);
    assert_fields(
        "the angle without an offset",
        entry_of(&scene, &plain)?,
        &json!({
            "shown": "2d",
            "text": "90.0\u{00B0} (2D)",
            "anchor": {"x": 121.51, "y": 108.49},
            "marks": marks.clone(),
        }),
    )?;
    assert_fields(
        "the angle with an offset",
        entry_of(&scene, &shifted)?,
        &json!({
            "shown": "2d",
            "text": "90.0\u{00B0} (2D)",
            "anchor": {"x": 126.51, "y": 101.49},
            "marks": marks,
        }),
    )
}

/// A straight angle has opposite arms, so its bisector is undefined and its anchor is 12 pt above V: (130, 88). An
/// angle whose a4 lies on V has a zero arm, so it has no value (n/a) and the same anchor, and its connector still
/// runs a4 to V to a5, with the zero-length first mark.
#[test]
fn straight_and_zero_arm_angles_anchor_above_v() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = carbons_at(
        &application,
        &[
            (100.0, 100.0),
            (130.0, 100.0),
            (160.0, 100.0),
            (130.0, 100.0),
            (130.0, 130.0),
        ],
    )?;
    let straight = add_object(&application, &id, measure("angle", on(&["a1", "a2", "a3"])))?;
    let zero = add_object(&application, &id, measure("angle", on(&["a4", "a2", "a5"])))?;
    let scene = render(&application, &id)?;
    assert_fields(
        "the straight angle",
        entry_of(&scene, &straight)?,
        &json!({
            "shown": "2d",
            "text": "180.0\u{00B0} (2D)",
            "anchor": {"x": 130.0, "y": 88.0},
            "marks": [
                line_mark(100.0, 100.0, 130.0, 100.0),
                line_mark(130.0, 100.0, 160.0, 100.0),
            ],
        }),
    )?;
    assert_fields(
        "the zero-arm angle",
        entry_of(&scene, &zero)?,
        &json!({
            "shown": "none",
            "text": "n/a",
            "anchor": {"x": 130.0, "y": 88.0},
            "marks": [
                line_mark(130.0, 100.0, 130.0, 100.0),
                line_mark(130.0, 100.0, 130.0, 130.0),
            ],
        }),
    )
}

/// The three pairs with a line or a plane. A point to a line joins the point to the midpoint of the line's drawn
/// segment, (120, 100), and its 2D distance is the perpendicular 30 pt, 1.52 angstrom. A point to a plane joins the
/// point to the plane's marker centre, the mean of its atoms' 2D positions, (120, 110); the plane is z = 0 and the
/// point lies at z = 2, so the 3D distance is 2.00. A line to a line joins the two midpoints, and its anchor is the
/// midpoint of that mark.
#[test]
fn line_and_plane_pairs() -> TestResult {
    {
        let (application, _directory) = fresh()?;
        let id = carbons_at(
            &application,
            &[(100.0, 100.0), (140.0, 100.0), (120.0, 130.0)],
        )?;
        let line = add_object(&application, &id, geometry("line", on(&["a1", "a2"])))?;
        let distance = add_object(
            &application,
            &id,
            measure("distance", vec![placed("a3"), object_entry(&line)]),
        )?;
        let scene = render(&application, &id)?;
        // The anchor is the midpoint of (120, 130) and (120, 100): (120, 115).
        assert_fields(
            "a point to a line",
            entry_of(&scene, &distance)?,
            &json!({
                "shown": "2d",
                "text": "1.52 \u{00C5} (2D)",
                "anchor": {"x": 120.0, "y": 115.0},
                "marks": [line_mark(120.0, 130.0, 120.0, 100.0)],
            }),
        )?;
    }
    {
        let (application, _directory) = fresh()?;
        let id = carbons_at(
            &application,
            &[
                (100.0, 100.0),
                (140.0, 100.0),
                (120.0, 130.0),
                (200.0, 100.0),
            ],
        )?;
        set_xyz(
            &application,
            &id,
            &[
                ("a1", Some([0.0, 0.0, 0.0])),
                ("a2", Some([1.0, 0.0, 0.0])),
                ("a3", Some([0.0, 1.0, 0.0])),
                ("a4", Some([0.5, 0.25, 2.0])),
            ],
        )?;
        let plane = add_object(
            &application,
            &id,
            geometry("plane", on(&["a1", "a2", "a3"])),
        )?;
        let distance = add_object(
            &application,
            &id,
            measure("distance", vec![placed("a4"), object_entry(&plane)]),
        )?;
        let scene = render(&application, &id)?;
        // The connector runs from a4 (200, 100) to (120, 110), and its midpoint is (160, 105).
        assert_fields(
            "a point to a plane",
            entry_of(&scene, &distance)?,
            &json!({
                "shown": "3d",
                "text": "2.00 \u{00C5}",
                "anchor": {"x": 160.0, "y": 105.0},
                "marks": [line_mark(200.0, 100.0, 120.0, 110.0)],
            }),
        )?;
    }
    {
        let (application, _directory) = fresh()?;
        let id = carbons_at(
            &application,
            &[
                (100.0, 100.0),
                (140.0, 100.0),
                (200.0, 100.0),
                (200.0, 140.0),
            ],
        )?;
        let first = add_object(&application, &id, geometry("line", on(&["a1", "a2"])))?;
        let second = add_object(&application, &id, geometry("line", on(&["a3", "a4"])))?;
        let angle = add_object(
            &application,
            &id,
            measure("angle", vec![object_entry(&first), object_entry(&second)]),
        )?;
        let scene = render(&application, &id)?;
        // The midpoints are (120, 100) and (200, 120), and the lines are perpendicular: 90 degrees in 2D.
        assert_fields(
            "a line to a line",
            entry_of(&scene, &angle)?,
            &json!({
                "shown": "2d",
                "text": "90.0\u{00B0} (2D)",
                "anchor": {"x": 160.0, "y": 110.0},
                "marks": [line_mark(120.0, 100.0, 200.0, 120.0)],
            }),
        )?;
    }
    Ok(())
}

/// The label box follows the document's label font and size. The text "1.52 Å (2D)" centred on (115, 100) is 72.04
/// pt wide in sans-serif 12 pt. Its advance is 5.59 em: the digits and D that the shared table lists, 0.57 and 0.66
/// and 0.65 and 0.65 and 0.74, 3.27 em; and the measurement supplement for ".", two spaces, "Å", "(" and ")", 0.29
/// and 0.29 and 0.29 and 0.71 and 0.37 and 0.37, 2.32 em. That is 67.08 pt, with 0.96 pt of overhang and 4 pt of
/// padding, 72.04, so the box is x 78.98 (115 - 33.54 - 0.48 - 2), y 89.6 (100 - 10.4), 72.04 by 20.8. In serif
/// 20 pt the advance is 6.01 em (four digits at 0.65 and D at 0.82, 3.42 em; the supplement 0.33, 0.33, 0.8, 0.33,
/// 0.4 and 0.4, 2.59 em), 120.2 pt, with 4.4 pt of overhang and 4 pt of padding, 128.6 wide, so x 50.7
/// (115 - 60.1 - 2.2 - 2) and y 84 (100 - 16), 32 high. The SVG baseline is the anchor plus 0.3 em: 103.6 and 106.
#[test]
fn label_box_and_font_follow_settings() -> TestResult {
    for (font, size, box_want, baseline) in [
        ("sans-serif", 12.0, [78.98, 89.6, 72.04, 20.8], 103.6),
        ("serif", 20.0, [50.7, 84.0, 128.6, 32.0], 106.0),
    ] {
        let [box_x, box_y, box_width, box_height] = box_want;
        let (application, _directory) = fresh()?;
        let id = carbons_at(&application, &[(100.0, 100.0), (130.0, 100.0)])?;
        accepted(
            &application,
            &id,
            json!([{"op": "update_settings", "label_font": font, "label_size_pt": size}]),
        )?;
        let distance = add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
        let scene = render(&application, &id)?;
        let entry = entry_of(&scene, &distance)?;
        assert_fields(
            &format!("the label in {font} {size} pt"),
            entry,
            &json!({
                "text": "1.52 \u{00C5} (2D)",
                "anchor": {"x": 115.0, "y": 100.0},
                "box": {
                    "x": box_x,
                    "y": box_y,
                    "width": box_width,
                    "height": box_height,
                },
            }),
        )?;
        let svg = svg_text(&application, &id)?;
        let document = roxmltree::Document::parse(&svg)?;
        let labels: Vec<roxmltree::Node> = document
            .descendants()
            .filter(|node| {
                node.tag_name().name() == "text" && node.text() == Some("1.52 \u{00C5} (2D)")
            })
            .collect();
        let [label] = labels.as_slice() else {
            return Err(
                format!("one label with the measurement's text was expected in {svg}").into(),
            );
        };
        assert_eq!(label.attribute("font-family"), Some(font), "{svg}");
        assert_number(
            "the label size",
            number_attribute(*label, "font-size")?,
            size,
        );
        assert_number("the label x", number_attribute(*label, "x")?, 115.0);
        assert_number(
            "the label baseline",
            number_attribute(*label, "y")?,
            baseline,
        );
        assert_eq!(label.attribute("text-anchor"), Some("middle"), "{svg}");
        assert_eq!(label.attribute("font-weight"), Some("normal"), "{svg}");
        assert_eq!(label.attribute("font-style"), Some("normal"), "{svg}");
        assert_eq!(label.text(), Some("1.52 \u{00C5} (2D)"), "{svg}");
    }
    Ok(())
}

/// Checks the one dashed connector polyline and the label text `text` of an SVG with a single measurement: the
/// polyline through `points`, 0.8 pt wide with dashes of 3 and 2 pt, butt caps and round joins, in `paint`; and the
/// text element with that content, in `paint`. The label's position and font are checked by their own test.
fn assert_connector_and_label(svg: &str, points: &str, paint: &str, text: &str) -> TestResult {
    let document = roxmltree::Document::parse(svg)?;
    let dashed: Vec<roxmltree::Node> = document
        .descendants()
        .filter(|node| {
            node.tag_name().name() == "polyline" && node.attribute("stroke-dasharray").is_some()
        })
        .collect();
    let [connector] = dashed.as_slice() else {
        return Err(format!("one dashed polyline was expected in {svg}").into());
    };
    assert_eq!(connector.attribute("points"), Some(points), "{svg}");
    assert_eq!(
        connector.attribute("stroke-dasharray"),
        Some("3 2"),
        "{svg}"
    );
    assert_eq!(connector.attribute("stroke"), Some(paint), "{svg}");
    assert_eq!(connector.attribute("fill"), Some("none"), "{svg}");
    assert_eq!(connector.attribute("stroke-width"), Some("0.8"), "{svg}");
    assert_eq!(connector.attribute("stroke-linecap"), Some("butt"), "{svg}");
    assert_eq!(
        connector.attribute("stroke-linejoin"),
        Some("round"),
        "{svg}"
    );
    let labels: Vec<roxmltree::Node> = document
        .descendants()
        .filter(|node| node.tag_name().name() == "text" && node.text() == Some(text))
        .collect();
    let [label] = labels.as_slice() else {
        return Err(format!("one label with the text {text} was expected in {svg}").into());
    };
    assert_eq!(label.attribute("fill"), Some(paint), "{svg}");
    Ok(())
}

/// The connector and label of a measurement with no colour are drawn in #000000, and with a colour in that colour, on
/// both the line and the text. The connector is 0.8 pt wide with dashes of 3 and 2 pt whatever the line width, and
/// an angle's connector is one polyline through its three points.
#[test]
fn svg_markup_and_colour() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = carbons_at(&application, &[(100.0, 100.0), (130.0, 100.0)])?;
    add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
    let svg = svg_text(&application, &id)?;
    assert_connector_and_label(&svg, "100,100 130,100", "#000000", "1.52 \u{00C5} (2D)")?;

    let (application, _directory) = fresh()?;
    let id = carbons_at(&application, &[(100.0, 100.0), (130.0, 100.0)])?;
    add_object(
        &application,
        &id,
        with(
            measure("distance", on(&["a1", "a2"])),
            "color",
            json!("#0000FF"),
        ),
    )?;
    let svg = svg_text(&application, &id)?;
    assert_connector_and_label(&svg, "100,100 130,100", "#0000FF", "1.52 \u{00C5} (2D)")?;

    let (application, _directory) = fresh()?;
    let id = carbons_at(&application, &[(100.0, 100.0), (130.0, 100.0)])?;
    accepted(
        &application,
        &id,
        json!([{"op": "update_settings", "line_width_pt": 2.0}]),
    )?;
    add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
    let svg = svg_text(&application, &id)?;
    assert_connector_and_label(&svg, "100,100 130,100", "#000000", "1.52 \u{00C5} (2D)")?;

    let (application, _directory) = fresh()?;
    let id = carbons_at(
        &application,
        &[(100.0, 100.0), (130.0, 100.0), (130.0, 130.0)],
    )?;
    add_object(&application, &id, measure("angle", on(&["a1", "a2", "a3"])))?;
    let svg = svg_text(&application, &id)?;
    assert_connector_and_label(
        &svg,
        "100,100 130,100 130,130",
        "#000000",
        "90.0\u{00B0} (2D)",
    )?;
    Ok(())
}

/// Two views of the box. The label defines the right edge: with the offset dx 300 its anchor is (415, 100), its box
/// is x 378.98 to 451.02 (415 +- 36.02, the 72.04 pt box of "1.52 Å (2D)"), so the view box right edge is 451.02 with
/// no 4 pt margin. A connector cannot define a
/// whole-drawing edge, since the atoms it joins reach further than its 0.4 pt grow, so the second view is the
/// selection of the measurement alone. There its ink is the connector from 100 to 400 pt grown by 0.4 pt, and the
/// label, "15.23 Å (2D)", a box of x 210.08 to 289.92 (250 +- 39.92: 6.24 em = 3.92 + 2.32, 74.88 pt, plus 0.96 and 4)
/// and y 89.6 to 110.4 that lies inside the connector's span. The
/// region's view box is therefore x 99.6 to 400.4 and y 89.6 to 110.4, and it fails if the grow or the label box
/// leaves the view box.
#[test]
fn view_box_holds_connector_and_label() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = bonded_pair(&application)?;
    add_object(
        &application,
        &id,
        with_offset(measure("distance", on(&["a1", "a2"])), 300.0, 0.0),
    )?;
    let [x, y, width, height] = view_box_of(&svg_text(&application, &id)?)?;
    assert_number("the view box right edge", x + width, 451.02);
    assert_number("the view box top edge", y, 89.6);
    assert_number("the view box bottom edge", y + height, 110.4);
    assert!(
        x <= 99.6 + TOLERANCE,
        "the view box left edge {x} does not hold the connector's ink from 99.6"
    );

    let (application, _directory) = fresh()?;
    let id = carbons_at(&application, &[(100.0, 100.0), (400.0, 100.0)])?;
    let distance = add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
    let region = json!({"kind": "selection", "selection": {"objects": [distance]}});
    let (reply, _) = export_of(&application, &id, "svg", Some(region))?;
    check_exported(&reply)?;
    assert_box(
        "the region view box of the measurement",
        view_box_of(content_of(&reply)?)?,
        [99.6, 89.6, 300.8, 20.8],
    );
    Ok(())
}

/// Scene order [instance, graphic] gains the measurement at index 1, so the paint list is [instance, measurement,
/// graphic]. Its entry has exactly the documented keys, and the atoms, bonds, the other document fields and the
/// instances of the layout are the same before and after the measurement is added.
#[test]
fn paint_order_and_chemistry() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = carbons_at(&application, &[(100.0, 100.0), (130.0, 100.0)])?;
    accepted(
        &application,
        &id,
        json!([line_command((0.0, 50.0), (20.0, 50.0))]),
    )?;
    let before = render(&application, &id)?;
    let document_before = chemistry(&snapshot(&application, &id)?);
    let measurement = add_object(
        &application,
        &id,
        at_index(measure("distance", on(&["a1", "a2"])), 1),
    )?;
    let after = render(&application, &id)?;
    assert_eq!(
        kinds_of(&after)?,
        ["instance", "measurement", "graphic"],
        "the paint order"
    );
    let entry = entry_of(&after, &measurement)?;
    let keys: BTreeSet<&str> = entry
        .as_object()
        .ok_or("the measurement entry is not an object")?
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        ENTRY_KEYS.into_iter().collect::<BTreeSet<&str>>(),
        "the entry keys: {entry}"
    );
    assert_eq!(
        chemistry(&snapshot(&application, &id)?),
        document_before,
        "the atoms, bonds and other document fields are unchanged"
    );
    assert_eq!(
        before["result"]["layout"]["instances"], after["result"]["layout"]["instances"],
        "the instances of the layout are unchanged"
    );
    Ok(())
}

/// A unit belongs to the cell its ink overlaps most, and a unit whose ink crosses the printable area (20 to 180 pt)
/// is crossing. A member's label box, x 63.98 to 136.02 around (100, 100), lies inside cell 0. A crossing label box,
/// x 118.98 to 191.02 around (155, 100), reaches past 180 but stays in cell 0. An offset of (1000, 0) puts the anchor at
/// Atoms beyond both cells (x 1000 and 1030) give a connector and label box that overlap no cell, so the measurement
/// is off_grid and its PDF export names it in pdf_off_grid. A measurement to a point at distance on two coincident
/// atoms has no 2D point, so it has no entry and no unit at all.
#[test]
fn page_units() -> TestResult {
    {
        let (application, _directory) = fresh()?;
        let id = paged_carbons(&application, &[(85.0, 100.0), (115.0, 100.0)], 2)?;
        let measurement = add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
        let scene = render(&application, &id)?;
        let pages = &scene["result"]["pages"];
        let [first, second] = cells_of(pages)? else {
            return Err("the grid of two columns has no two cells".into());
        };
        assert!(
            lists_unit(&first["members"], &measurement),
            "the measurement inside the printable area is a member of cell 0: {pages}"
        );
        assert!(
            !lists_unit(&second["members"], &measurement)
                && !lists_unit(&second["crossing"], &measurement),
            "cell 1 lists no unit of the measurement: {pages}"
        );
        assert_eq!(
            listed_count(pages, &measurement)?,
            1,
            "the measurement is listed exactly once: {pages}"
        );
    }
    {
        let (application, _directory) = fresh()?;
        let id = paged_carbons(&application, &[(140.0, 100.0), (170.0, 100.0)], 2)?;
        let measurement = add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
        let scene = render(&application, &id)?;
        let pages = &scene["result"]["pages"];
        let [first, _] = cells_of(pages)? else {
            return Err("the grid of two columns has no two cells".into());
        };
        assert!(
            lists_unit(&first["crossing"], &measurement),
            "a label that reaches past the printable edge is crossing in cell 0: {pages}"
        );
        assert!(
            !lists_unit(&first["members"], &measurement),
            "a crossing measurement is not a member: {pages}"
        );
        assert_eq!(
            listed_count(pages, &measurement)?,
            1,
            "the crossing measurement is listed exactly once: {pages}"
        );
    }
    {
        let (application, _directory) = fresh()?;
        // The atoms and their connector lie beyond both cells (x 1000 to 1030), so the unit's ink, the connector and
        // the label box from 978.98 to 1051.02, overlaps no cell: it is off_grid, and the PDF names it in pdf_off_grid.
        let id = paged_carbons(&application, &[(1000.0, 100.0), (1030.0, 100.0)], 2)?;
        let measurement = add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
        let scene = render(&application, &id)?;
        let pages = &scene["result"]["pages"];
        assert!(
            lists_unit(&pages["off_grid"], &measurement),
            "a measurement beyond every cell is off_grid: {pages}"
        );
        assert_eq!(
            listed_count(pages, &measurement)?,
            1,
            "the off_grid measurement is listed exactly once: {pages}"
        );
        let (exported, _) = export_of(&application, &id, "pdf", None)?;
        check_exported(&exported)?;
        let losses = exported["loss_report"]
            .as_array()
            .ok_or("the PDF export has no loss_report")?;
        let off_grid_loss = losses
            .iter()
            .find(|loss| loss["feature"] == "pdf_off_grid")
            .ok_or("the PDF reports no pdf_off_grid loss")?;
        assert!(
            text_of(off_grid_loss, "source_path")?.contains(measurement.as_str()),
            "the pdf_off_grid loss names the off_grid measurement: {off_grid_loss}"
        );
    }
    {
        let (application, _directory) = fresh()?;
        let id = paged_carbons(
            &application,
            &[(100.0, 100.0), (100.0, 100.0), (150.0, 150.0)],
            1,
        )?;
        let point = add_object(
            &application,
            &id,
            valued_geometry("point_at_distance", on(&["a1", "a2"]), 1.0),
        )?;
        let measurement = add_object(
            &application,
            &id,
            measure("distance", vec![placed("a3"), object_entry(&point)]),
        )?;
        let scene = render(&application, &id)?;
        assert!(
            measurement_entries(&scene)?.is_empty(),
            "a measurement with no 2D point has no layout entry: {scene}"
        );
        assert_eq!(
            listed_count(&scene["result"]["pages"], &measurement)?,
            0,
            "a measurement with no 2D point is in no page list"
        );
        let (exported, _) = export_of(&application, &id, "pdf", None)?;
        check_exported(&exported)?;
        assert!(
            !loss_features(&exported)?
                .iter()
                .any(|feature| feature == "pdf_off_grid"),
            "no pdf_off_grid loss for a measurement with no unit: {exported}"
        );
    }
    Ok(())
}

/// A selection of the measurement alone exports its ink box, rounded outward to the hundredth: x 99.6 to 400.4 and
/// y 89.6 to 110.4, so the SVG view box is 300.8 by 20.8. At 96 dpi the PNG is ceil(300.8 x 96 / 72) = 402 pixels
/// wide and ceil(20.8 x 96 / 72) = 28 high, and the PDF is one page. A page region counts the measurement too: cell
/// 0 holds it with its label, and without it the page draws no label.
#[test]
fn export_regions() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = carbons_at(&application, &[(100.0, 100.0), (400.0, 100.0)])?;
    let distance = add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
    let region = json!({"kind": "selection", "selection": {"objects": [distance]}});
    let (svg, _) = export_of(&application, &id, "svg", Some(region.clone()))?;
    check_exported(&svg)?;
    assert_box(
        "the SVG region of the measurement",
        view_box_of(content_of(&svg)?)?,
        [99.6, 89.6, 300.8, 20.8],
    );
    let (png, _) = export_of(&application, &id, "png", Some(region.clone()))?;
    assert_eq!(
        png_size(&drawn_bytes(&png, "png")?)?,
        (402, 28),
        "the PNG of the region"
    );
    let (pdf, _) = export_of(&application, &id, "pdf", Some(region))?;
    check_exported(&pdf)?;
    assert!(
        content_bytes(&pdf)?.starts_with(b"%PDF"),
        "the region's PDF is a PDF file"
    );

    let (application, _directory) = fresh()?;
    let bare = paged_carbons(&application, &[(85.0, 100.0), (115.0, 100.0)], 1)?;
    let (plain, _) = export_of(
        &application,
        &bare,
        "svg",
        Some(json!({"kind": "page", "index": 0})),
    )?;
    check_exported(&plain)?;
    assert!(
        !content_of(&plain)?.contains("1.52 \u{00C5} (2D)"),
        "a page without the measurement draws no label: {plain}"
    );
    add_object(&application, &bare, measure("distance", on(&["a1", "a2"])))?;
    let (paged, _) = export_of(
        &application,
        &bare,
        "svg",
        Some(json!({"kind": "page", "index": 0})),
    )?;
    check_exported(&paged)?;
    assert!(
        content_of(&paged)?.contains("1.52 \u{00C5} (2D)"),
        "the page region of cell 0 draws the measurement's label: {paged}"
    );
    Ok(())
}

/// A measurement changes the drawing but not the model ids, the losses or the not_laid_out list. render.scene and
/// the SVG, PNG and PDF exports report their own models, and each export's loss report equals that of the same
/// document without the measurement. The Å and ° of the label are no raster loss, and no not_laid_out entry names a
/// measurement.
#[test]
fn models_losses_not_laid_out() -> TestResult {
    let (application, _directory) = fresh()?;
    let bare = carbons_at(&application, &[(100.0, 100.0), (130.0, 100.0)])?;
    let with = carbons_at(&application, &[(100.0, 100.0), (130.0, 100.0)])?;
    add_object(&application, &with, measure("distance", on(&["a1", "a2"])))?;
    let scene_bare = render(&application, &bare)?;
    let scene_with = render(&application, &with)?;
    assert_eq!(scene_with["model_id"], SCENE_MODEL, "render.scene model_id");
    assert_eq!(
        scene_with["result"]["model"], SCENE_MODEL,
        "render.scene result.model"
    );
    assert_eq!(
        scene_with["result"]["font_table"], scene_bare["result"]["font_table"],
        "the font table is unchanged"
    );
    assert_eq!(
        scene_with["result"]["not_laid_out"], scene_bare["result"]["not_laid_out"],
        "the not_laid_out list is unchanged"
    );
    let not_laid_out = scene_with["result"]["not_laid_out"]
        .as_array()
        .ok_or("not_laid_out is not a list")?;
    assert!(
        not_laid_out
            .iter()
            .all(|entry| !entry.to_string().contains("measurement")),
        "no not_laid_out entry names a measurement: {not_laid_out:?}"
    );
    for (format, model) in [("svg", SVG_MODEL), ("png", PNG_MODEL), ("pdf", PDF_MODEL)] {
        let (drawn, _) = export_of(&application, &with, format, None)?;
        let (plain, _) = export_of(&application, &bare, format, None)?;
        check_exported(&drawn)?;
        check_exported(&plain)?;
        assert_eq!(drawn["model_id"], model, "the {format} export model_id");
        assert_eq!(
            drawn["loss_report"], plain["loss_report"],
            "the {format} losses are those of the document without the measurement"
        );
    }
    let (png, _) = export_of(&application, &with, "png", None)?;
    let features = loss_features(&png)?;
    for feature in ["raster_glyph_missing", "raster_font_substituted"] {
        assert!(
            !features.iter().any(|found| found == feature),
            "the angstrom and degree signs draw without {feature}: {png}"
        );
    }
    Ok(())
}

/// The PNG of a measurement follows its SVG: the picture is ceil(view box x 96 / 72) pixels, and the PDF follows
/// too. The label box of "1.52 Å (2D)" in sans-serif 12 pt, x 78.98 to 151.02 and y 89.6 to 110.4, is the whole view
/// box, since the atoms lie inside it: 72.04 by 20.8, which is 97 by 28 pixels (72.05 x 96 / 72 = 96.07). A longer label (the offset dx 300)
/// widens the view box and so the PNG, and both pictures differ from those of the document without the measurement.
#[test]
fn png_and_pdf_follow_svg() -> TestResult {
    let (application, _directory) = fresh()?;
    let plain = bonded_pair(&application)?;
    let drawn = bonded_pair(&application)?;
    add_object(&application, &drawn, measure("distance", on(&["a1", "a2"])))?;
    let (svg, _) = export_of(&application, &drawn, "svg", None)?;
    check_exported(&svg)?;
    assert_box(
        "the view box of the drawn measurement",
        view_box_of(content_of(&svg)?)?,
        // 72.04 wide; the view box rounds outward to the hundredth, and the float sum 151.02 reads a hair
        // above, so the right edge is 151.03 and the width 72.05.
        [78.98, 89.6, 72.05, 20.8],
    );
    let (png, _) = export_of(&application, &drawn, "png", None)?;
    assert_eq!(
        png_size(&drawn_bytes(&png, "png")?)?,
        (97, 28),
        "the PNG is ceil(72.04 x 96 / 72) by ceil(20.8 x 96 / 72) pixels"
    );

    for format in ["png", "pdf"] {
        let (with, _) = export_of(&application, &drawn, format, None)?;
        let (without, _) = export_of(&application, &plain, format, None)?;
        assert_ne!(
            drawn_bytes(&with, format)?,
            drawn_bytes(&without, format)?,
            "the {format} export draws the measurement"
        );
    }

    let wide = bonded_pair(&application)?;
    add_object(
        &application,
        &wide,
        with_offset(measure("distance", on(&["a1", "a2"])), 300.0, 0.0),
    )?;
    let (wide_svg, _) = export_of(&application, &wide, "svg", None)?;
    check_exported(&wide_svg)?;
    let [_, _, wide_width, wide_height] = view_box_of(content_of(&wide_svg)?)?;
    let (wide_png, _) = export_of(&application, &wide, "png", None)?;
    let (pixels_wide, pixels_high) = png_size(&drawn_bytes(&wide_png, "png")?)?;
    assert_number(
        "the PNG width follows the wider view box",
        f64::from(pixels_wide),
        (wide_width * 96.0 / 72.0).ceil(),
    );
    assert_number(
        "the PNG height follows the view box",
        f64::from(pixels_high),
        (wide_height * 96.0 / 72.0).ceil(),
    );
    Ok(())
}

/// One golden pair for each drawing. The 3D document has a plane on a1 to a3 and a distance, a distance to the
/// plane, an angle and a dihedral, all with coordinates stored. The 2D document has a dihedral that loses its
/// coordinates (n/a), a 2D distance and a 2D angle. Each pair is an SVG and the layout of its measurements in paint
/// order. A blessing run writes the four files and then fails by design.
#[test]
fn goldens_match() -> TestResult {
    let (application, _directory) = fresh()?;
    let id = carbons_at(
        &application,
        &[
            (100.0, 100.0),
            (130.0, 100.0),
            (120.0, 130.0),
            (160.0, 130.0),
        ],
    )?;
    set_xyz(
        &application,
        &id,
        &[
            ("a1", Some([1.5, -2.25, 0.125])),
            ("a2", Some([0.5, 0.25, -0.75])),
            ("a3", Some([-7.0, 4.0, 0.0])),
            ("a4", Some([2.0, 3.0, 1.0])),
        ],
    )?;
    let plane = add_object(
        &application,
        &id,
        geometry("plane", on(&["a1", "a2", "a3"])),
    )?;
    add_object(&application, &id, measure("distance", on(&["a1", "a2"])))?;
    add_object(
        &application,
        &id,
        measure("distance", vec![placed("a4"), object_entry(&plane)]),
    )?;
    add_object(&application, &id, measure("angle", on(&["a1", "a2", "a3"])))?;
    add_object(
        &application,
        &id,
        measure("dihedral", on(&["a1", "a2", "a3", "a4"])),
    )?;
    let (drawing_3d, _) = export_of(&application, &id, "svg", None)?;
    check_exported(&drawing_3d)?;
    let layout_3d = golden_layout(&render(&application, &id)?)?;

    let id = carbons_at(
        &application,
        &[
            (100.0, 100.0),
            (130.0, 100.0),
            (120.0, 130.0),
            (160.0, 130.0),
        ],
    )?;
    set_xyz(
        &application,
        &id,
        &[
            ("a1", Some([1.5, -2.25, 0.125])),
            ("a2", Some([0.5, 0.25, -0.75])),
            ("a3", Some([-7.0, 4.0, 0.0])),
            ("a4", Some([2.0, 3.0, 1.0])),
        ],
    )?;
    add_object(
        &application,
        &id,
        measure("dihedral", on(&["a1", "a2", "a3", "a4"])),
    )?;
    set_xyz(&application, &id, &chain_entries(None))?;
    add_object(&application, &id, measure("distance", on(&["a1", "a3"])))?;
    add_object(&application, &id, measure("angle", on(&["a1", "a2", "a3"])))?;
    let (drawing_2d, _) = export_of(&application, &id, "svg", None)?;
    check_exported(&drawing_2d)?;
    let layout_2d = golden_layout(&render(&application, &id)?)?;

    check_goldens(&[
        (
            "measurement-marks-3d.svg",
            content_of(&drawing_3d)?.to_owned(),
        ),
        ("measurement-marks-3d-layout.json", layout_3d),
        (
            "measurement-marks-2d.svg",
            content_of(&drawing_2d)?.to_owned(),
        ),
        ("measurement-marks-2d-layout.json", layout_2d),
    ])
}
