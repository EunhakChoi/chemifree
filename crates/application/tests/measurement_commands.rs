//! Measurement scene objects over the operation boundary (P37 S3a): `add_measurement` and
//! `update_measurement` with their refusals, the stored records, the reference rules of deletion,
//! undo, redo and save as copy, the scene clipboard and page duplicate rules, the edits that skip
//! measurements, the exports and render that a measurement draws (P37 S3b), and the catalog rows.
//! Each check compares whole records or exact values, so a dropped guard or a changed record fails
//! where it happens. The wire helpers are in `support/image_wire.rs`.

use serde_json::{Value, json};

#[path = "support/image_wire.rs"]
mod image_wire;

use image_wire::{
    App, EPSILON, TestResult, app, assert_point, call, content_bytes, content_of, create, history,
    id_of, line_command, point_of, revision_of, snapshot, transact,
};

/// The coordinates that the tests store. They are exact binary fractions, so a stored value reads back
/// unchanged. Atoms a1 to a3 hold A1 to A3 in both instances; a4 holds A4 only where a test stores it.
const A1: [f64; 3] = [1.5, -2.25, 0.125];
const A2: [f64; 3] = [0.5, 0.25, -0.75];
const A3: [f64; 3] = [-7.0, 4.0, 0.0];
const A4: [f64; 3] = [2.0, 3.0, 1.0];

/// The refusal reasons of the measurement commands and of the operations that they constrain.
const INVALID: &str = "measurement_invalid";
const NEEDS_3D: &str = "geometry_needs_3d";
const MIXED_INSTANCES: &str = "geometry_mixed_instances";
const IN_USE: &str = "reference_in_use";
const KIND_MISMATCH: &str = "object_kind_mismatch";
const UNKNOWN_OBJECT: &str = "object_unknown";
const OBJECT_LIMIT: &str = "object_limit";
const ARRANGEMENT_EMPTY: &str = "arrangement_empty_geometry";
const CLIPBOARD_REFERENCE: &str = "clipboard_scene_reference_unsupported";

/// The base document of most tests: atoms a1 to a6 in s1 and a copy s2 moved by (100, 40) pt. a1 to
/// a3 hold coordinates in both instances and a4 holds none. The objects are a line graphic, a centroid
/// of a1 and a2, a line of a1 and a2, a plane of a1 to a3, and a normal of a4 and that plane.
struct Base {
    id: String,
    graphic: String,
    centroid: String,
    line: String,
    plane: String,
    normal: String,
}

/// A basis entry that names atom `atom` of scene instance `instance`.
fn placed(instance: &str, atom: &str) -> Value {
    json!({"instance": instance, "atom": atom})
}

/// A basis entry that names the object `object`, an ID or a `$N` reference.
fn object_entry(object: &str) -> Value {
    json!({"object": object})
}

/// The basis of the atoms `atoms` of instance s1, in order.
fn on_atoms(atoms: &[&str]) -> Value {
    Value::Array(atoms.iter().map(|atom| placed("s1", atom)).collect())
}

/// The `add_geometry` command for an object of kind `kind` on `basis`.
fn geometry(kind: &str, basis: Value) -> Value {
    json!({"op": "add_geometry", "geometry": kind, "basis": basis})
}

/// The `add_measurement` command of kind `kind` on `basis`, with the default label offset and colour.
fn measure(kind: &str, basis: Value) -> Value {
    json!({"op": "add_measurement", "measurement": kind, "basis": basis})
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
                command["bond_to"] = json!({"atom": format!("${}", index - 1), "order": "single"});
            }
            command
        })
        .collect();
    Value::Array(commands)
}

/// A new document whose only placement holds `chain(count)`.
fn chain_document(application: &App, count: usize) -> TestResult<String> {
    let id = create(application)?;
    accepted(application, &id, chain(count))?;
    Ok(id)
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

/// The IDs of every measurement of `view`, in scene order.
fn measurement_ids(view: &Value) -> TestResult<Vec<String>> {
    ids_where(view, |object| object["kind"] == "measurement")
}

/// The stored record of the scene object `id` in `view`.
fn record_of(view: &Value, id: &str) -> TestResult<Value> {
    scene_objects(view)?
        .iter()
        .find(|object| object["id"] == id)
        .cloned()
        .ok_or_else(|| format!("no scene object {id} in the view").into())
}

/// The records of kind `kind` in `after` whose IDs `before` does not hold, in scene order.
fn new_records(before: &Value, after: &Value, kind: &str) -> TestResult<Vec<Value>> {
    let old = ids_where(before, |object| object["kind"] == kind)?;
    let mut fresh = Vec::new();
    for record in scene_objects(after)? {
        if record["kind"] == kind && !old.contains(&id_of(record)?) {
            fresh.push(record.clone());
        }
    }
    Ok(fresh)
}

/// The ID of the one geometry object of kind `geometry` whose basis is `basis`.
fn object_with_basis(view: &Value, geometry: &str, basis: &Value) -> TestResult<String> {
    only_id(view, geometry, |object| {
        object["kind"] == "geometry" && object["geometry"] == geometry && object["basis"] == *basis
    })
}

/// The measurement of `inspection`, a `document.geometry_inspect` reply, that has ID `id`.
fn measurement_item<'a>(inspection: &'a Value, id: &str) -> TestResult<&'a Value> {
    let items = inspection["result"]["measurements"]
        .as_array()
        .ok_or("the inspection lists no measurements")?;
    items
        .iter()
        .find(|item| item["id"] == id)
        .ok_or_else(|| format!("no measurement {id} in the inspection: {inspection}").into())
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

/// The left, top, right and bottom edges in pt of the box `{x, y, width, height}`.
fn edges_of(boxed: &Value) -> TestResult<(f64, f64, f64, f64)> {
    let left = number_of(boxed, "x")?;
    let top = number_of(boxed, "y")?;
    Ok((
        left,
        top,
        left + number_of(boxed, "width")?,
        top + number_of(boxed, "height")?,
    ))
}

/// The x and y in pt of each placed atom of instance `instance`, by atom ID.
fn positions_of(
    view: &Value,
    instance: &str,
) -> TestResult<std::collections::BTreeMap<String, (f64, f64)>> {
    let instances = view["document"]["scene"]["instances"]
        .as_array()
        .ok_or("the view lists no instances")?;
    let mut positions = std::collections::BTreeMap::new();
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

/// The serial of a canonical identifier, such as 12 for `s12` or `a12`.
fn serial_of(id: &str) -> TestResult<u32> {
    let digits = id
        .get(1..)
        .ok_or_else(|| format!("{id} is not a canonical identifier"))?;
    Ok(digits.parse::<u32>()?)
}

/// The refusal message of `reply`.
fn message_of(reply: &Value) -> TestResult<String> {
    let message = reply["diagnostics"][0]["message"]
        .as_str()
        .ok_or_else(|| format!("the refusal has no message: {reply}"))?;
    Ok(message.to_owned())
}

/// The objects of the base document, with their IDs.
fn base_document(application: &App) -> TestResult<Base> {
    let id = chain_document(application, 6)?;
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
            geometry("plane", on_atoms(&["a1", "a2", "a3"])),
            geometry("normal", json!([placed("s1", "a4"), object_entry("$2")])),
        ]),
    )?;
    let view = snapshot(application, &id)?;
    Ok(Base {
        graphic: kind_id(&view, "graphic")?,
        centroid: only_id(&view, "centroid", |object| {
            object["kind"] == "geometry" && object["geometry"] == "centroid"
        })?,
        line: only_id(&view, "line", |object| {
            object["kind"] == "geometry" && object["geometry"] == "line"
        })?,
        plane: only_id(&view, "plane", |object| {
            object["kind"] == "geometry" && object["geometry"] == "plane"
        })?,
        normal: only_id(&view, "normal", |object| {
            object["kind"] == "geometry" && object["geometry"] == "normal"
        })?,
        id,
    })
}

/// One request through `document.export`, repeated with the loss digest when the first reply asks for
/// consent to the losses it reports.
fn export_accepting_losses(application: &App, parameters: Value) -> TestResult<Value> {
    let first = call(application, "document.export", parameters.clone())?;
    if first["diagnostics"][0]["code"] != "loss_consent_required" {
        return Ok(first);
    }
    let mut consented = parameters;
    consented["accepted_losses"] = first["diagnostics"][0]["details"]["loss_digest"].clone();
    call(application, "document.export", consented)
}

