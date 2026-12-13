//! Geometry scene objects over the operation boundary (P37 S2a1): `add_geometry` and `update_geometry`
//! with their refusals, the stored records, the reference rules of deletion, undo, redo and replay, the
//! edits that skip geometry, the scene clipboard, page duplicate, save as copy, the exports and render
//! that geometry leaves unchanged, and the catalog rows. Each check compares whole records or exact
//! values, so a dropped guard or a changed record fails where it happens. The wire helpers are in
//! `support/image_wire.rs`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

#[path = "support/image_wire.rs"]
mod image_wire;

use image_wire::{
    App, PNG_SIGNATURE, TestResult, app, assert_point, call, content_bytes, content_of, create,
    history, id_of, line_command, point_of, revision_of, snapshot, transact,
};

/// The coordinates that the tests store. They are exact binary fractions, so a stored value reads back
/// unchanged.
const A1: [f64; 3] = [1.5, -2.25, 0.125];
const A2: [f64; 3] = [0.5, 0.25, -0.75];
const A3: [f64; 3] = [-7.0, 4.0, 0.0];

/// The refusal reasons of the geometry commands, and of a deletion that a basis still needs.
const INVALID: &str = "geometry_invalid";
const NEEDS_3D: &str = "geometry_needs_3d";
const MIXED_INSTANCES: &str = "geometry_mixed_instances";
const IN_USE: &str = "reference_in_use";
const KIND_MISMATCH: &str = "object_kind_mismatch";

/// One refusal row: its name, the commands that it sends, the reason it must give and the command index
/// it must name.
type Row = (&'static str, Value, &'static str, u64);

/// The base document of most tests, with the IDs of the objects that it holds.
struct Base {
    id: String,
    graphic: String,
    centroid: String,
    line: String,
    fraction: String,
    plane: String,
    normal: String,
}

/// A basis entry that names atom `atom` of scene instance `instance`.
fn placed(instance: &str, atom: &str) -> Value {
    json!({"instance": instance, "atom": atom})
}

/// A basis entry that names the geometry object `object`, an ID or a `$N` reference.
fn object_entry(object: &str) -> Value {
    json!({"object": object})
}

/// The basis of the atoms `atoms` of instance s1, in order.
fn on_atoms<S: AsRef<str>>(atoms: &[S]) -> Value {
    Value::Array(
        atoms
            .iter()
            .map(|atom| placed("s1", atom.as_ref()))
            .collect(),
    )
}

/// The names a1 to a{count}.
fn numbered_atoms(count: usize) -> Vec<String> {
    (1..=count).map(|number| format!("a{number}")).collect()
}

/// The `add_geometry` command for an object of kind `kind` on `basis`.
fn geometry(kind: &str, basis: Value) -> Value {
    json!({"op": "add_geometry", "geometry": kind, "basis": basis})
}

/// `command` with `key` set to `value`.
fn with(mut command: Value, key: &str, value: Value) -> Value {
    command[key] = value;
    command
}

/// `count` carbons 30 pt apart on the x axis, each bonded to the one before. The atoms are a1 to
/// a{count} and the bonds b1 to b{count - 1}, all in the only placement s1.
fn chain(count: usize) -> Value {
    let commands: Vec<Value> = (0..count)
        .map(|index| {
            let mut command =
                json!({"op": "add_atom", "element": "C", "position": {"x": 30 * index, "y": 0}});
            if index > 0 {
                let previous = index - 1;
                command["bond_to"] = json!({"atom": format!("${previous}"), "order": "single"});
            }
            command
        })
        .collect();
    Value::Array(commands)
}

/// `count` point_at_fraction objects of value 0.5 in one transaction. The first rests on a1 and a2, and
/// each later one on the object before it and on a2, so object k has depth k + 1.
fn fraction_chain(count: usize) -> Value {
    let commands: Vec<Value> = (0..count)
        .map(|index| {
            let first = if index == 0 {
                placed("s1", "a1")
            } else {
                object_entry(&format!("${}", index - 1))
            };
            with(
                geometry("point_at_fraction", json!([first, placed("s1", "a2")])),
                "value",
                json!(0.5),
            )
        })
        .collect();
    Value::Array(commands)
}

/// The page setup of `columns` 200 pt cells in one row, with 20 pt margins.
fn page_grid(columns: u64) -> Value {
    json!({"op": "set_page_setup", "page_setup": {
        "preset": "custom",
        "size_pt": {"width": 200.0, "height": 200.0},
        "margins_pt": {"top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0},
        "origin_pt": {"x": 0.0, "y": 0.0},
        "columns": columns,
        "rows": 1
    }})
}

/// Three carbons in cell 0 of a 200 pt page: a1 and a2 bonded, and a3 alone.
fn cell_molecule() -> Value {
    json!([
        {"op": "add_atom", "element": "C", "position": {"x": 60, "y": 60}},
        {"op": "add_atom", "element": "C", "position": {"x": 86, "y": 75},
            "bond_to": {"atom": "a1", "order": "single"}},
        {"op": "add_atom", "element": "C", "position": {"x": 60, "y": 110}},
    ])
}

/// The `set_atom_coordinates_3d` command that stores `atoms` in `instance`. A `None` clears that atom.
fn set_command(instance: &str, atoms: &[(&str, Option<[f64; 3]>)]) -> Value {
    let entries: Vec<Value> = atoms
        .iter()
        .map(|(atom, xyz)| {
            let xyz = xyz.map(|[x, y, z]| json!({"x": x, "y": y, "z": z}));
            json!({"atom": atom, "xyz": xyz})
        })
        .collect();
    json!({"op": "set_atom_coordinates_3d", "instance": instance, "atoms": entries})
}

/// Sends `commands` to document `id` as one transaction, which must be accepted, and returns its reply.
fn accepted(application: &App, id: &str, commands: Value) -> TestResult<Value> {
    let reply = transact(application, id, commands)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply)
}

/// Stores `atoms` of `instance` in one transaction, which must be accepted.
fn set_xyz(
    application: &App,
    id: &str,
    instance: &str,
    atoms: &[(&str, Option<[f64; 3]>)],
) -> TestResult<Value> {
    accepted(application, id, json!([set_command(instance, atoms)]))
}

/// A new document whose only placement holds `chain(count)`.
fn chain_document(application: &App, count: usize) -> TestResult<String> {
    let id = create(application)?;
    accepted(application, &id, chain(count))?;
    Ok(id)
}

/// The document with its revision, and the session's undo, redo and unsaved counts: what a refused or
/// unchanged edit must leave alone.
fn state(view: &Value) -> Value {
    json!({
        "document": view["document"],
        "undo_depth": view["session"]["undo_depth"],
        "redo_depth": view["session"]["redo_depth"],
        "unsaved_changes": view["session"]["unsaved_changes"],
    })
}

/// The document without its revision, to compare content across undo and redo, which advance the
/// revision.
fn content(view: &Value) -> Value {
    let mut document = view["document"].clone();
    if let Some(map) = document.as_object_mut() {
        map.remove("revision");
    }
    document
}

/// Asserts that `reply` refused its request as an invalid command with `reason`, naming `command_index`
/// when one is given, and that it returned no result. `label` says which case failed.
fn assert_refused(reply: &Value, label: &str, reason: &str, command_index: Option<u64>) {
    assert_eq!(reply["outcome"], "error", "{label}: {reply}");
    assert_eq!(reply["result"], Value::Null, "{label}: {reply}");
    let diagnostic = &reply["diagnostics"][0];
    assert_eq!(diagnostic["code"], "invalid_command", "{label}: {reply}");
    assert_eq!(diagnostic["details"]["reason"], reason, "{label}: {reply}");
    assert_eq!(
        diagnostic["details"]["command_index"].as_u64(),
        command_index,
        "{label}: {reply}"
    );
}