/// The parameters of `document.export` for `format` and document `id`, with `region` when one is given.
fn export_parameters(format: &str, id: &str, region: Option<Value>) -> Value {
    let mut parameters = match format {
        "mol" | "sdf" => json!({"format": format, "records": [{"document_id": id}]}),
        "smiles" => json!({"format": "smiles", "style": "recorded", "document_id": id}),
        other => json!({"format": other, "document_id": id}),
    };
    if let Some(region) = region {
        parameters["region"] = region;
    }
    parameters
}

/// The SVG, PNG and PDF replies of document `id`, with the losses that each reply reports accepted.
fn exports_of(application: &App, id: &str) -> TestResult<Vec<Value>> {
    let mut replies = Vec::new();
    for format in ["svg", "png", "pdf"] {
        replies.push(export_accepting_losses(
            application,
            export_parameters(format, id, None),
        )?);
    }
    Ok(replies)
}

/// The content and loss report of each export reply, which are what an output is judged by. A reply's
/// request ID is left out, because each request has its own.
fn fingerprints(replies: &[Value]) -> Vec<(Value, Value)> {
    replies
        .iter()
        .map(|reply| {
            (
                reply["result"]["content"].clone(),
                reply["loss_report"].clone(),
            )
        })
        .collect()
}

/// The `scene_object` losses of an export reply's loss report.
fn scene_object_losses(reply: &Value) -> TestResult<Vec<Value>> {
    let losses = reply["loss_report"]
        .as_array()
        .ok_or("the export reply has no loss_report")?;
    Ok(losses
        .iter()
        .filter(|loss| loss["feature"] == "scene_object")
        .cloned()
        .collect())
}

/// The loss path that a format reports for the scene object `object`: the record path for MOL and SDF,
/// the document path for the others.
fn source_path(format: &str, object: &str) -> String {
    match format {
        "mol" | "sdf" => format!("records[1].scene.objects[{object}]"),
        _ => format!("document.scene.objects[{object}]"),
    }
}

/// `render.scene` of document `id`, as its result, which must be accepted.
fn render_of(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(application, "render.scene", json!({"document_id": id}))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply["result"].clone())
}

/// Whether any page list of a `render.scene` result (`members`, `crossing` or `off_grid`) names the
/// object `id`.
fn page_lists_object(pages: &Value, id: &str) -> TestResult<bool> {
    let cells = pages["cells"]
        .as_array()
        .ok_or("render.scene lists no page cells")?;
    let mut lists: Vec<&Value> = vec![&pages["off_grid"]];
    for cell in cells {
        lists.push(&cell["members"]);
        lists.push(&cell["crossing"]);
    }
    Ok(lists.iter().any(|units| {
        units
            .as_array()
            .is_some_and(|units| units.iter().any(|unit| unit["object"] == id))
    }))
}

/// Sends `parameters_json` for `operation` as raw request text, so that a number outside `f64` reaches the
/// boundary as written, and returns the JSON reply.
fn send_raw(
    application: &App,
    request_id: &str,
    operation: &str,
    parameters_json: &str,
) -> TestResult<Value> {
    let request = format!(
        r#"{{"contract":1,"request_id":"{request_id}","profile":"preserve-semantics","operation":"{operation}","parameters":{parameters_json}}}"#
    );
    Ok(serde_json::to_value(
        application.execute(request.as_bytes()),
    )?)
}

#[test]
fn add_stores_the_documented_view_and_defaults() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 3)?;
    let before = snapshot(&application, &id)?;
    accepted(
        &application,
        &id,
        json!([measure("distance", on_atoms(&["a1", "a2"]))]),
    )?;
    let after = snapshot(&application, &id)?;
    let measurement = kind_id(&after, "measurement")?;
    assert_eq!(
        record_of(&after, &measurement)?,
        json!({
            "kind": "measurement",
            "id": measurement,
            "parent": null,
            "measurement": "distance",
            "basis": [placed("s1", "a1"), placed("s1", "a2")],
            "label_offset": {"dx": 0.0, "dy": 0.0},
            "color": null,
        }),
        "the view has exactly its keys, with the default label offset and no colour"
    );
    assert_eq!(
        after["document"]["scene"]["references"], before["document"]["scene"]["references"],
        "a measurement is never a scene reference"
    );
    Ok(())
}

#[test]
fn add_places_a_measurement_in_its_group_at_the_given_index() -> TestResult {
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
            "op": "add_measurement",
            "measurement": "distance",
            "basis": on_atoms(&["a1", "a2"]),
            "parent": group,
            "index": 0,
        }]),
    )?;
    let view = snapshot(&application, &id)?;
    let measurement = kind_id(&view, "measurement")?;
    assert_eq!(
        record_of(&view, &measurement)?["parent"],
        group.as_str(),
        "the measurement records its group"
    );
    let mut expected = vec![measurement];
    expected.extend(before_children);
    assert_eq!(
        children_of(&view, &group)?,
        expected,
        "index 0 places the measurement first in its group"
    );
    Ok(())
}

#[test]
fn add_accepts_every_form_and_keeps_the_basis_order() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    set_xyz(&application, &base.id, "s1", &[("a4", Some(A4))])?;
    set_xyz(&application, &base.id, "s2", &[("a4", Some(A4))])?;
    accepted(
        &application,
        &base.id,
        json!([
            geometry("line", on_atoms(&["a3", "a4"])),
            geometry("plane", on_atoms(&["a2", "a3", "a4"])),
        ]),
    )?;
    let view = snapshot(&application, &base.id)?;
    let second_line = object_with_basis(&view, "line", &on_atoms(&["a3", "a4"]))?;
    let second_plane = object_with_basis(&view, "plane", &on_atoms(&["a2", "a3", "a4"]))?;
    let forms = [
        ("distance", "two points", on_atoms(&["a1", "a2"])),
        (
            "distance",
            "a point and a line",
            json!([placed("s1", "a3"), object_entry(&base.line)]),
        ),
        (
            "distance",
            "a point and a plane",
            json!([placed("s1", "a4"), object_entry(&base.plane)]),
        ),
        (
            "distance",
            "a centroid and a point",
            json!([object_entry(&base.centroid), placed("s1", "a3")]),
        ),
        ("angle", "a vertex", on_atoms(&["a1", "a2", "a3"])),
        (
            "angle",
            "two lines",
            json!([object_entry(&base.line), object_entry(&second_line)]),
        ),
        (
            "angle",
            "a line and a plane",
            json!([object_entry(&base.line), object_entry(&base.plane)]),
        ),
        (
            "angle",
            "two planes",
            json!([object_entry(&base.plane), object_entry(&second_plane)]),
        ),
        (
            "dihedral",
            "four points",
            on_atoms(&["a1", "a2", "a3", "a4"]),
        ),
    ];
    for (kind, label, basis) in forms {
        let before = snapshot(&application, &base.id)?;
        accepted(
            &application,
            &base.id,
            json!([measure(kind, basis.clone())]),
        )?;
        let after = snapshot(&application, &base.id)?;
        let created = new_records(&before, &after, "measurement")?;
        let [record] = created.as_slice() else {
            return Err(format!(
                "{label}: one measurement is expected, found {}",
                created.len()
            )
            .into());
        };
        assert_eq!(record["measurement"], kind, "{label}: {record}");
        assert_eq!(
            record["basis"], basis,
            "{label}: the basis keeps its order: {record}"
        );
    }
    Ok(())
}

#[test]
fn a_centroid_named_by_its_command_index_is_a_valid_point() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = snapshot(&application, &base.id)?;
    accepted(
        &application,
        &base.id,
        json!([
            geometry("centroid", on_atoms(&["a3", "a4"])),
            measure("distance", json!([object_entry("$0"), placed("s1", "a1")])),
        ]),
    )?;
    let after = snapshot(&application, &base.id)?;
    let centroids = new_records(&before, &after, "geometry")?;
    let [centroid] = centroids.as_slice() else {
        return Err(format!("one centroid is expected: {after}").into());
    };
    let created = new_records(&before, &after, "measurement")?;
    let [record] = created.as_slice() else {
        return Err(format!("one measurement is expected: {after}").into());
    };
    assert_eq!(
        record["basis"],
        json!([object_entry(&id_of(centroid)?), placed("s1", "a1")]),
        "the measurement rests on the centroid created earlier in its transaction: {record}"
    );
    Ok(())
}

#[test]
fn refusals_name_measurement_invalid_for_arity_roles_and_references() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    accepted(
        &application,
        &base.id,
        json!([measure("distance", on_atoms(&["a5", "a6"]))]),
    )?;
    let existing = kind_id(&snapshot(&application, &base.id)?, "measurement")?;
    let before = state(&snapshot(&application, &base.id)?);
    let rows = [
        (
            "a distance with one entry",
            json!([measure("distance", on_atoms(&["a1"]))]),
            INVALID,
            0,
        ),
        (
            "a distance with three entries",
            json!([measure("distance", on_atoms(&["a1", "a2", "a3"]))]),
            INVALID,
            0,
        ),
        (
            "an angle with one entry",
            json!([measure("angle", on_atoms(&["a1"]))]),
            INVALID,
            0,
        ),
        (
            "an angle with four entries",
            json!([measure("angle", on_atoms(&["a1", "a2", "a3", "a4"]))]),
            INVALID,
            0,
        ),
        (
            "a dihedral with three entries",
            json!([measure("dihedral", on_atoms(&["a1", "a2", "a3"]))]),
            INVALID,
            0,
        ),
        (
            "a dihedral with five entries",
            json!([measure(
                "dihedral",
                on_atoms(&["a1", "a2", "a3", "a4", "a5"])
            )]),
            INVALID,
            0,
        ),
        (
            "an angle between two points",
            json!([measure("angle", on_atoms(&["a1", "a2"]))]),
            INVALID,
            0,
        ),
        (
            "an angle from a point to a line",
            json!([measure(
                "angle",
                json!([placed("s1", "a1"), object_entry(&base.line)])
            )]),
            INVALID,
            0,
        ),
        (
            "a distance from a line to a point",
            json!([measure(
                "distance",
                json!([object_entry(&base.line), placed("s1", "a3")])
            )]),
            INVALID,
            0,
        ),
        (
            "a distance from a plane to a line",
            json!([measure(
                "distance",
                json!([object_entry(&base.plane), object_entry(&base.line)])
            )]),
            INVALID,
            0,
        ),
        (
            "a dihedral with a line entry",
            json!([measure(
                "dihedral",
                json!([
                    placed("s1", "a1"),
                    placed("s1", "a2"),
                    object_entry(&base.line),
                    placed("s1", "a4"),
                ])
            )]),
            INVALID,
            0,
        ),
        (
            "a normal as a point",
            json!([measure(
                "distance",
                json!([object_entry(&base.normal), placed("s1", "a1")])
            )]),
            INVALID,
            0,
        ),
        (
            "a graphic as an object entry",
            json!([measure(
                "distance",
                json!([object_entry(&base.graphic), placed("s1", "a3")])
            )]),
            INVALID,
            0,
        ),
        (
            "a measurement as a basis entry",
            json!([measure(
                "distance",
                json!([object_entry(&existing), placed("s1", "a3")])
            )]),
            INVALID,
            0,
        ),
        (
            "an unknown instance",
            json!([measure(
                "distance",
                json!([placed("s9", "a1"), placed("s1", "a2")])
            )]),
            INVALID,
            0,
        ),
        (
            "an unknown atom",
            json!([measure("distance", on_atoms(&["a1", "a99"]))]),
            INVALID,
            0,
        ),
        (
            "an unknown object",
            json!([measure(
                "distance",
                json!([object_entry("s99"), placed("s1", "a2")])
            )]),
            INVALID,
            0,
        ),
        (
            "the same entry twice",
            json!([measure("distance", on_atoms(&["a1", "a1"]))]),
            INVALID,
            0,
        ),
        (
            "an object entry naming its own command",
            json!([
                geometry("centroid", on_atoms(&["a5", "a6"])),
                measure("distance", json!([object_entry("$1"), placed("s1", "a3")])),
            ]),
            INVALID,
            1,
        ),
        (
            "an object entry naming a later command",
            json!([
                geometry("centroid", on_atoms(&["a5", "a6"])),
                measure("distance", json!([object_entry("$5"), placed("s1", "a3")])),
            ]),
            INVALID,
            1,
        ),
    ];
    for (label, commands, reason, index) in rows {
        let reply = transact(&application, &base.id, commands)?;
        assert_refused(&reply, label, reason, Some(index));
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "{label}: a refused command changes nothing: {reply}"
        );
    }
    Ok(())
}

#[test]
fn an_atom_named_twice_after_resolution_is_a_duplicate() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    let before = state(&snapshot(&application, &id)?);
    let reply = transact(
        &application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 500, "y": 0}},
            measure("distance", json!([placed("s1", "$0"), placed("s1", "$0")])),
        ]),
    )?;
    assert_refused(
        &reply,
        "the same atom twice after resolution",
        INVALID,
        Some(1),
    );
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "a refused duplicate leaves the atom it would follow uncreated: {reply}"
    );
    Ok(())
}

#[test]
fn label_offset_and_colour_bounds_are_enforced() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = state(&snapshot(&application, &base.id)?);
    let rows = [
        (
            "a label offset of 1000.5 pt in dx",
            json!([with(
                measure("distance", on_atoms(&["a1", "a2"])),
                "label_offset",
                json!({"dx": 1000.5, "dy": 0}),
            )]),
            INVALID,
            0,
        ),
        (
            "a label offset of -1000.5 pt in dy",
            json!([with(
                measure("distance", on_atoms(&["a1", "a2"])),
                "label_offset",
                json!({"dx": 0, "dy": -1000.5}),
            )]),
            INVALID,
            0,
        ),
        (
            "a lower-case colour",
            json!([with(
                measure("distance", on_atoms(&["a1", "a2"])),
                "color",
                json!("#ff0000"),
            )]),
            INVALID,
            0,
        ),
        (
            "a colour name",
            json!([with(
                measure("distance", on_atoms(&["a1", "a2"])),
                "color",
                json!("red"),
            )]),
            INVALID,
            0,
        ),
        (
            "a short colour",
            json!([with(
                measure("distance", on_atoms(&["a1", "a2"])),
                "color",
                json!("#FF00"),
            )]),
            INVALID,
            0,
        ),
    ];
    for (label, commands, reason, index) in rows {
        let reply = transact(&application, &base.id, commands)?;
        assert_refused(&reply, label, reason, Some(index));
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "{label}: a refused command changes nothing: {reply}"
        );
    }
    let offset_limit = with(
        measure("distance", on_atoms(&["a1", "a2"])),
        "label_offset",
        json!({"dx": 1000, "dy": -1000}),
    );
    accepted(
        &application,
        &base.id,
        json!([with(offset_limit, "color", json!("#FF0000"))]),
    )?;
    let view = snapshot(&application, &base.id)?;
    let measurement = kind_id(&view, "measurement")?;
    let record = record_of(&view, &measurement)?;
    assert_eq!(
        record["label_offset"],
        json!({"dx": 1000.0, "dy": -1000.0}),
        "the largest offset on both axes is accepted and stored: {record}"
    );
    assert_eq!(
        record["color"], "#FF0000",
        "an upper-case colour is accepted and stored: {record}"
    );
    Ok(())
}

/// A number outside the float range is not JSON that the protocol reads, so the whole request is a
/// `malformed_request` (contract: "Not JSON"), which names no command.
#[test]
fn a_label_offset_outside_the_float_range_is_a_malformed_request() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = state(&snapshot(&application, &base.id)?);
    let parameters = format!(
        r#"{{"document_id":"{}","expected_revision":{},"commands":[{{"op":"add_measurement","measurement":"distance","basis":[{{"instance":"s1","atom":"a1"}},{{"instance":"s1","atom":"a2"}}],"label_offset":{{"dx":1e400,"dy":0}}}}]}}"#,
        base.id,
        revision_of(&snapshot(&application, &base.id)?)?
    );
    let reply = send_raw(
        &application,
        "raw-label-offset",
        "document.transaction",
        &parameters,
    )?;
    assert_eq!(reply["outcome"], "error", "{reply}");
    let diagnostic = &reply["diagnostics"][0];
    assert_eq!(diagnostic["code"], "malformed_request", "{reply}");
    assert!(
        diagnostic["details"].get("command_index").is_none(),
        "no command is named: {reply}"
    );
    assert_eq!(
        state(&snapshot(&application, &base.id)?),
        before,
        "a request that does not parse changes nothing: {reply}"
    );
    Ok(())
}