/// The scene objects of a document view.
fn scene_objects(view: &Value) -> TestResult<&[Value]> {
    match view["document"]["scene"]["objects"].as_array() {
        Some(objects) => Ok(objects.as_slice()),
        None => Err(format!("the view lists no scene objects: {view}").into()),
    }
}

/// The IDs of the scene objects of `view` that `matches`, in scene order.
fn ids_where(view: &Value, matches: impl Fn(&Value) -> bool) -> TestResult<Vec<String>> {
    scene_objects(view)?
        .iter()
        .filter(|object| matches(object))
        .map(id_of)
        .collect()
}

/// The ID of the one scene object of `view` that `matches`.
fn only_id(view: &Value, what: &str, matches: impl Fn(&Value) -> bool) -> TestResult<String> {
    let ids = ids_where(view, matches)?;
    match ids.as_slice() {
        [single] => Ok(single.clone()),
        other => Err(format!("expected one {what}, found {}", other.len()).into()),
    }
}

/// The ID of the one scene object of kind `kind`.
fn kind_id(view: &Value, kind: &str) -> TestResult<String> {
    only_id(view, kind, |object| object["kind"] == kind)
}

/// The ID of the one geometry object of geometry kind `geometry`.
fn geometry_id(view: &Value, geometry: &str) -> TestResult<String> {
    only_id(view, geometry, |object| {
        object["kind"] == "geometry" && object["geometry"] == geometry
    })
}

/// The IDs of every geometry object of `view`, in scene order.
fn geometry_ids(view: &Value) -> TestResult<Vec<String>> {
    ids_where(view, |object| object["kind"] == "geometry")
}

/// Every geometry record of `view`, in scene order.
fn geometry_records(view: &Value) -> TestResult<Vec<Value>> {
    Ok(scene_objects(view)?
        .iter()
        .filter(|object| object["kind"] == "geometry")
        .cloned()
        .collect())
}

/// The geometry records of `after` whose IDs `before` does not hold.
fn new_geometry(before: &Value, after: &Value) -> TestResult<Vec<Value>> {
    let old = geometry_ids(before)?;
    let mut fresh = Vec::new();
    for record in geometry_records(after)? {
        if !old.contains(&id_of(&record)?) {
            fresh.push(record);
        }
    }
    Ok(fresh)
}

/// The stored record of the scene object `id` in `view`.
fn record_of(view: &Value, id: &str) -> TestResult<Value> {
    scene_objects(view)?
        .iter()
        .find(|object| object["id"] == id)
        .cloned()
        .ok_or_else(|| format!("no scene object {id} in the view").into())
}

/// The IDs of the atoms of `view`, in view order.
fn atom_ids(view: &Value) -> TestResult<Vec<String>> {
    let atoms = view["document"]["atoms"]
        .as_array()
        .ok_or("the view lists no atoms")?;
    atoms.iter().map(id_of).collect()
}

/// The IDs in `after` that `before` does not hold, in `after` order.
fn new_ids(before: &[String], after: &[String]) -> Vec<String> {
    after
        .iter()
        .filter(|id| !before.contains(id))
        .cloned()
        .collect()
}

/// The text in field `key` of `object`.
fn text_of(object: &Value, key: &str) -> TestResult<String> {
    let text = object[key]
        .as_str()
        .ok_or_else(|| format!("{object} has no text for {key}"))?;
    Ok(text.to_owned())
}

/// The number in field `key` of `object`.
fn number_of(object: &Value, key: &str) -> TestResult<f64> {
    object[key]
        .as_f64()
        .ok_or_else(|| format!("{object} has no number for {key}"))
        .map_err(Into::into)
}

/// The x and y in pt of each placed atom of instance `instance`, by atom ID.
fn positions_of(view: &Value, instance: &str) -> TestResult<BTreeMap<String, (f64, f64)>> {
    let instances = view["document"]["scene"]["instances"]
        .as_array()
        .ok_or("the view lists no instances")?;
    let mut positions = BTreeMap::new();
    for entry in instances {
        if entry["id"] != instance {
            continue;
        }
        let placements = entry["positions"]
            .as_array()
            .ok_or("an instance lists no positions")?;
        for placement in placements {
            let atom = text_of(placement, "atom")?;
            let point = (number_of(placement, "x")?, number_of(placement, "y")?);
            positions.insert(atom, point);
        }
    }
    Ok(positions)
}

/// The points of a graphic record, in pt.
fn points_of(record: &Value) -> TestResult<Vec<(f64, f64)>> {
    let points = record["points"]
        .as_array()
        .ok_or("a graphic record lists no points")?;
    points.iter().map(point_of).collect()
}

/// The distance of a point from the origin.
fn length((x, y): (f64, f64)) -> f64 {
    x.hypot(y)
}

/// The children of group `group` in `view`, in order.
fn children_of(view: &Value, group: &str) -> TestResult<Vec<String>> {
    let record = record_of(view, group)?;
    let children = record["children"]
        .as_array()
        .ok_or("a group record lists no children")?;
    let mut ids = Vec::new();
    for child in children {
        let id = child
            .as_str()
            .ok_or_else(|| format!("a child is not an id: {child}"))?;
        ids.push(id.to_owned());
    }
    Ok(ids)
}

/// Sends `parameters` for `operation` under the fixed request ID `request_id`, as its JSON reply. A
/// second send with the same ID is a replay.
fn send_as(
    application: &App,
    request_id: &str,
    operation: &str,
    parameters: Value,
) -> TestResult<Value> {
    let request = json!({
        "contract": 1,
        "request_id": request_id,
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    Ok(serde_json::to_value(
        application.execute(request.to_string().as_bytes()),
    )?)
}

/// The base document of most tests: 66 carbons a1 to a66 in s1, with stored coordinates on a1 to a3; a
/// copy s2 of s1 moved by (100, 40) pt that carries the same coordinates; a line graphic; and one
/// geometry object of each kind: a centroid of a1 and a2, a line of a1 and a2, a point_at_fraction of a1
/// and a2, a plane of a1 to a3, and a normal of a4 and that plane.
fn base_document(application: &App) -> TestResult<Base> {
    let id = chain_document(application, 66)?;
    set_xyz(
        application,
        &id,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2)), ("a3", Some(A3))],
    )?;
    accepted(
        application,
        &id,
        json!([{"op": "add_instance", "source": "s1", "offset": {"x": 100, "y": 40}}]),
    )?;
    accepted(
        application,
        &id,
        json!([line_command((0.0, 50.0), (20.0, 50.0))]),
    )?;
    accepted(
        application,
        &id,
        json!([
            geometry("centroid", on_atoms(&["a1", "a2"])),
            geometry("line", on_atoms(&["a1", "a2"])),
            with(
                geometry("point_at_fraction", on_atoms(&["a1", "a2"])),
                "value",
                json!(0.5),
            ),
            geometry("plane", on_atoms(&["a1", "a2", "a3"])),
            geometry("normal", json!([placed("s1", "a4"), object_entry("$3")])),
        ]),
    )?;
    let view = snapshot(application, &id)?;
    Ok(Base {
        graphic: kind_id(&view, "graphic")?,
        centroid: geometry_id(&view, "centroid")?,
        line: geometry_id(&view, "line")?,
        fraction: geometry_id(&view, "point_at_fraction")?,
        plane: geometry_id(&view, "plane")?,
        normal: geometry_id(&view, "normal")?,
        id,
    })
}