#[test]
fn malformed_measurement_bodies_are_invalid_requests() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    accepted(
        &application,
        &base.id,
        json!([measure("distance", on_atoms(&["a5", "a6"]))]),
    )?;
    let measurement = kind_id(&snapshot(&application, &base.id)?, "measurement")?;
    let before = state(&snapshot(&application, &base.id)?);
    let bodies = [
        json!({"op": "add_measurement", "measurement": "torsion", "basis": on_atoms(&["a1", "a2"])}),
        json!({"op": "add_measurement", "measurement": "distance"}),
        with(
            measure("distance", on_atoms(&["a1", "a2"])),
            "value",
            json!(1.0),
        ),
        with(
            measure("distance", on_atoms(&["a1", "a2"])),
            "label_offset",
            Value::Null,
        ),
        with(
            measure("distance", on_atoms(&["a1", "a2"])),
            "color",
            json!(5),
        ),
        json!({"op": "update_measurement", "object": measurement, "basis": on_atoms(&["a3", "a4"])}),
        json!({"op": "update_measurement", "object": measurement, "measurement": "angle"}),
        json!({"op": "update_measurement", "object": measurement, "label_offset": Value::Null}),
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
fn dihedral_and_plane_measurements_need_stored_coordinates_at_add_time() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = state(&snapshot(&application, &base.id)?);
    let rows = [
        (
            "a dihedral with an atom that has no coordinates",
            json!([measure("dihedral", on_atoms(&["a1", "a2", "a3", "a4"]))]),
            NEEDS_3D,
            0,
        ),
        (
            "a plane distance from an atom that has no coordinates",
            json!([measure(
                "distance",
                json!([placed("s1", "a4"), object_entry(&base.plane)])
            )]),
            NEEDS_3D,
            0,
        ),
        (
            "a dihedral across instances with a missing coordinate",
            json!([measure(
                "dihedral",
                json!([
                    placed("s1", "a1"),
                    placed("s1", "a2"),
                    placed("s1", "a3"),
                    placed("s2", "a4"),
                ])
            )]),
            NEEDS_3D,
            0,
        ),
        (
            "a dihedral with three entries and a missing coordinate",
            json!([measure("dihedral", on_atoms(&["a1", "a2", "a4"]))]),
            INVALID,
            0,
        ),
    ];
    for (label, commands, reason, index) in rows {
        let reply = transact(&application, &base.id, commands)?;
        assert_refused(&reply, label, reason, Some(index));
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "{label}: a refused command changes nothing: {reply}"
        );
    }
    accepted(
        &application,
        &base.id,
        json!([measure("distance", on_atoms(&["a4", "a1"]))]),
    )?;
    Ok(())
}

#[test]
fn three_dimensional_bases_stay_in_one_instance() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    set_xyz(&application, &base.id, "s1", &[("a4", Some(A4))])?;
    set_xyz(&application, &base.id, "s2", &[("a4", Some(A4))])?;
    let before = state(&snapshot(&application, &base.id)?);
    let rows = [
        (
            "a dihedral across two instances",
            json!([measure(
                "dihedral",
                json!([
                    placed("s1", "a1"),
                    placed("s1", "a2"),
                    placed("s2", "a3"),
                    placed("s2", "a4"),
                ])
            )]),
            MIXED_INSTANCES,
            0,
        ),
        (
            "a plane distance across two instances",
            json!([measure(
                "distance",
                json!([placed("s2", "a4"), object_entry(&base.plane)])
            )]),
            MIXED_INSTANCES,
            0,
        ),
    ];
    for (label, commands, reason, index) in rows {
        let reply = transact(&application, &base.id, commands)?;
        assert_refused(&reply, label, reason, Some(index));
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "{label}: a refused command changes nothing: {reply}"
        );
    }
    accepted(
        &application,
        &base.id,
        json!([
            measure("distance", json!([placed("s1", "a1"), placed("s2", "a1")])),
            measure(
                "dihedral",
                json!([
                    placed("s2", "a1"),
                    placed("s2", "a2"),
                    placed("s2", "a3"),
                    placed("s2", "a4"),
                ])
            ),
        ]),
    )?;
    let view = snapshot(&application, &base.id)?;
    assert_eq!(
        measurement_ids(&view)?.len(),
        2,
        "a two-dimensional distance across instances and a dihedral in one instance are stored: {view}"
    );
    Ok(())
}

#[test]
fn update_changes_only_the_given_keys_and_null_clears_the_colour() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    accepted(
        &application,
        &base.id,
        json!([with(
            with(
                measure("distance", on_atoms(&["a1", "a2"])),
                "label_offset",
                json!({"dx": 2.5, "dy": -1.0}),
            ),
            "color",
            json!("#00FF00"),
        )]),
    )?;
    let view = snapshot(&application, &base.id)?;
    let measurement = kind_id(&view, "measurement")?;
    let original = record_of(&view, &measurement)?;
    assert_eq!(original["color"], "#00FF00", "{original}");

    accepted(
        &application,
        &base.id,
        json!([{"op": "update_measurement", "object": measurement, "label_offset": {"dx": 4.0, "dy": 0.5}}]),
    )?;
    let moved = record_of(&snapshot(&application, &base.id)?, &measurement)?;
    assert_eq!(
        moved["label_offset"],
        json!({"dx": 4.0, "dy": 0.5}),
        "the label offset changes: {moved}"
    );
    assert_eq!(
        moved["color"], "#00FF00",
        "an absent colour is kept: {moved}"
    );
    assert_eq!(
        moved["basis"], original["basis"],
        "the basis is kept: {moved}"
    );
    assert_eq!(
        moved["measurement"], original["measurement"],
        "the kind is kept: {moved}"
    );

    accepted(
        &application,
        &base.id,
        json!([{"op": "update_measurement", "object": measurement, "color": "#FF0000"}]),
    )?;
    let recoloured = record_of(&snapshot(&application, &base.id)?, &measurement)?;
    assert_eq!(
        recoloured["color"], "#FF0000",
        "the colour changes: {recoloured}"
    );
    assert_eq!(
        recoloured["label_offset"],
        json!({"dx": 4.0, "dy": 0.5}),
        "an absent offset is kept: {recoloured}"
    );

    accepted(
        &application,
        &base.id,
        json!([{"op": "update_measurement", "object": measurement, "color": null}]),
    )?;
    let cleared = record_of(&snapshot(&application, &base.id)?, &measurement)?;
    assert_eq!(
        cleared["color"],
        Value::Null,
        "null restores the default colour: {cleared}"
    );
    assert_eq!(
        cleared["label_offset"],
        json!({"dx": 4.0, "dy": 0.5}),
        "the offset is still kept: {cleared}"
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
        json!([measure("distance", on_atoms(&["a1", "a2"]))]),
    )?;
    let measurement = kind_id(&snapshot(&application, &base.id)?, "measurement")?;
    accepted(
        &application,
        &base.id,
        json!([{"op": "update_measurement", "object": measurement, "color": "#FF0000"}]),
    )?;
    history(&application, &base.id, "history.undo")?;
    let steady = snapshot(&application, &base.id)?;
    let reply = transact(
        &application,
        &base.id,
        json!([{"op": "update_measurement", "object": measurement, "label_offset": {"dx": 0.0, "dy": 0.0}, "color": null}]),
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
        record_of(&snapshot(&application, &base.id)?, &measurement)?["color"],
        "#FF0000",
        "redo still applies the colour that undo removed"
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
        json!([measure("distance", on_atoms(&["a1", "a2"]))]),
    )?;
    let measurement = kind_id(&snapshot(&application, &base.id)?, "measurement")?;
    let before = state(&snapshot(&application, &base.id)?);
    let rows = [
        (
            "a label offset past the bound",
            json!([{"op": "update_measurement", "object": measurement, "label_offset": {"dx": 1000.5, "dy": 0}}]),
            INVALID,
        ),
        (
            "a colour name",
            json!([{"op": "update_measurement", "object": measurement, "color": "red"}]),
            INVALID,
        ),
        (
            "a centroid",
            json!([{"op": "update_measurement", "object": base.centroid, "color": "#FF0000"}]),
            KIND_MISMATCH,
        ),
        (
            "a graphic",
            json!([{"op": "update_measurement", "object": base.graphic, "color": "#FF0000"}]),
            KIND_MISMATCH,
        ),
        (
            "an unknown object",
            json!([{"op": "update_measurement", "object": "s99", "color": "#FF0000"}]),
            UNKNOWN_OBJECT,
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
    let base = base_document(&application)?;
    set_xyz(&application, &base.id, "s1", &[("a4", Some(A4))])?;
    accepted(
        &application,
        &base.id,
        json!([
            measure("distance", on_atoms(&["a5", "a6"])),
            measure("distance", json!([placed("s2", "a1"), placed("s2", "a2")])),
            measure(
                "distance",
                json!([object_entry(&base.centroid), placed("s1", "a3")])
            ),
            measure("dihedral", on_atoms(&["a1", "a2", "a3", "a4"])),
        ]),
    )?;
    let view = snapshot(&application, &base.id)?;
    let ids = measurement_ids(&view)?;
    let [free, _instance, _object, dihedral] = ids.as_slice() else {
        return Err(format!("four measurements are expected: {view}").into());
    };
    let before = state(&view);
    let rows = [
        (
            "a basis atom of a distance",
            json!([{"op": "delete_atoms", "atoms": ["a5"]}]),
        ),
        (
            "the instance of a basis placement",
            json!([{"op": "delete_instance", "instance": "s2"}]),
        ),
        (
            "a basis object with its dependent, subtree",
            json!([{"op": "delete_objects", "objects": [base.centroid], "mode": "subtree"}]),
        ),
        (
            "a basis object alone",
            json!([{"op": "delete_objects", "objects": [base.centroid], "mode": "object_only"}]),
        ),
        (
            "a basis atom before the measurement that rests on it",
            json!([
                {"op": "delete_atoms", "atoms": ["a5"]},
                {"op": "delete_objects", "objects": [free], "mode": "object_only"},
            ]),
        ),
    ];
    for (label, commands) in rows {
        let reply = transact(&application, &base.id, commands)?;
        assert_refused(&reply, label, IN_USE, Some(0));
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "{label}: the refused deletion changes nothing: {reply}"
        );
    }

    accepted(
        &application,
        &base.id,
        json!([
            {"op": "delete_objects", "objects": [free], "mode": "object_only"},
            {"op": "delete_atoms", "atoms": ["a5"]},
        ]),
    )?;
    let gone = snapshot(&application, &base.id)?;
    assert!(
        !atom_ids(&gone)?.contains(&"a5".to_owned()),
        "a5 is deleted in the same transaction"
    );
    assert!(
        !measurement_ids(&gone)?.contains(free),
        "the measurement is deleted in the same transaction"
    );

    let dihedral_before = record_of(&snapshot(&application, &base.id)?, dihedral)?;
    set_xyz(&application, &base.id, "s1", &[("a4", None)])?;
    assert_eq!(
        record_of(&snapshot(&application, &base.id)?, dihedral)?,
        dihedral_before,
        "clearing a basis atom's coordinate is a state change, and the record stays as it was"
    );
    Ok(())
}

#[test]
fn undo_and_redo_restore_each_measurement_edit_exactly() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    let before = snapshot(&application, &base.id)?;
    accepted(
        &application,
        &base.id,
        json!([with(
            with(
                measure("distance", on_atoms(&["a1", "a2"])),
                "label_offset",
                json!({"dx": 1.0, "dy": 2.0}),
            ),
            "color",
            json!("#0000FF"),
        )]),
    )?;
    let added = snapshot(&application, &base.id)?;
    history(&application, &base.id, "history.undo")?;
    assert_eq!(
        content(&snapshot(&application, &base.id)?),
        content(&before),
        "undo removes the measurement and restores the document"
    );
    history(&application, &base.id, "history.redo")?;
    assert_eq!(
        content(&snapshot(&application, &base.id)?),
        content(&added),
        "redo restores the measurement exactly as the add stored it"
    );

    let measurement = kind_id(&added, "measurement")?;
    accepted(
        &application,
        &base.id,
        json!([{"op": "update_measurement", "object": measurement, "label_offset": {"dx": 3.0, "dy": 1.0}, "color": "#00FF00"}]),
    )?;
    let updated = snapshot(&application, &base.id)?;
    history(&application, &base.id, "history.undo")?;
    assert_eq!(
        content(&snapshot(&application, &base.id)?),
        content(&added),
        "undo restores the label offset that the update replaced"
    );
    history(&application, &base.id, "history.redo")?;
    assert_eq!(
        content(&snapshot(&application, &base.id)?),
        content(&updated),
        "redo restores the updated label offset"
    );

    accepted(
        &application,
        &base.id,
        json!([{"op": "delete_objects", "objects": [measurement], "mode": "object_only"}]),
    )?;
    history(&application, &base.id, "history.undo")?;
    assert_eq!(
        record_of(&snapshot(&application, &base.id)?, &measurement)?,
        record_of(&updated, &measurement)?,
        "undo of the deletion restores the measurement record exactly"
    );

    accepted(
        &application,
        &base.id,
        json!([measure("distance", on_atoms(&["a3", "a4"]))]),
    )?;
    let ids = measurement_ids(&snapshot(&application, &base.id)?)?;
    let [_, second] = ids.as_slice() else {
        return Err("two measurements are expected after the second add".into());
    };
    accepted(
        &application,
        &base.id,
        json!([{"op": "group", "objects": [base.graphic, second]}]),
    )?;
    let grouped = snapshot(&application, &base.id)?;
    let group = kind_id(&grouped, "group")?;
    accepted(
        &application,
        &base.id,
        json!([{"op": "delete_objects", "objects": [group], "mode": "subtree"}]),
    )?;
    history(&application, &base.id, "history.undo")?;
    assert_eq!(
        content(&snapshot(&application, &base.id)?),
        content(&grouped),
        "undo of a subtree deletion restores the group and the measurement inside it"
    );
    Ok(())
}

#[test]
fn save_as_copy_keeps_the_measurement_id_and_fields() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    accepted(
        &application,
        &base.id,
        json!([with(
            with(
                measure("distance", on_atoms(&["a1", "a2"])),
                "label_offset",
                json!({"dx": -2.0, "dy": 3.5}),
            ),
            "color",
            json!("#0000FF"),
        )]),
    )?;
    let before = snapshot(&application, &base.id)?;
    let original = record_of(&before, &kind_id(&before, "measurement")?)?;
    let copied = application.save_as(
        &base.id,
        Some("measurement-save-as"),
        revision_of(&before)?,
        None,
    )?;
    let copy_id = copied.copy.document.id.clone();
    assert_ne!(copy_id, base.id, "the copy is a new document");
    drop(application);

    let reopened = app(directory.path());
    let stored = snapshot(&reopened, &copy_id)?;
    let original_id = text_of(&original, "id")?;
    assert_eq!(
        record_of(&stored, &original_id)?,
        original,
        "the saved copy keeps the measurement with its id, basis, offset and colour"
    );
    Ok(())
}