/// The refusal rows of the geometry add command against the base document. Each row leaves the
/// document as it was.
fn refusal_rows(base: &Base) -> Vec<Row> {
    let names = numbered_atoms(65);
    vec![
        (
            "a centroid with one basis entry",
            json!([geometry("centroid", on_atoms(&["a1"]))]),
            INVALID,
            0,
        ),
        (
            "a centroid with 65 placements",
            json!([geometry("centroid", on_atoms(names.as_slice()))]),
            INVALID,
            0,
        ),
        (
            "a plane with two basis entries",
            json!([geometry("plane", on_atoms(&["a1", "a2"]))]),
            INVALID,
            0,
        ),
        (
            "a point_at_fraction with three basis entries",
            json!([with(
                geometry("point_at_fraction", on_atoms(&["a1", "a2", "a3"])),
                "value",
                json!(0.5),
            )]),
            INVALID,
            0,
        ),
        (
            "a normal with three basis entries",
            json!([geometry(
                "normal",
                json!([
                    placed("s1", "a1"),
                    object_entry(&base.plane),
                    placed("s1", "a2")
                ]),
            )]),
            INVALID,
            0,
        ),
        (
            "a line as a point basis",
            json!([geometry(
                "centroid",
                json!([placed("s1", "a1"), object_entry(&base.line)]),
            )]),
            INVALID,
            0,
        ),
        (
            "a normal as a point basis",
            json!([geometry(
                "centroid",
                json!([placed("s1", "a1"), object_entry(&base.normal)]),
            )]),
            INVALID,
            0,
        ),
        (
            "a plane as a centroid basis",
            json!([geometry(
                "centroid",
                json!([placed("s1", "a1"), object_entry(&base.plane)]),
            )]),
            INVALID,
            0,
        ),
        (
            "an atom in a normal's plane slot",
            json!([geometry("normal", on_atoms(&["a4", "a5"]))]),
            INVALID,
            0,
        ),
        (
            "an unknown object",
            json!([geometry(
                "centroid",
                json!([placed("s1", "a1"), object_entry("s999")]),
            )]),
            INVALID,
            0,
        ),
        (
            "a graphic as an object",
            json!([geometry(
                "centroid",
                json!([placed("s1", "a1"), object_entry(&base.graphic)]),
            )]),
            INVALID,
            0,
        ),
        (
            "an unknown atom",
            json!([geometry(
                "centroid",
                json!([placed("s1", "a1"), placed("s1", "a999")]),
            )]),
            INVALID,
            0,
        ),
        (
            "an unknown instance",
            json!([geometry(
                "centroid",
                json!([placed("s99", "a1"), placed("s1", "a2")]),
            )]),
            INVALID,
            0,
        ),
        (
            "a graphic as an instance",
            json!([geometry(
                "centroid",
                json!([placed(&base.graphic, "a1"), placed("s1", "a2")]),
            )]),
            INVALID,
            0,
        ),
        (
            "a self reference",
            json!([geometry(
                "centroid",
                json!([placed("s1", "a1"), object_entry("$0")]),
            )]),
            INVALID,
            0,
        ),
        (
            "a forward reference",
            json!([
                geometry("centroid", json!([placed("s1", "a1"), object_entry("$1")]),),
                geometry("centroid", on_atoms(&["a1", "a2"])),
            ]),
            INVALID,
            0,
        ),
        (
            "a duplicate basis entry",
            json!([geometry("centroid", on_atoms(&["a1", "a1"]))]),
            INVALID,
            0,
        ),
        (
            "a point_at_fraction without a value",
            json!([geometry("point_at_fraction", on_atoms(&["a1", "a2"]))]),
            INVALID,
            0,
        ),
        (
            "a centroid with a value",
            json!([with(
                geometry("centroid", on_atoms(&["a1", "a2"])),
                "value",
                json!(1.0),
            )]),
            INVALID,
            0,
        ),
        (
            "a point_at_fraction above 100",
            json!([with(
                geometry("point_at_fraction", on_atoms(&["a1", "a2"])),
                "value",
                json!(100.000001),
            )]),
            INVALID,
            0,
        ),
        (
            "a point_at_fraction below -100",
            json!([with(
                geometry("point_at_fraction", on_atoms(&["a1", "a2"])),
                "value",
                json!(-100.000001),
            )]),
            INVALID,
            0,
        ),
        (
            "a point_at_distance above 10000 angstrom",
            json!([with(
                geometry("point_at_distance", on_atoms(&["a1", "a2"])),
                "value",
                json!(10000.000001),
            )]),
            INVALID,
            0,
        ),
        (
            "a lowercase colour",
            json!([with(
                geometry("centroid", on_atoms(&["a1", "a2"])),
                "color",
                json!("#ff0000"),
            )]),
            INVALID,
            0,
        ),
        ("a chain of nine objects", fraction_chain(9), INVALID, 8),
        (
            "a plane with an atom lacking coordinates",
            json!([geometry(
                "plane",
                json!([placed("s1", "a1"), placed("s1", "a2"), placed("s1", "a4")]),
            )]),
            NEEDS_3D,
            0,
        ),
        (
            "a plane on two instances",
            json!([geometry(
                "plane",
                json!([placed("s1", "a1"), placed("s1", "a2"), placed("s2", "a3")]),
            )]),
            MIXED_INSTANCES,
            0,
        ),
        (
            "a normal whose point is on another instance",
            json!([geometry(
                "normal",
                json!([placed("s2", "a4"), object_entry(&base.plane)]),
            )]),
            MIXED_INSTANCES,
            0,
        ),
    ]
}

#[test]
fn an_object_reference_to_an_atom_command_is_refused() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    let before = state(&snapshot(&application, &id)?);
    let reply = transact(
        &application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 500, "y": 0}},
            geometry("centroid", json!([placed("s1", "a1"), object_entry("$0")])),
        ]),
    )?;
    assert_refused(
        &reply,
        "an object reference to the atom that command 0 creates",
        INVALID,
        Some(1),
    );
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "the refused command leaves the atom it would follow uncreated: {reply}"
    );
    Ok(())
}