#[test]
fn scene_clipboard_refuses_a_measurement_by_its_first_basis_entry() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let base = base_document(&application)?;
    accepted(
        &application,
        &base.id,
        json!([measure("distance", on_atoms(&["a1", "a2"]))]),
    )?;
    let measurement = kind_id(&snapshot(&application, &base.id)?, "measurement")?;
    accepted(
        &application,
        &base.id,
        json!([{"op": "group", "objects": [base.graphic, measurement]}]),
    )?;
    let group = kind_id(&snapshot(&application, &base.id)?, "group")?;
    let before = state(&snapshot(&application, &base.id)?);
    let serial = serial_of(&measurement)?;
    for (label, object) in [("the measurement", &measurement), ("the group", &group)] {
        let reply = call(
            &application,
            "document.clipboard_scene_copy",
            json!({"document_id": base.id, "selection": {"objects": [object]}}),
        )?;
        assert_refused(&reply, label, CLIPBOARD_REFERENCE, None);
        let message = message_of(&reply)?;
        let expected =
            format!("SceneReference {{ source: ObjectId({serial}), target: Atom(AtomId(1)) }}");
        assert!(
            message.contains(&expected),
            "{label}: the refusal names the measurement and its first basis entry, {expected}: {message}"
        );
        assert_eq!(
            state(&snapshot(&application, &base.id)?),
            before,
            "{label}: the refused copy changes nothing: {reply}"
        );
    }
    Ok(())
}

/// A page of three cells over one instance: cell 0 holds a1 to a3, and a4 lies far to the right. The
/// document holds a centroid of a1 and a2, which a page copy of cell 0 copies, and a centroid of a1 and
/// a4, which it does not. Returns the document ID and the IDs of those two centroids, in that order. A
/// document with two instances is refused by the page copy (`clipboard_destination_instances`), so no
/// second instance is added here.
fn page_with_two_centroids(application: &App) -> TestResult<(String, String, String)> {
    let id = create(application)?;
    accepted(application, &id, json!([page_grid(3)]))?;
    accepted(application, &id, cell_molecule())?;
    accepted(
        application,
        &id,
        json!([{"op": "add_atom", "element": "C", "position": {"x": 860, "y": 100}}]),
    )?;
    accepted(
        application,
        &id,
        json!([
            geometry("centroid", on_atoms(&["a1", "a2"])),
            geometry("centroid", on_atoms(&["a1", "a4"])),
        ]),
    )?;
    let view = snapshot(application, &id)?;
    let near = object_with_basis(&view, "centroid", &on_atoms(&["a1", "a2"]))?;
    let far = object_with_basis(&view, "centroid", &on_atoms(&["a1", "a4"]))?;
    Ok((id, near, far))
}

#[test]
fn page_duplicate_copies_a_measurement_resting_on_copied_atoms_after_its_geometry() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, near, far) = page_with_two_centroids(&application)?;
    // A label is ink (P37 S3b), and a unit that crosses the printable area of its cell blocks the duplicate. The two
    // labels on cell 0 stay inside the printable area (x 20 to 180) at their default offset: the first, about
    // 72 pt wide around x 73, is x 37 to 109.
    accepted(
        &application,
        &id,
        json!([
            measure("distance", on_atoms(&["a1", "a2"])),
            measure("distance", json!([object_entry(&near), placed("s1", "a3")])),
            // Its basis is the far centroid and a4, neither copied, and its connector and label lie
            // far from cell 0 and cell 1 (a connector to a1 would put ink in both cells, which is a
            // page unit of its own and blocks the duplicate).
            measure("distance", json!([object_entry(&far), placed("s1", "a4")])),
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

    let geometry_copies = new_records(&before, &after, "geometry")?;
    let [centroid] = geometry_copies.as_slice() else {
        return Err(format!("only the centroid on copied atoms is copied: {reply}").into());
    };
    let centroid_id = id_of(centroid)?;
    let copies = new_records(&before, &after, "measurement")?;
    let [first, second] = copies.as_slice() else {
        return Err(format!("two measurements are copied and two are skipped: {reply}").into());
    };
    let first_id = id_of(first)?;
    let second_id = id_of(second)?;
    assert!(
        serial_of(&first_id)? > serial_of(&centroid_id)?
            && serial_of(&second_id)? > serial_of(&centroid_id)?,
        "the measurement copies come after the geometry copy: {reply}"
    );

    let positions = positions_of(&after, "s1")?;
    assert_eq!(first["measurement"], "distance", "{first}");
    let first_atoms = [
        text_of(&first["basis"][0], "atom")?,
        text_of(&first["basis"][1], "atom")?,
    ];
    assert_eq!(first["basis"][0]["instance"], "s1", "{first}");
    assert_eq!(first["basis"][1]["instance"], "s1", "{first}");
    assert_eq!(
        positions.get(&first_atoms[0]).copied(),
        Some((260.0, 60.0)),
        "the first basis entry is the copy of a1: {first}"
    );
    assert_eq!(
        positions.get(&first_atoms[1]).copied(),
        Some((286.0, 75.0)),
        "the second basis entry is the copy of a2: {first}"
    );
    assert_eq!(
        second["basis"][0]["object"], centroid["id"],
        "the copied measurement rests on the copied centroid: {second}"
    );
    let third_atom = text_of(&second["basis"][1], "atom")?;
    assert_eq!(
        positions.get(&third_atom).copied(),
        Some((260.0, 110.0)),
        "the second measurement's atom is the copy of a3: {second}"
    );

    let selected = after["document"]["selection"]["objects"]
        .as_array()
        .ok_or("the selection lists no objects")?;
    assert!(
        !selected.contains(&json!(first_id)) && !selected.contains(&json!(second_id)),
        "the measurement copies are page roots outside the new selection: {after}"
    );
    Ok(())
}

#[test]
fn page_duplicate_skips_a_dihedral_whose_atom_lost_its_coordinate() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accepted(&application, &id, json!([page_grid(2)]))?;
    accepted(&application, &id, cell_molecule())?;
    accepted(
        &application,
        &id,
        json!([{"op": "add_atom", "element": "C", "position": {"x": 60, "y": 130}}]),
    )?;
    set_xyz(
        &application,
        &id,
        "s1",
        &[
            ("a1", Some(A1)),
            ("a2", Some(A2)),
            ("a3", Some(A3)),
            ("a4", Some(A4)),
        ],
    )?;
    accepted(
        &application,
        &id,
        json!([measure("dihedral", on_atoms(&["a1", "a2", "a3", "a4"]))]),
    )?;
    let dihedral = kind_id(&snapshot(&application, &id)?, "measurement")?;
    set_xyz(&application, &id, "s1", &[("a1", None)])?;
    let inspected = call(
        &application,
        "document.geometry_inspect",
        json!({"document_id": id}),
    )?;
    assert_eq!(inspected["outcome"], "ok", "{inspected}");
    let item = measurement_item(&inspected, &dihedral)?;
    assert_eq!(item["d2"]["state"], "not_applicable", "{item}");
    assert_eq!(item["d3"]["state"], "needs_3d", "{item}");

    let before = snapshot(&application, &id)?;
    let reply = call(
        &application,
        "document.page_duplicate",
        json!({"document_id": id, "expected_revision": revision_of(&before)?, "from": 0, "to": 1}),
    )?;
    assert_eq!(
        reply["outcome"], "ok",
        "a dihedral that needs 3D is skipped, not refused: {reply}"
    );
    let after = snapshot(&application, &id)?;
    assert!(
        new_records(&before, &after, "measurement")?.is_empty(),
        "the dihedral is not copied: {reply}"
    );
    assert_eq!(
        new_ids(&atom_ids(&before)?, &atom_ids(&after)?).len(),
        4,
        "a1 to a4 are still copied: {reply}"
    );
    Ok(())
}

/// A page of three cells, cell 0 holding the molecule of `cell_molecule`, cell 1 holding a line with
/// two carbons a4 and a5 and a measurement on `atoms` grouped with the line. Returns the document ID.
fn grouped_measurement_beside_cell_zero(application: &App, atoms: &[&str]) -> TestResult<String> {
    let id = create(application)?;
    accepted(application, &id, json!([page_grid(3)]))?;
    accepted(application, &id, cell_molecule())?;
    accepted(
        application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 260, "y": 100}},
            {"op": "add_atom", "element": "C", "position": {"x": 300, "y": 130}},
            line_command((240.0, 100.0), (390.0, 100.0)),
        ]),
    )?;
    accepted(
        application,
        &id,
        json!([measure("distance", on_atoms(atoms))]),
    )?;
    let view = snapshot(application, &id)?;
    let line = kind_id(&view, "graphic")?;
    let measurement = kind_id(&view, "measurement")?;
    accepted(
        application,
        &id,
        json!([{"op": "group", "objects": [line, measurement]}]),
    )?;
    Ok(id)
}

#[test]
fn page_duplicate_refuses_a_grouped_measurement_that_would_be_copied() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = grouped_measurement_beside_cell_zero(&application, &["a1", "a2"])?;
    let before = snapshot(&application, &id)?;
    for operation in ["document.page_duplicate_plan", "document.page_duplicate"] {
        let reply = call(
            &application,
            operation,
            json!({"document_id": id, "expected_revision": revision_of(&before)?, "from": 0, "to": 2}),
        )?;
        assert_refused(&reply, operation, CLIPBOARD_REFERENCE, None);
    }
    assert_eq!(
        state(&snapshot(&application, &id)?),
        state(&before),
        "a refused duplicate changes no document"
    );
    Ok(())
}

#[test]
fn page_duplicate_ignores_a_grouped_measurement_resting_outside_the_cell() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = grouped_measurement_beside_cell_zero(&application, &["a4", "a5"])?;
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
        new_records(&before, &after, "measurement")?.is_empty(),
        "the grouped measurement on a4 and a5, outside cell 0, is not copied: {reply}"
    );
    Ok(())
}

#[test]
fn moves_and_transforms_leave_a_measurement_record_unchanged() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 4)?;
    accepted(
        &application,
        &id,
        json!([
            line_command((0.0, 50.0), (20.0, 50.0)),
            line_command((50.0, 80.0), (70.0, 80.0)),
        ]),
    )?;
    accepted(
        &application,
        &id,
        json!([measure("distance", on_atoms(&["a1", "a2"]))]),
    )?;
    let view = snapshot(&application, &id)?;
    let measurement = kind_id(&view, "measurement")?;
    let record = record_of(&view, &measurement)?;
    let graphics = ids_where(&view, |object| object["kind"] == "graphic")?;
    let [first, second] = graphics.as_slice() else {
        return Err("two graphics are expected".into());
    };
    let first_before = points_of(&record_of(&view, first)?)?;

    let before = snapshot(&application, &id)?;
    let alone = transact(
        &application,
        &id,
        json!([{"op": "move_objects", "objects": [measurement], "delta": {"x": 5, "y": 5}}]),
    )?;
    assert_eq!(alone["outcome"], "ok", "{alone}");
    assert_eq!(
        alone["document_revision"],
        revision_of(&before)?,
        "a measurement has no points to move, so no revision is added: {alone}"
    );

    accepted(
        &application,
        &id,
        json!([{"op": "move_objects", "objects": [first, second, measurement], "delta": {"x": 5, "y": 5}}]),
    )?;
    let moved = snapshot(&application, &id)?;
    assert_eq!(
        record_of(&moved, &measurement)?,
        record,
        "the move leaves the measurement record unchanged"
    );
    assert_ne!(
        points_of(&record_of(&moved, first)?)?,
        first_before,
        "the graphic next to it moves, so the selection was applied"
    );

    let rotated = points_of(&record_of(&moved, first)?)?;
    accepted(
        &application,
        &id,
        json!([{
            "op": "transform_selection",
            "selection": {"objects": [first, second, measurement]},
            "pivot": {"x": 0, "y": 0},
            "transform": {"type": "rotate", "degrees": 90},
        }]),
    )?;
    let turned = snapshot(&application, &id)?;
    assert_eq!(
        record_of(&turned, &measurement)?,
        record,
        "a rotation leaves the measurement record unchanged"
    );
    assert_ne!(
        points_of(&record_of(&turned, first)?)?,
        rotated,
        "the graphic is rotated, so the transform was applied"
    );
    Ok(())
}

#[test]
fn arrangement_skips_a_measurement_root_and_refuses_a_group_holding_only_measurements() -> TestResult
{
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 4)?;
    accepted(
        &application,
        &id,
        json!([
            line_command((0.0, 50.0), (20.0, 50.0)),
            line_command((50.0, 80.0), (70.0, 80.0)),
            measure("distance", on_atoms(&["a1", "a2"])),
            measure("distance", on_atoms(&["a3", "a4"])),
        ]),
    )?;
    let view = snapshot(&application, &id)?;
    let graphics = ids_where(&view, |object| object["kind"] == "graphic")?;
    let measurements = measurement_ids(&view)?;
    let [first, second] = graphics.as_slice() else {
        return Err("two graphics are expected".into());
    };
    let [near, far] = measurements.as_slice() else {
        return Err("two measurements are expected".into());
    };
    let measurement_before = record_of(&view, near)?;
    accepted(
        &application,
        &id,
        json!([{"op": "arrange_objects", "objects": [first, second, near], "mode": "align_left"}]),
    )?;
    let arranged = snapshot(&application, &id)?;
    assert_eq!(
        record_of(&arranged, near)?,
        measurement_before,
        "an arrangement leaves the measurement record unchanged"
    );
    assert_eq!(
        points_of(&record_of(&arranged, first)?)?,
        vec![(0.0, 50.0), (20.0, 50.0)],
        "the unit that holds the left edge stays in place"
    );
    let moved = points_of(&record_of(&arranged, second)?)?;
    let [start, end] = moved.as_slice() else {
        return Err(format!("the second line keeps two points: {moved:?}").into());
    };
    assert_point(
        "the second line moves its left edge onto the first",
        *start,
        (0.0, 80.0),
    );
    assert_point("the second line keeps its length", *end, (20.0, 80.0));

    accepted(
        &application,
        &id,
        json!([{"op": "group", "objects": [near, far]}]),
    )?;
    let grouped = snapshot(&application, &id)?;
    let group = kind_id(&grouped, "group")?;
    let before = state(&grouped);
    let reply = transact(
        &application,
        &id,
        json!([{"op": "arrange_objects", "objects": [group, first], "mode": "align_left"}]),
    )?;
    assert_refused(
        &reply,
        "a group holding only measurements",
        ARRANGEMENT_EMPTY,
        Some(0),
    );
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "a refused arrangement changes nothing: {reply}"
    );
    Ok(())
}

#[test]
fn selection_scope_lists_a_measurement_without_positions_or_graphics() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 3)?;
    accepted(
        &application,
        &id,
        json!([measure("distance", on_atoms(&["a1", "a2"]))]),
    )?;
    let measurement = kind_id(&snapshot(&application, &id)?, "measurement")?;
    let scope = call(
        &application,
        "document.selection_scope",
        json!({"document_id": id, "selection": {"objects": [measurement]}}),
    )?;
    assert_eq!(scope["outcome"], "ok", "{scope}");
    assert_eq!(
        scope["result"]["effective"]["objects"],
        json!([measurement]),
        "the measurement is listed: {scope}"
    );
    assert_eq!(
        scope["result"]["effective"]["positions"],
        json!([]),
        "a measurement has no positions: {scope}"
    );
    assert_eq!(
        scope["result"]["effective"]["graphics"],
        json!([]),
        "a measurement has no graphics: {scope}"
    );
    Ok(())
}