#[test]
fn add_every_kind_stores_the_view_keys_and_values() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 4)?;
    set_xyz(
        &application,
        &id,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2)), ("a3", Some(A3))],
    )?;
    let revision = revision_of(&snapshot(&application, &id)?)?;
    let reply = call(
        &application,
        "document.transaction",
        json!({
            "document_id": id,
            "expected_revision": revision,
            "commands": [
                geometry("centroid", on_atoms(&["a1", "a2"])),
                geometry("line", on_atoms(&["a1", "a2"])),
                with(geometry("point_at_fraction", on_atoms(&["a1", "a2"])), "value", json!(0.5)),
                with(geometry("point_at_distance", on_atoms(&["a1", "a2"])), "value", json!(1.523)),
                geometry("plane", on_atoms(&["a1", "a2", "a3"])),
                geometry("normal", json!([placed("s1", "a4"), object_entry("$4")])),
            ],
            "selection_after": {"objects": ["$5"], "atoms": [], "bonds": []},
        }),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let view = snapshot(&application, &id)?;
    let plane = geometry_id(&view, "plane")?;
    let normal = geometry_id(&view, "normal")?;
    let keys: BTreeSet<String> = [
        "basis", "color", "geometry", "id", "kind", "parent", "value",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let kinds = [
        ("centroid", Value::Null),
        ("line", Value::Null),
        ("point_at_fraction", json!(0.5)),
        ("point_at_distance", json!(1.523)),
        ("plane", Value::Null),
        ("normal", Value::Null),
    ];
    for (kind, value) in kinds {
        let record = record_of(&view, &geometry_id(&view, kind)?)?;
        let stored: BTreeSet<String> = record
            .as_object()
            .ok_or("a geometry record is not an object")?
            .keys()
            .cloned()
            .collect();
        assert_eq!(
            stored, keys,
            "{kind}: the record has exactly the view keys: {record}"
        );
        assert_eq!(record["kind"], "geometry", "{kind}: {record}");
        assert_eq!(record["geometry"], kind, "{kind}: {record}");
        assert_eq!(record["value"], value, "{kind}: {record}");
        assert_eq!(record["color"], Value::Null, "{kind}: {record}");
        assert_eq!(record["parent"], Value::Null, "{kind}: {record}");
    }
    let centroid = record_of(&view, &geometry_id(&view, "centroid")?)?;
    assert_eq!(
        centroid["basis"],
        json!([placed("s1", "a1"), placed("s1", "a2")]),
        "the centroid keeps its order: {centroid}"
    );
    let normal_record = record_of(&view, &normal)?;
    assert_eq!(
        normal_record["basis"],
        json!([placed("s1", "a4"), object_entry(&plane)]),
        "the normal names its point and the plane object created earlier in the transaction: {normal_record}"
    );
    assert_eq!(
        reply["result"]["document"]["selection"]["objects"],
        json!([normal]),
        "selection_after $5 selects the new normal: {reply}"
    );
    Ok(())
}

#[test]
fn parent_and_index_place_a_geometry_object_in_its_group() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    accepted(
        &application,
        &id,
        json!([
            line_command((0.0, 50.0), (20.0, 50.0)),
            line_command((0.0, 80.0), (20.0, 80.0)),
        ]),
    )?;
    let graphics = ids_where(&snapshot(&application, &id)?, |object| {
        object["kind"] == "graphic"
    })?;
    accepted(
        &application,
        &id,
        json!([{"op": "group", "objects": graphics}]),
    )?;
    let grouped = snapshot(&application, &id)?;
    let group = kind_id(&grouped, "group")?;
    let before_children = children_of(&grouped, &group)?;
    accepted(
        &application,
        &id,
        json!([{
            "op": "add_geometry",
            "geometry": "centroid",
            "basis": on_atoms(&["a1", "a2"]),
            "parent": group,
            "index": 0,
        }]),
    )?;
    let view = snapshot(&application, &id)?;
    let centroid = geometry_id(&view, "centroid")?;
    let record = record_of(&view, &centroid)?;
    assert_eq!(record["parent"], group.as_str(), "{record}");
    let mut expected = vec![centroid];
    expected.extend(before_children);
    assert_eq!(
        children_of(&view, &group)?,
        expected,
        "index 0 places the geometry object first in its group"
    );
    Ok(())
}

#[test]
fn refused_commands_name_their_reason_and_leave_the_document_unchanged() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = state(&snapshot(&application, &base.id)?);
    for (label, commands, reason, index) in refusal_rows(&base) {
        let reply = transact(&application, &base.id, commands)?;
        assert_refused(&reply, label, reason, Some(index));
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "{label}: a refused command leaves the revision and the snapshot unchanged: {reply}"
        );
    }
    Ok(())
}

#[test]
fn a_plane_whose_atom_lost_its_coordinate_refuses_a_normal() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 4)?;
    set_xyz(
        &application,
        &id,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2)), ("a3", Some(A3))],
    )?;
    accepted(
        &application,
        &id,
        json!([geometry("plane", on_atoms(&["a1", "a2", "a3"]))]),
    )?;
    let plane = geometry_id(&snapshot(&application, &id)?, "plane")?;
    set_xyz(&application, &id, "s1", &[("a3", None)])?;
    let before = state(&snapshot(&application, &id)?);
    let reply = transact(
        &application,
        &id,
        json!([geometry(
            "normal",
            json!([placed("s1", "a4"), object_entry(&plane)])
        )]),
    )?;
    assert_refused(
        &reply,
        "a normal on a plane whose a3 lost its coordinate",
        NEEDS_3D,
        Some(0),
    );
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "the refused normal leaves the document unchanged: {reply}"
    );
    Ok(())
}

#[test]
fn boundary_values_are_accepted() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let cases = [
        (
            "a centroid with exactly 64 placements",
            json!([geometry(
                "centroid",
                on_atoms(numbered_atoms(64).as_slice())
            )]),
        ),
        (
            "a point_at_fraction at t = 100",
            json!([with(
                geometry("point_at_fraction", on_atoms(&["a1", "a2"])),
                "value",
                json!(100.0),
            )]),
        ),
        (
            "a point_at_fraction at t = -100",
            json!([with(
                geometry("point_at_fraction", on_atoms(&["a1", "a2"])),
                "value",
                json!(-100.0),
            )]),
        ),
        (
            "a point_at_fraction beyond B at t = 2",
            json!([with(
                geometry("point_at_fraction", on_atoms(&["a1", "a2"])),
                "value",
                json!(2.0),
            )]),
        ),
        (
            "a point_at_distance at d = 10000",
            json!([with(
                geometry("point_at_distance", on_atoms(&["a1", "a2"])),
                "value",
                json!(10000.0),
            )]),
        ),
        ("a chain of eight objects", fraction_chain(8)),
    ];
    for (label, commands) in cases {
        let reply = transact(&application, &base.id, commands)?;
        assert_eq!(reply["outcome"], "ok", "{label} is accepted: {reply}");
    }
    let values: Vec<Value> = geometry_records(&snapshot(&application, &base.id)?)?
        .iter()
        .map(|record| record["value"].clone())
        .collect();
    for expected in [json!(100.0), json!(-100.0), json!(2.0), json!(10000.0)] {
        assert!(
            values.contains(&expected),
            "the stored values include {expected}: {values:?}"
        );
    }
    Ok(())
}

#[test]
fn malformed_bodies_are_invalid_requests() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = state(&snapshot(&application, &base.id)?);
    let bodies = [
        geometry("square", on_atoms(&["a1", "a2"])),
        with(
            geometry("point_at_fraction", on_atoms(&["a1", "a2"])),
            "value",
            json!("1.5"),
        ),
        json!({"op": "update_geometry", "object": base.fraction, "basis": on_atoms(&["a3", "a4"])}),
        json!({"op": "update_geometry", "object": base.fraction, "geometry": "line"}),
    ];
    for body in bodies {
        let reply = transact(&application, &base.id, json!([body]))?;
        assert_eq!(reply["outcome"], "error", "{reply}");
        let diagnostic = &reply["diagnostics"][0];
        assert_eq!(diagnostic["code"], "invalid_request", "{reply}");
        assert!(diagnostic["details"].get("reason").is_none(), "{reply}");
        assert!(
            diagnostic["details"].get("command_index").is_none(),
            "{reply}"
        );
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "a malformed body changes nothing: {reply}"
        );
    }
    Ok(())
}

#[test]
fn update_changes_only_the_given_fields() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let original = record_of(&snapshot(&application, &base.id)?, &base.fraction)?;
    accepted(
        &application,
        &base.id,
        json!([{"op": "update_geometry", "object": base.fraction, "value": 0.25, "color": "#00FF00"}]),
    )?;
    let changed = record_of(&snapshot(&application, &base.id)?, &base.fraction)?;
    assert_eq!(changed["value"], 0.25, "the value changes: {changed}");
    assert_eq!(changed["color"], "#00FF00", "the colour changes: {changed}");
    assert_eq!(
        changed["basis"], original["basis"],
        "the basis is kept: {changed}"
    );
    assert_eq!(
        changed["geometry"], original["geometry"],
        "the kind is kept: {changed}"
    );

    accepted(
        &application,
        &base.id,
        json!([{"op": "update_geometry", "object": base.fraction, "color": null}]),
    )?;
    let recoloured = record_of(&snapshot(&application, &base.id)?, &base.fraction)?;
    assert_eq!(
        recoloured["color"],
        Value::Null,
        "null restores the default colour: {recoloured}"
    );
    assert_eq!(
        recoloured["value"], 0.25,
        "an absent value is kept: {recoloured}"
    );

    accepted(
        &application,
        &base.id,
        json!([{"op": "update_geometry", "object": base.fraction, "value": 0.75}]),
    )?;
    let revalued = record_of(&snapshot(&application, &base.id)?, &base.fraction)?;
    assert_eq!(
        revalued["value"], 0.75,
        "the value changes again: {revalued}"
    );
    assert_eq!(
        revalued["color"],
        Value::Null,
        "an absent colour is kept: {revalued}"
    );
    Ok(())
}