/// A measurement on a page draws its connector and label (P37 S3b), so the SVG differs and the layout gains one
/// measurement entry, which the page lists as a member of cell 0. The offset (12, -2) puts the 72.04 pt label box
/// inside the printable area (x 48.98 to 121.02), so the losses stay those of the same document without it. The
/// label reaches past the old view box, so the view box must grow to hold it.
#[test]
fn a_measurement_on_a_page_draws_and_adds_no_loss() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accepted(&application, &id, json!([page_grid(2)]))?;
    accepted(&application, &id, cell_molecule())?;
    accepted(
        &application,
        &id,
        json!([line_command((30.0, 150.0), (120.0, 150.0))]),
    )?;
    let before_exports = exports_of(&application, &id)?;
    assert_eq!(
        fingerprints(&exports_of(&application, &id)?),
        fingerprints(&before_exports),
        "exporting an unchanged document twice gives the same content and losses"
    );
    let before_render = render_of(&application, &id)?;

    accepted(
        &application,
        &id,
        json!([with(
            with(
                measure("distance", on_atoms(&["a1", "a2"])),
                "label_offset",
                json!({"dx": 12.0, "dy": -2.0}),
            ),
            "color",
            json!("#0000FF"),
        )]),
    )?;
    let measurement = kind_id(&snapshot(&application, &id)?, "measurement")?;
    let after_exports = exports_of(&application, &id)?;
    let after_render = render_of(&application, &id)?;

    let [svg, png, pdf] = before_exports.as_slice() else {
        return Err("three exports are expected".into());
    };
    let [svg_after, png_after, pdf_after] = after_exports.as_slice() else {
        return Err("three exports are expected after the edit".into());
    };
    let svg_after_text = content_of(svg_after)?;
    assert_ne!(
        svg_after_text,
        content_of(svg)?,
        "the SVG draws the measurement"
    );
    assert!(
        svg_after_text.contains("1.52 \u{00C5} (2D)"),
        "the SVG draws the label of the 30 pt distance: {svg_after}"
    );
    assert_ne!(
        content_bytes(png_after)?,
        content_bytes(png)?,
        "the PNG draws the measurement"
    );
    assert_ne!(
        content_bytes(pdf_after)?,
        content_bytes(pdf)?,
        "the PDF draws the measurement"
    );
    for (reply, earlier) in after_exports.iter().zip(before_exports.iter()) {
        assert_eq!(
            reply["loss_report"], earlier["loss_report"],
            "the loss lists are equal: {reply}"
        );
    }
    let pdf_losses = pdf_after["loss_report"]
        .as_array()
        .ok_or("the PDF export has no loss_report")?;
    assert!(
        pdf_losses
            .iter()
            .all(|loss| loss["feature"] != "pdf_off_grid"),
        "a measurement is no page unit, so it adds no pdf_off_grid loss: {pdf_after}"
    );

    let layout_before = before_render["layout"]["objects"]
        .as_array()
        .ok_or("render.scene lists no layout objects")?;
    let layout_after = after_render["layout"]["objects"]
        .as_array()
        .ok_or("render.scene lists no layout objects")?;
    assert_eq!(
        layout_after.len(),
        layout_before.len() + 1,
        "the layout gains exactly one entry"
    );
    let measurement_layouts = layout_after
        .iter()
        .filter(|object| object["kind"] == "measurement")
        .count();
    assert_eq!(
        measurement_layouts, 1,
        "the layout gains exactly one measurement entry"
    );
    let measurement_layout = layout_after
        .iter()
        .find(|object| object["kind"] == "measurement")
        .ok_or("the layout lists no measurement entry")?;
    let (view_left, view_top, view_right, view_bottom) = edges_of(&after_render["view_box"])?;
    let (left, top, right, bottom) = edges_of(&measurement_layout["box"])?;
    assert!(
        view_left <= left + EPSILON
            && view_top <= top + EPSILON
            && right <= view_right + EPSILON
            && bottom <= view_bottom + EPSILON,
        "the view box {} holds the label box {} of the measurement",
        after_render["view_box"],
        measurement_layout["box"]
    );
    for key in ["not_laid_out", "font_table"] {
        assert_eq!(
            after_render[key], before_render[key],
            "render.scene's {key} is unchanged by a measurement"
        );
    }
    assert_eq!(
        before_render["model"], "chemifree-scene-12",
        "the scene model id before the measurement"
    );
    assert_eq!(
        after_render["model"], "chemifree-scene-12",
        "the scene model id after the measurement"
    );
    assert!(
        page_lists_object(&after_render["pages"], &measurement)?,
        "the page lists the measurement as a member of cell 0: {after_render}"
    );
    assert_eq!(
        after_render["pages"]["off_grid"],
        json!([]),
        "a measurement inside cell 0 gives no off_grid entry"
    );
    Ok(())
}

/// A measurement to a point at distance on two coincident atoms has no 2D point, so it has no ink (P37 S3b) and
/// its selection has no region.
#[test]
fn an_export_region_of_only_a_measurement_is_region_empty() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accepted(
        &application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 100, "y": 100}},
            {"op": "add_atom", "element": "C", "position": {"x": 100, "y": 100}},
            {"op": "add_atom", "element": "C", "position": {"x": 150, "y": 150}},
        ]),
    )?;
    accepted(
        &application,
        &id,
        json!([with(
            geometry("point_at_distance", on_atoms(&["a1", "a2"])),
            "value",
            json!(1.0),
        )]),
    )?;
    let point = only_id(&snapshot(&application, &id)?, "point object", |object| {
        object["kind"] == "geometry"
    })?;
    accepted(
        &application,
        &id,
        json!([measure(
            "distance",
            json!([placed("s1", "a3"), object_entry(&point)]),
        )]),
    )?;
    let measurement = kind_id(&snapshot(&application, &id)?, "measurement")?;
    for format in ["svg", "png", "pdf"] {
        let reply = call(
            &application,
            "document.export",
            export_parameters(
                format,
                &id,
                Some(json!({"kind": "selection", "selection": {"objects": [measurement]}})),
            ),
        )?;
        assert_eq!(reply["outcome"], "error", "{format}: {reply}");
        assert_eq!(reply["result"], Value::Null, "{format}: {reply}");
        assert_eq!(
            reply["diagnostics"][0]["code"], "region_empty",
            "{format}: {reply}"
        );
        assert_eq!(
            reply["diagnostics"][0]["path"], "parameters.region.selection",
            "{format}: {reply}"
        );
    }
    Ok(())
}

#[test]
fn interchange_exports_report_a_measurement_as_a_scene_object_loss() -> TestResult {
    for format in ["mol", "sdf", "smiles", "cdxml", "cdx"] {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let plain = chain_document(&application, 3)?;
        let decorated = chain_document(&application, 3)?;
        accepted(
            &application,
            &decorated,
            json!([measure("distance", on_atoms(&["a1", "a2"]))]),
        )?;
        let object = kind_id(&snapshot(&application, &decorated)?, "measurement")?;
        let reference =
            export_accepting_losses(&application, export_parameters(format, &plain, None))?;
        let drawn =
            export_accepting_losses(&application, export_parameters(format, &decorated, None))?;
        let path = source_path(format, &object);
        assert!(
            scene_object_losses(&reference)?.is_empty(),
            "{format}: the plain document reports no scene_object loss: {reference}"
        );
        let losses = scene_object_losses(&drawn)?;
        let [loss] = losses.as_slice() else {
            return Err(format!(
                "{format}: one scene_object loss is expected, found {}: {drawn}",
                losses.len()
            )
            .into());
        };
        assert_eq!(
            loss["source_path"],
            path.as_str(),
            "{format}: the loss names the measurement: {drawn}"
        );
        assert_eq!(loss["semantic_impact"], "rendering", "{format}: {drawn}");
        assert_eq!(
            drawn["result"]["content"], reference["result"]["content"],
            "{format}: the measurement changes none of the output"
        );
    }
    Ok(())
}

#[test]
fn a_measurement_counts_toward_the_scene_object_limit() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    let view = snapshot(&application, &id)?;
    let mut count = scene_objects(&view)?.len();
    while count < 999 {
        let batch = (999 - count).min(400);
        let symbols: Vec<Value> = (0..batch)
            .map(|index| {
                json!({
                    "op": "add_symbol",
                    "symbol": "plus",
                    "position": {"x": 300 + index % 50 * 4, "y": 300 + index / 50 * 4},
                })
            })
            .collect();
        accepted(&application, &id, Value::Array(symbols))?;
        count += batch;
    }
    accepted(
        &application,
        &id,
        json!([measure("distance", on_atoms(&["a1", "a2"]))]),
    )?;
    let full = snapshot(&application, &id)?;
    assert_eq!(
        scene_objects(&full)?.len(),
        1000,
        "the measurement is the thousandth object"
    );
    let before = state(&full);
    let reply = transact(
        &application,
        &id,
        json!([measure("distance", on_atoms(&["a1", "a2"]))]),
    )?;
    assert_refused(
        &reply,
        "a measurement beyond the limit",
        OBJECT_LIMIT,
        Some(0),
    );
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "a refused measurement changes nothing: {reply}"
    );
    Ok(())
}

#[test]
fn catalog_lists_the_measurement_commands_as_executable() -> TestResult {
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
    for command in ["add_measurement", "update_measurement"] {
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
    for command in ["add_measurement", "update_measurement"] {
        assert!(
            carried.contains(&json!(command)),
            "scene_tree is carried out by {command}: {scene_tree}"
        );
    }
    Ok(())
}