#[test]
fn identical_update_is_a_no_op_that_keeps_the_redo_branch() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    accepted(
        &application,
        &base.id,
        json!([{"op": "update_geometry", "object": base.fraction, "value": 0.25}]),
    )?;
    history(&application, &base.id, "history.undo")?;
    let steady = snapshot(&application, &base.id)?;
    let reply = transact(
        &application,
        &base.id,
        json!([{"op": "update_geometry", "object": base.fraction, "value": 0.5}]),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(
        reply["document_revision"],
        revision_of(&steady)?,
        "an identical update is no edit: {reply}"
    );
    assert_eq!(
        state(&snapshot(&application, &base.id)?),
        state(&steady),
        "no undo entry is added and the redo branch is kept: {reply}"
    );
    history(&application, &base.id, "history.redo")?;
    assert_eq!(
        record_of(&snapshot(&application, &base.id)?, &base.fraction)?["value"],
        0.25,
        "redo still applies the update that undo removed"
    );
    Ok(())
}

#[test]
fn update_refusals_name_their_reason() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    accepted(
        &application,
        &base.id,
        json!([{"op": "add_symbol", "symbol": "plus", "position": {"x": 40, "y": 40}}]),
    )?;
    let symbol = kind_id(&snapshot(&application, &base.id)?, "symbol")?;
    let before = state(&snapshot(&application, &base.id)?);
    let rows = [
        (
            "a null value on a point_at_fraction",
            json!([{"op": "update_geometry", "object": base.fraction, "value": null}]),
            INVALID,
        ),
        (
            "a value on a centroid",
            json!([{"op": "update_geometry", "object": base.centroid, "value": 1.0}]),
            INVALID,
        ),
        (
            "a symbol",
            json!([{"op": "update_geometry", "object": symbol, "color": "#FF0000"}]),
            KIND_MISMATCH,
        ),
    ];
    for (label, commands, reason) in rows {
        let reply = transact(&application, &base.id, commands)?;
        assert_refused(&reply, label, reason, Some(0));
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "{label}: a refused update changes nothing: {reply}"
        );
    }
    Ok(())
}

#[test]
fn delete_of_a_basis_target_is_refused_with_reference_in_use() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 6)?;
    accepted(
        &application,
        &id,
        json!([{"op": "add_instance", "source": "s1", "offset": {"x": 100, "y": 40}}]),
    )?;
    accepted(
        &application,
        &id,
        json!([
            geometry("centroid", on_atoms(&["a1", "a2"])),
            with(
                geometry(
                    "point_at_fraction",
                    json!([object_entry("$0"), placed("s1", "a2")])
                ),
                "value",
                json!(0.5),
            ),
            geometry("line", on_atoms(&["a5", "a6"])),
        ]),
    )?;
    let view = snapshot(&application, &id)?;
    let centroid = geometry_id(&view, "centroid")?;
    let line = geometry_id(&view, "line")?;
    let before = state(&view);
    let refusals = [
        (
            "a basis atom",
            json!([{"op": "delete_atoms", "atoms": ["a1"]}]),
        ),
        (
            "the basis instance",
            json!([{"op": "delete_instance", "instance": "s1"}]),
        ),
        (
            "a basis object with its dependent, subtree",
            json!([{"op": "delete_objects", "objects": [centroid], "mode": "subtree"}]),
        ),
        (
            "a basis object with its dependent, object only",
            json!([{"op": "delete_objects", "objects": [centroid], "mode": "object_only"}]),
        ),
        (
            "a basis atom before the object that rests on it",
            json!([
                {"op": "delete_atoms", "atoms": ["a5"]},
                {"op": "delete_objects", "objects": [line], "mode": "object_only"},
            ]),
        ),
    ];
    for (label, commands) in refusals {
        let reply = transact(&application, &id, commands)?;
        assert_refused(&reply, label, IN_USE, Some(0));
        assert_eq!(
            state(&snapshot(&application, &id)?),
            before,
            "{label}: the refused deletion changes nothing: {reply}"
        );
    }

    let deleted_before = snapshot(&application, &id)?;
    accepted(
        &application,
        &id,
        json!([
            {"op": "delete_objects", "objects": [line], "mode": "object_only"},
            {"op": "delete_atoms", "atoms": ["a5"]},
        ]),
    )?;
    let gone = snapshot(&application, &id)?;
    assert!(
        !atom_ids(&gone)?.contains(&"a5".to_owned()),
        "a5 is deleted in the same transaction"
    );
    assert!(
        !geometry_ids(&gone)?.contains(&line),
        "the line object is deleted in the same transaction"
    );
    history(&application, &id, "history.undo")?;
    assert_eq!(
        content(&snapshot(&application, &id)?),
        content(&deleted_before),
        "undo restores the atom, its placements and the geometry object exactly"
    );
    Ok(())
}

#[test]
fn undo_redo_and_replay_restore_geometry_exactly() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = snapshot(&application, &base.id)?;
    let parameters = json!({
        "document_id": base.id,
        "expected_revision": revision_of(&before)?,
        "commands": [
            geometry("centroid", on_atoms(&["a7", "a8"])),
            with(
                geometry("point_at_fraction", json!([object_entry("$0"), placed("s1", "a8")])),
                "value",
                json!(0.25),
            ),
        ],
    });
    let added = send_as(
        &application,
        "geometry-add",
        "document.transaction",
        parameters.clone(),
    )?;
    assert_eq!(added["outcome"], "ok", "{added}");
    let after = snapshot(&application, &base.id)?;
    history(&application, &base.id, "history.undo")?;
    assert_eq!(
        content(&snapshot(&application, &base.id)?),
        content(&before),
        "undo removes the two objects and restores the document"
    );
    history(&application, &base.id, "history.redo")?;
    assert_eq!(
        content(&snapshot(&application, &base.id)?),
        content(&after),
        "redo restores the two objects exactly as the add stored them"
    );
    let replayed = send_as(
        &application,
        "geometry-add",
        "document.transaction",
        parameters,
    )?;
    assert_eq!(
        replayed, added,
        "the same request ID replays the recorded reply"
    );
    assert_eq!(
        content(&snapshot(&application, &base.id)?),
        content(&after),
        "a replay changes nothing"
    );
    Ok(())
}

#[test]
fn move_objects_of_a_geometry_object_alone_is_no_edit() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = snapshot(&application, &base.id)?;
    let reply = transact(
        &application,
        &base.id,
        json!([{"op": "move_objects", "objects": [base.centroid], "delta": {"x": 5, "y": 5}}]),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(
        reply["document_revision"],
        revision_of(&before)?,
        "a geometry object has no points to move, so no revision is added: {reply}"
    );
    assert_eq!(
        state(&snapshot(&application, &base.id)?),
        state(&before),
        "the snapshot is unchanged: {reply}"
    );
    Ok(())
}

#[test]
fn transform_and_arrangement_leave_geometry_records_identical() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = snapshot(&application, &base.id)?;
    let centroid_before = record_of(&before, &base.centroid)?;
    let line_before = points_of(&record_of(&before, &base.graphic)?)?;

    let plan = call(
        &application,
        "document.transform_plan",
        json!({
            "document_id": base.id,
            "selection": {"objects": [base.graphic, base.centroid]},
            "pivot": {"x": 0, "y": 0},
            "transform": {"type": "rotate", "degrees": 90},
        }),
    )?;
    assert_eq!(plan["outcome"], "ok", "{plan}");
    assert!(
        plan["result"].get("geometry").is_none(),
        "a transform plan has no geometry key: {plan}"
    );

    accepted(
        &application,
        &base.id,
        json!([{
            "op": "transform_selection",
            "selection": {"objects": [base.graphic, base.centroid]},
            "pivot": {"x": 0, "y": 0},
            "transform": {"type": "rotate", "degrees": 90},
        }]),
    )?;
    let after = snapshot(&application, &base.id)?;
    assert_eq!(
        record_of(&after, &base.centroid)?,
        centroid_before,
        "a rotation leaves the centroid record identical"
    );
    let line_after = points_of(&record_of(&after, &base.graphic)?)?;
    assert_ne!(
        line_after, line_before,
        "the line is rotated, so the selection was applied"
    );
    for (old, new) in line_before.iter().zip(line_after.iter()) {
        assert!(
            (length(*old) - length(*new)).abs() <= 1e-9,
            "a rotation keeps each point's distance from the pivot: {old:?} to {new:?}"
        );
    }

    let aligned = setup_two_lines(&application)?;
    let before = snapshot(&application, &aligned.id)?;
    let centroid_before = record_of(&before, &aligned.centroid)?;
    let left_before = points_of(&record_of(&before, &aligned.graphic)?)?;
    let second = only_second_graphic(&before, &aligned.graphic)?;
    accepted(
        &application,
        &aligned.id,
        json!([{
            "op": "arrange_objects",
            "objects": [aligned.centroid, aligned.graphic, second],
            "mode": "align_left",
        }]),
    )?;
    let arranged = snapshot(&application, &aligned.id)?;
    assert_eq!(
        record_of(&arranged, &aligned.centroid)?,
        centroid_before,
        "an arrangement leaves the centroid record identical"
    );
    assert_eq!(
        points_of(&record_of(&arranged, &aligned.graphic)?)?,
        left_before,
        "the unit that holds the left edge stays in place"
    );
    let moved = points_of(&record_of(&arranged, &second)?)?;
    assert_eq!(
        moved.len(),
        2,
        "the second line keeps two points: {moved:?}"
    );
    for (point, expected) in moved.iter().zip([(0.0, 80.0), (20.0, 80.0)]) {
        assert_point(
            "the second line moves its left edge onto the first",
            *point,
            expected,
        );
    }
    Ok(())
}

/// The base document with a second line of (50, 80) to (70, 80) pt, for the arrangement check.
struct TwoLines {
    id: String,
    centroid: String,
    graphic: String,
}

fn setup_two_lines(application: &App) -> TestResult<TwoLines> {
    let base = base_document(application)?;
    accepted(
        application,
        &base.id,
        json!([line_command((50.0, 80.0), (70.0, 80.0))]),
    )?;
    Ok(TwoLines {
        id: base.id,
        centroid: base.centroid,
        graphic: base.graphic,
    })
}

/// The ID of the graphic that is not `first`, which must be the only other graphic of the view.
fn only_second_graphic(view: &Value, first: &str) -> TestResult<String> {
    let others = ids_where(view, |object| {
        object["kind"] == "graphic" && object["id"] != first
    })?;
    match others.as_slice() {
        [single] => Ok(single.clone()),
        other => Err(format!("expected one other graphic, found {}", other.len()).into()),
    }
}

#[test]
fn selection_scope_lists_a_geometry_object_without_positions_or_graphics() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let scope = call(
        &application,
        "document.selection_scope",
        json!({"document_id": base.id, "selection": {"objects": [base.centroid]}}),
    )?;
    assert_eq!(scope["outcome"], "ok", "{scope}");
    assert_eq!(
        scope["result"]["effective"]["objects"],
        json!([base.centroid]),
        "the geometry object is listed: {scope}"
    );
    assert_eq!(
        scope["result"]["effective"]["positions"],
        json!([]),
        "a geometry object has no positions: {scope}"
    );
    assert_eq!(
        scope["result"]["effective"]["graphics"],
        json!([]),
        "a geometry object has no graphics: {scope}"
    );
    Ok(())
}

#[test]
fn clearing_a_plane_atom_coordinate_is_accepted() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = record_of(&snapshot(&application, &base.id)?, &base.plane)?;
    set_xyz(&application, &base.id, "s1", &[("a1", None)])?;
    assert_eq!(
        record_of(&snapshot(&application, &base.id)?, &base.plane)?,
        before,
        "clearing a basis atom's coordinate is a state change, and the plane record stays as it was"
    );
    Ok(())
}

#[test]
fn scene_clipboard_refuses_a_geometry_object_and_a_group_holding_one() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    accepted(
        &application,
        &base.id,
        json!([{"op": "group", "objects": [base.graphic, base.centroid]}]),
    )?;
    let group = kind_id(&snapshot(&application, &base.id)?, "group")?;
    let before = state(&snapshot(&application, &base.id)?);
    for object in [base.centroid.as_str(), group.as_str()] {
        let reply = call(
            &application,
            "document.clipboard_scene_copy",
            json!({"document_id": base.id, "selection": {"objects": [object]}}),
        )?;
        assert_refused(
            &reply,
            object,
            "clipboard_scene_reference_unsupported",
            None,
        );
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "{object}: the refused copy changes nothing: {reply}"
        );
    }
    Ok(())
}

#[test]
fn page_duplicate_copies_geometry_resting_on_copied_atoms_only() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accepted(&application, &id, json!([page_grid(3)]))?;
    accepted(&application, &id, cell_molecule())?;
    accepted(
        &application,
        &id,
        json!([{"op": "add_atom", "element": "C", "position": {"x": 460, "y": 100}}]),
    )?;
    accepted(
        &application,
        &id,
        json!([
            geometry("centroid", on_atoms(&["a1", "a2"])),
            with(
                geometry(
                    "point_at_fraction",
                    json!([object_entry("$0"), placed("s1", "a2")])
                ),
                "value",
                json!(0.5),
            ),
            geometry("centroid", on_atoms(&["a1", "a4"])),
        ]),
    )?;
    let before = snapshot(&application, &id)?;
    let reply = call(
        &application,
        "document.page_duplicate",
        json!({"document_id": id, "expected_revision": revision_of(&before)?, "from": 0, "to": 1}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let after = snapshot(&application, &id)?;
    let copied_atoms = new_ids(&atom_ids(&before)?, &atom_ids(&after)?);
    assert_eq!(
        copied_atoms.len(),
        3,
        "a1, a2 and a3 are copied into cell 1: {reply}"
    );
    let copies = new_geometry(&before, &after)?;
    let kinds: Vec<&str> = copies
        .iter()
        .filter_map(|record| record["geometry"].as_str())
        .collect();
    assert_eq!(
        kinds,
        ["centroid", "point_at_fraction"],
        "the centroid on a4, outside cell 0, is not copied: {reply}"
    );
    let positions = positions_of(&after, "s1")?;
    let [centroid, fraction] = copies.as_slice() else {
        return Err(format!("two copies are expected: {reply}").into());
    };
    let centroid_basis = centroid["basis"]
        .as_array()
        .ok_or("the centroid copy has no basis")?;
    let [first, second] = centroid_basis.as_slice() else {
        return Err(format!("the centroid copy has two entries: {centroid}").into());
    };
    assert_eq!(first["instance"], "s1", "{centroid}");
    let first_atom = text_of(first, "atom")?;
    let second_atom = text_of(second, "atom")?;
    assert!(
        copied_atoms.contains(&first_atom) && copied_atoms.contains(&second_atom),
        "the centroid copy names the new atoms: {centroid}"
    );
    assert_eq!(
        positions.get(&first_atom).copied(),
        Some((260.0, 60.0)),
        "the first entry is the copy of a1, moved by one cell: {centroid}"
    );
    assert_eq!(
        positions.get(&second_atom).copied(),
        Some((286.0, 75.0)),
        "the second entry is the copy of a2, moved by one cell: {centroid}"
    );
    let fraction_basis = fraction["basis"]
        .as_array()
        .ok_or("the fraction copy has no basis")?;
    let [object, atom] = fraction_basis.as_slice() else {
        return Err(format!("the fraction copy has two entries: {fraction}").into());
    };
    assert_eq!(
        object["object"], centroid["id"],
        "the copied fraction rests on the copied centroid: {fraction}"
    );
    let fraction_atom = text_of(atom, "atom")?;
    assert_eq!(
        positions.get(&fraction_atom).copied(),
        Some((286.0, 75.0)),
        "the fraction's atom is the copy of a2: {fraction}"
    );
    assert_eq!(fraction["value"], 0.5, "{fraction}");
    Ok(())
}

#[test]
fn page_duplicate_skips_a_plane_whose_atom_lost_its_coordinate() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accepted(&application, &id, json!([page_grid(2)]))?;
    accepted(&application, &id, cell_molecule())?;
    set_xyz(
        &application,
        &id,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2)), ("a3", Some(A3))],
    )?;
    accepted(
        &application,
        &id,
        json!([geometry("plane", on_atoms(&["a1", "a2", "a3"]))]),
    )?;
    set_xyz(&application, &id, "s1", &[("a1", None)])?;
    let before = snapshot(&application, &id)?;
    let reply = call(
        &application,
        "document.page_duplicate",
        json!({"document_id": id, "expected_revision": revision_of(&before)?, "from": 0, "to": 1}),
    )?;
    assert_eq!(
        reply["outcome"], "ok",
        "a plane that lost a coordinate does not refuse the duplicate: {reply}"
    );
    let after = snapshot(&application, &id)?;
    assert_eq!(
        new_ids(&atom_ids(&before)?, &atom_ids(&after)?).len(),
        3,
        "the three atoms are still copied: {reply}"
    );
    assert!(
        new_geometry(&before, &after)?.is_empty(),
        "the plane, whose 3D state is needs_3d, is not copied: {reply}"
    );
    Ok(())
}

/// A page of three cells, where cell 0 holds the molecule of `cell_molecule`. Cell 1 holds a line, two
/// carbons a4 and a5 and a centroid on `atoms`, which is grouped with the line. The group's ink lies in
/// cell 1, so the group is not a unit of cell 0. Returns the document ID.
fn grouped_centroid_beside_cell_zero(application: &App, atoms: &[&str]) -> TestResult<String> {
    let id = create(application)?;
    accepted(application, &id, json!([page_grid(3)]))?;
    accepted(application, &id, cell_molecule())?;
    accepted(
        application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 260, "y": 100}},
            {"op": "add_atom", "element": "C", "position": {"x": 300, "y": 130}},
            line_command((240.0, 100.0), (300.0, 100.0)),
        ]),
    )?;
    accepted(
        application,
        &id,
        json!([geometry("centroid", on_atoms(atoms))]),
    )?;
    let view = snapshot(application, &id)?;
    let line = kind_id(&view, "graphic")?;
    let centroid = geometry_id(&view, "centroid")?;
    accepted(
        application,
        &id,
        json!([{"op": "group", "objects": [line, centroid]}]),
    )?;
    Ok(id)
}

#[test]
fn page_duplicate_refuses_a_grouped_geometry_object_resting_on_copied_atoms() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = grouped_centroid_beside_cell_zero(&application, &["a1", "a2"])?;
    let before = snapshot(&application, &id)?;
    for operation in ["document.page_duplicate_plan", "document.page_duplicate"] {
        let reply = call(
            &application,
            operation,
            json!({"document_id": id, "expected_revision": revision_of(&before)?, "from": 0, "to": 2}),
        )?;
        assert_refused(
            &reply,
            operation,
            "clipboard_scene_reference_unsupported",
            None,
        );
    }
    assert_eq!(
        state(&snapshot(&application, &id)?),
        state(&before),
        "a refused duplicate changes no document"
    );
    Ok(())
}

#[test]
fn page_duplicate_ignores_a_grouped_geometry_object_resting_outside_the_cell() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = grouped_centroid_beside_cell_zero(&application, &["a4", "a5"])?;
    let before = snapshot(&application, &id)?;
    let reply = call(
        &application,
        "document.page_duplicate",
        json!({"document_id": id, "expected_revision": revision_of(&before)?, "from": 0, "to": 2}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let after = snapshot(&application, &id)?;
    assert_eq!(
        new_ids(&atom_ids(&before)?, &atom_ids(&after)?).len(),
        3,
        "a1, a2 and a3 are copied into cell 2: {reply}"
    );
    assert!(
        new_geometry(&before, &after)?.is_empty(),
        "the grouped centroid on a4 and a5, outside cell 0, is not copied: {reply}"
    );
    Ok(())
}

#[test]
fn save_as_copy_keeps_every_geometry_object() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = snapshot(&application, &base.id)?;
    let original = geometry_records(&before)?;
    assert_eq!(
        original.len(),
        5,
        "the base holds one object of each kind: {before}"
    );
    let copied = application.save_as(
        &base.id,
        Some("geometry-save-as"),
        revision_of(&before)?,
        None,
    )?;
    let copy_id = copied.copy.document.id.clone();
    assert_ne!(copy_id, base.id, "the copy is a new document");
    drop(application);

    let reopened = app(directory.path());
    let stored = snapshot(&reopened, &copy_id)?;
    assert_eq!(
        geometry_records(&stored)?,
        original,
        "the saved copy keeps every geometry object with its id, basis, value and colour"
    );
    Ok(())
}

/// The export parameters of `format` for the document `id`.
fn export_parameters(format: &str, id: &str) -> Value {
    match format {
        "mol" | "sdf" => json!({"format": format, "records": [{"document_id": id}]}),
        "smiles" => json!({"format": "smiles", "style": "recorded", "document_id": id}),
        other => json!({"format": other, "document_id": id}),
    }
}

/// The loss path that a format reports for the scene object `object`: the record path for MOL and SDF,
/// the document path for the others.
fn source_path(format: &str, object: &str) -> String {
    match format {
        "mol" | "sdf" => format!("records[1].scene.objects[{object}]"),
        _ => format!("document.scene.objects[{object}]"),
    }
}

/// Runs a `document.export`, and repeats it with the loss digest of its refusal when that refusal asks
/// the caller to accept the losses it reports.
fn export_accepting_losses(application: &App, parameters: Value) -> TestResult<Value> {
    let first = call(application, "document.export", parameters.clone())?;
    if first["diagnostics"][0]["code"] != "loss_consent_required" {
        return Ok(first);
    }
    let mut consented = parameters;
    consented["accepted_losses"] = first["diagnostics"][0]["details"]["loss_digest"].clone();
    call(application, "document.export", consented)
}

/// `document.export` of `format` for document `id`, drawing `region` when one is given. A refusal that asks
/// for consent to the losses it reports is repeated with that consent, so the reply is the drawing itself.
fn drawing_export(
    application: &App,
    id: &str,
    format: &str,
    region: Option<Value>,
) -> TestResult<Value> {
    let mut parameters = json!({"format": format, "document_id": id});
    if let Some(region) = region {
        parameters["region"] = region;
    }
    export_accepting_losses(application, parameters)
}

/// Whether a reply's loss report names a scene_object loss at `path`.
fn reports_scene_object(reply: &Value, path: &str) -> bool {
    reply["loss_report"].as_array().is_some_and(|losses| {
        losses
            .iter()
            .any(|loss| loss["feature"] == "scene_object" && loss["source_path"] == path)
    })
}

/// A render reply's result without its snapshot, which carries the revision.
fn without_snapshot(result: &Value) -> Value {
    let mut trimmed = result.clone();
    if let Some(map) = trimmed.as_object_mut() {
        map.remove("snapshot");
    }
    trimmed
}

#[test]
fn exports_and_render_are_unchanged_by_geometry_objects() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accepted(&application, &id, json!([page_grid(2)]))?;
    accepted(&application, &id, cell_molecule())?;
    accepted(
        &application,
        &id,
        json!([line_command((20.0, 170.0), (120.0, 170.0))]),
    )?;
    let svg = drawing_export(&application, &id, "svg", None)?;
    let png = drawing_export(&application, &id, "png", None)?;
    let pdf = drawing_export(&application, &id, "pdf", None)?;
    let scene = call(&application, "render.scene", json!({"document_id": id}))?;
    for reply in [&svg, &png, &pdf] {
        assert_ne!(
            reply["outcome"], "error",
            "the reference drawing export succeeds: {reply}"
        );
    }
    assert_eq!(scene["outcome"], "ok", "{scene}");
    assert!(
        content_of(&svg)?.contains("<svg"),
        "the reference is an SVG document"
    );
    assert!(
        content_bytes(&png)?.starts_with(&PNG_SIGNATURE),
        "the reference is a PNG file"
    );
    assert!(
        content_bytes(&pdf)?.starts_with(b"%PDF"),
        "the reference is a PDF file"
    );
    assert_eq!(svg["model_id"], "chemifree-svg-11", "{svg}");
    assert_eq!(scene["result"]["model"], "chemifree-scene-10", "{scene}");

    accepted(
        &application,
        &id,
        json!([
            geometry("centroid", on_atoms(&["a1", "a2"])),
            with(
                geometry(
                    "point_at_fraction",
                    json!([object_entry("$0"), placed("s1", "a2")])
                ),
                "value",
                json!(0.5),
            ),
            geometry("line", on_atoms(&["a1", "a3"])),
        ]),
    )?;
    let view = snapshot(&application, &id)?;
    let centroid = geometry_id(&view, "centroid")?;
    let svg_after = drawing_export(&application, &id, "svg", None)?;
    let png_after = drawing_export(&application, &id, "png", None)?;
    let pdf_after = drawing_export(&application, &id, "pdf", None)?;
    let scene_after = call(&application, "render.scene", json!({"document_id": id}))?;
    assert_eq!(
        content_of(&svg_after)?,
        content_of(&svg)?,
        "the SVG text is unchanged by geometry"
    );
    assert_eq!(
        content_bytes(&png_after)?,
        content_bytes(&png)?,
        "the PNG bytes are unchanged by geometry"
    );
    assert_eq!(
        content_bytes(&pdf_after)?,
        content_bytes(&pdf)?,
        "the PDF bytes are unchanged by geometry"
    );
    assert_eq!(
        svg_after["outcome"], svg["outcome"],
        "geometry does not change the SVG outcome"
    );
    assert_eq!(
        png_after["outcome"], png["outcome"],
        "geometry does not change the PNG outcome"
    );
    assert_eq!(
        pdf_after["outcome"], pdf["outcome"],
        "geometry does not change the PDF outcome"
    );
    assert_eq!(
        svg_after["loss_report"], svg["loss_report"],
        "geometry adds no SVG loss"
    );
    assert_eq!(
        without_snapshot(&scene_after["result"]),
        without_snapshot(&scene["result"]),
        "the layout, the page cells, the off-grid units and not_laid_out are unchanged: {scene_after}"
    );
    assert_eq!(svg_after["model_id"], "chemifree-svg-11", "{svg_after}");
    assert_eq!(
        scene_after["result"]["model"], "chemifree-scene-10",
        "{scene_after}"
    );

    let region = drawing_export(
        &application,
        &id,
        "svg",
        Some(
            json!({"kind": "selection", "selection": {"objects": [centroid], "atoms": [], "bonds": []}}),
        ),
    )?;
    assert_eq!(region["outcome"], "error", "{region}");
    assert_eq!(
        region["diagnostics"][0]["code"], "region_empty",
        "a selection of only geometry has no ink to export: {region}"
    );
    Ok(())
}

#[test]
fn interchange_exports_report_geometry_as_a_scene_object_loss() -> TestResult {
    for format in ["mol", "sdf", "smiles", "cdxml", "cdx"] {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let plain = chain_document(&application, 3)?;
        let decorated = chain_document(&application, 3)?;
        accepted(
            &application,
            &decorated,
            json!([geometry("centroid", on_atoms(&["a1", "a2"]))]),
        )?;
        let object = geometry_id(&snapshot(&application, &decorated)?, "centroid")?;
        let reference = export_accepting_losses(&application, export_parameters(format, &plain))?;
        let drawn = export_accepting_losses(&application, export_parameters(format, &decorated))?;
        let path = source_path(format, &object);
        assert!(
            reports_scene_object(&drawn, &path),
            "{format} reports a scene_object loss at {path}: {drawn}"
        );
        assert_eq!(
            drawn["result"]["content"], reference["result"]["content"],
            "{format}: the geometry object changes none of the output"
        );
    }
    Ok(())
}

#[test]
fn catalog_lists_the_geometry_commands_and_the_inspection_as_executable() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let catalog = serde_json::to_value(application.operation_catalog())?;
    let operations = catalog["operations"]
        .as_array()
        .ok_or("the catalog has no operations")?;
    let transaction = operations
        .iter()
        .find(|entry| entry["id"] == "document.transaction")
        .ok_or("the catalog has no document.transaction row")?;
    let parts = transaction["sub_operations"]
        .as_array()
        .ok_or("the transaction has no parts")?;
    for command in ["add_geometry", "update_geometry"] {
        let part = parts
            .iter()
            .find(|part| part["id"] == command)
            .ok_or_else(|| format!("the catalog has no {command} row"))?;
        assert_eq!(part["representation"], "supported", "{command}: {part}");
        assert_eq!(part["execution"], "executable", "{command}: {part}");
    }
    let scene_tree = parts
        .iter()
        .find(|part| part["id"] == "scene_tree")
        .ok_or("the catalog has no scene_tree capability")?;
    let carried = scene_tree["commands"]
        .as_array()
        .ok_or("scene_tree names no commands")?;
    for command in ["add_geometry", "update_geometry"] {
        assert!(
            carried.contains(&json!(command)),
            "scene_tree is carried out by {command}: {scene_tree}"
        );
    }
    let inspection = operations
        .iter()
        .find(|entry| entry["id"] == "document.geometry_inspect")
        .ok_or("the catalog has no document.geometry_inspect row")?;
    assert_eq!(inspection["execution"], "executable", "{inspection}");

    let base = base_document(&application)?;
    let reply = call(
        &application,
        "document.geometry_inspect",
        json!({"document_id": base.id}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let listed = reply["result"]["objects"]
        .as_array()
        .ok_or("the inspection lists no objects")?;
    assert!(
        listed
            .iter()
            .any(|item| item["id"].as_str() == Some(base.centroid.as_str())),
        "the inspection answers for the centroid: {reply}"
    );
    Ok(())
}
