//! `document.geometry_inspect` measurement items (P37 S3a) through the operation contract. The
//! tests cover the model and the reply's keys, the unit of each space, the 2D conversion and the
//! 3D values of each kind, the vertex, line, plane and dihedral rules with their IUPAC sign, the
//! states and their precedence, the 1e-6 tolerance, transforms and cleared coordinates, the
//! `objects` filter and its refusals, the read-only contract, and that every number in a reply is
//! finite.
//! Documents are built by transactions sent to the Application, and each expected value is hand
//! arithmetic written as a literal beside its assertion, not the code's own formula.

use std::collections::BTreeSet;
use std::error::Error;

use chemifree_application::{Application, CommandDto};
use chemifree_providers::{FileDocumentRepository, LocalCapabilities};
use serde_json::{Value, json};
use tempfile::TempDir;

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// How far a computed number may differ from its literal. The literals carry at most eleven
/// significant digits, so a correct value lies well inside this bound.
const TOLERANCE: f64 = 1e-9;

/// A new application over a fresh directory. The caller keeps the directory alive.
fn application() -> TestResult<(App, TempDir)> {
    let directory = tempfile::tempdir()?;
    let app = Application::new(
        LocalCapabilities,
        FileDocumentRepository::new(directory.path()),
    );
    Ok((app, directory))
}

/// An empty document, created under `request`, which must be unique within the application.
fn created(app: &App, request: &str) -> TestResult<String> {
    Ok(app
        .create_document(Some(request), Some("Measurement"))?
        .document
        .id)
}

/// Sends one operation through `Application::execute` under request id `request`.
fn call(app: &App, request: &str, operation: &str, parameters: &Value) -> TestResult<Value> {
    let body = json!({"contract": 1, "request_id": request, "profile": "preserve-semantics",
                      "operation": operation, "parameters": parameters});
    Ok(serde_json::to_value(
        app.execute(body.to_string().as_bytes()),
    )?)
}

/// The reply to `document.geometry_inspect` with `parameters`.
fn inspect(app: &App, request: &str, parameters: &Value) -> TestResult<Value> {
    call(app, request, "document.geometry_inspect", parameters)
}

/// The reply to `document.geometry_inspect` for every geometry object and measurement of `id`.
fn inspect_all(app: &App, request: &str, id: &str) -> TestResult<Value> {
    inspect(app, request, &json!({"document_id": id}))
}

/// Applies `commands` to document `id` as one transaction at its current revision. A refusal is an
/// error, so a setup step that does not take effect fails the test instead of passing it.
fn apply(app: &App, id: &str, request: &str, commands: &[Value]) -> TestResult {
    let revision = app.document(id)?.document.revision;
    let commands: Vec<CommandDto> = serde_json::from_value(Value::Array(commands.to_vec()))?;
    app.apply_transaction(id, Some(request), revision, commands)?;
    Ok(())
}

/// `add_atom`: an atom of `element` at `(x, y)` pt in the first scene instance.
fn add_atom(element: &str, x: f64, y: f64) -> Value {
    json!({"op": "add_atom", "element": element, "position": {"x": x, "y": y}})
}

/// `add_graphic`: a line graphic, which is a scene object but neither geometry nor a measurement.
fn add_line_graphic() -> Value {
    json!({"op": "add_graphic", "shape": "line", "points": [{"x": 0, "y": 50}, {"x": 20, "y": 50}]})
}

/// `add_bond`: a single bond between the atoms `begin` and `end`.
fn add_bond(begin: &str, end: &str) -> Value {
    json!({"op": "add_bond", "begin": begin, "end": end, "order": "single"})
}

/// `set_atom_coordinates_3d` for `atoms` of `instance`. `None` clears that atom's coordinates.
fn set_xyz(instance: &str, atoms: &[(&str, Option<[f64; 3]>)]) -> Value {
    let entries: Vec<Value> = atoms
        .iter()
        .map(|&(atom, xyz)| {
            let xyz = match xyz {
                Some([x, y, z]) => json!({"x": x, "y": y, "z": z}),
                None => Value::Null,
            };
            json!({"atom": atom, "xyz": xyz})
        })
        .collect();
    json!({"op": "set_atom_coordinates_3d", "instance": instance, "atoms": entries})
}

/// `add_geometry` of `geometry` over `basis`.
fn add_geometry(geometry: &str, basis: Vec<Value>) -> Value {
    json!({"op": "add_geometry", "geometry": geometry, "basis": basis})
}

/// `add_measurement` of `measurement` over `basis`, with the default label offset and colour.
fn add_measurement(measurement: &str, basis: Vec<Value>) -> Value {
    json!({"op": "add_measurement", "measurement": measurement, "basis": basis})
}

/// The basis entry of atom `atom` placed in `instance`.
fn placed(instance: &str, atom: &str) -> Value {
    json!({"instance": instance, "atom": atom})
}

/// The basis entry of the geometry object `object`.
fn of_object(object: &str) -> Value {
    json!({"object": object})
}

/// Basis entries for the atoms `atoms` of the first instance, `s1`.
fn in_s1(atoms: &[&str]) -> Vec<Value> {
    atoms.iter().map(|atom| placed("s1", atom)).collect()
}

/// The ids of the scene objects of `kind`, in the drawing order that the document view gives.
fn ids_of_kind(app: &App, id: &str, kind: &str) -> TestResult<Vec<String>> {
    let view = serde_json::to_value(app.document(id)?)?;
    let objects = view["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the document view lists no scene objects")?;
    let mut ids = Vec::new();
    for object in objects {
        if object["kind"] == kind {
            let found = object["id"].as_str().ok_or("a scene object has no id")?;
            ids.push(found.to_owned());
        }
    }
    Ok(ids)
}

/// The only element of `ids`.
fn only(mut ids: Vec<String>) -> TestResult<String> {
    match (ids.pop(), ids.is_empty()) {
        (Some(id), true) => Ok(id),
        _ => Err("expected exactly one object".into()),
    }
}

/// The id at `index` of `ids`.
fn nth(ids: &[String], index: usize) -> TestResult<&str> {
    let id = ids
        .get(index)
        .ok_or_else(|| format!("no object number {index}"))?;
    Ok(id.as_str())
}

/// The geometry item of inspection `reply` for object `id`.
fn item<'a>(reply: &'a Value, id: &str) -> TestResult<&'a Value> {
    reply["result"]["objects"]
        .as_array()
        .and_then(|items| items.iter().find(|entry| entry["id"] == id))
        .ok_or_else(|| format!("no item for {id} in {reply}").into())
}

/// The measurement item of inspection `reply` for measurement `id`.
fn measured<'a>(reply: &'a Value, id: &str) -> TestResult<&'a Value> {
    reply["result"]["measurements"]
        .as_array()
        .and_then(|items| items.iter().find(|entry| entry["id"] == id))
        .ok_or_else(|| format!("no measurement item for {id} in {reply}").into())
}

/// The ids of the geometry items of `reply`, in reply order.
fn listed(reply: &Value) -> Vec<&str> {
    reply["result"]["objects"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|entry| entry["id"].as_str())
                .collect()
        })
        .unwrap_or_default()
}

/// The ids of the measurement items of `reply`, in reply order.
fn measured_ids(reply: &Value) -> Vec<&str> {
    reply["result"]["measurements"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|entry| entry["id"].as_str())
                .collect()
        })
        .unwrap_or_default()
}

/// The keys of a JSON object, sorted; empty for any other value.
fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .map(|fields| fields.keys().map(String::as_str).collect())
        .unwrap_or_default();
    keys.sort_unstable();
    keys
}

/// Asserts that `actual` matches `expected`: objects have exactly the same keys, arrays the same
/// length, strings, booleans and nulls are equal, and numbers agree within `TOLERANCE`.
fn assert_matches(label: &str, actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Object(found), Value::Object(wanted)) => {
            let found_keys: BTreeSet<&str> = found.keys().map(String::as_str).collect();
            let wanted_keys: BTreeSet<&str> = wanted.keys().map(String::as_str).collect();
            assert_eq!(
                found_keys, wanted_keys,
                "{label}: the keys differ in {actual}"
            );
            for (key, want) in wanted {
                assert_matches(&format!("{label}.{key}"), &found[key.as_str()], want);
            }
        }
        (Value::Array(found), Value::Array(wanted)) => {
            assert_eq!(
                found.len(),
                wanted.len(),
                "{label}: the length differs in {actual}"
            );
            for (index, (got, want)) in found.iter().zip(wanted).enumerate() {
                assert_matches(&format!("{label}[{index}]"), got, want);
            }
        }
        (Value::Number(_), Value::Number(_)) => {
            let (Some(found), Some(wanted)) = (actual.as_f64(), expected.as_f64()) else {
                panic!("{label}: {actual} is not a number");
            };
            assert!(
                (found - wanted).abs() <= TOLERANCE,
                "{label}: expected {wanted}, found {found}"
            );
        }
        _ => assert_eq!(actual, expected, "{label}"),
    }
}

/// Asserts that a measurement space has exactly the keys `state` and `unit`, or exactly `state`,
/// `unit` and `value` in state `ok`.
fn assert_measured_space_keys(label: &str, space: &Value) {
    if space["state"] == "ok" {
        assert_eq!(keys(space), ["state", "unit", "value"], "{label}: {space}");
    } else {
        assert_eq!(keys(space), ["state", "unit"], "{label}: {space}");
    }
}

/// Asserts that every number under `value` is finite, and that every `x`, `y` and `z` is a number.
fn assert_finite(label: &str, value: &Value) {
    match value {
        Value::Number(number) => assert!(
            number.as_f64().is_some_and(f64::is_finite),
            "{label}: {number} is not finite"
        ),
        Value::Array(items) => {
            for (index, entry) in items.iter().enumerate() {
                assert_finite(&format!("{label}[{index}]"), entry);
            }
        }
        Value::Object(fields) => {
            for (key, field) in fields {
                assert!(
                    !matches!(key.as_str(), "x" | "y" | "z") || field.is_number(),
                    "{label}.{key} must be a number, found {field}"
                );
                assert_finite(&format!("{label}.{key}"), field);
            }
        }
        Value::Null | Value::Bool(_) | Value::String(_) => {}
    }
}

/// One atom of a test document: its `(x, y)` position in pt, and its coordinates in angstrom if it
/// has any.
type AtomSpec = ((f64, f64), Option<[f64; 3]>);

/// Creates document `request` with one carbon per entry of `atoms`, at its `(x, y)` pt and, when
/// one is given, its coordinates in angstrom. The atoms are named a1, a2, ... in order, in the
/// first instance, and an atom without coordinates keeps none.
fn atoms_document(app: &App, request: &str, atoms: &[AtomSpec]) -> TestResult<String> {
    let id = created(app, request)?;
    let commands: Vec<Value> = atoms
        .iter()
        .map(|&((x, y), _)| add_atom("C", x, y))
        .collect();
    apply(app, &id, "atoms", &commands)?;
    let stored: Vec<(String, [f64; 3])> = atoms
        .iter()
        .enumerate()
        .filter_map(|(index, &(_, xyz))| xyz.map(|xyz| (format!("a{}", index + 1), xyz)))
        .collect();
    if !stored.is_empty() {
        let named: Vec<(&str, Option<[f64; 3]>)> = stored
            .iter()
            .map(|(atom, xyz)| (atom.as_str(), Some(*xyz)))
            .collect();
        apply(app, &id, "coordinates", &[set_xyz("s1", &named)])?;
    }
    Ok(id)
}

/// Creates document `request` with atoms a1 at (0, 0) pt and (0, 0, 0) angstrom and a2 at (30, 0)
/// pt and (3, 0, 0) angstrom, then adds a second instance `s2` offset by (200, 0) pt. The copy
/// keeps both coordinates, so each atom has coordinates in both instances.
fn two_instance_document(app: &App, request: &str) -> TestResult<String> {
    let id = atoms_document(
        app,
        request,
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([3.0, 0.0, 0.0])),
        ],
    )?;
    apply(
        app,
        &id,
        "second-instance",
        &[json!({"op": "add_instance", "offset": {"x": 200.0, "y": 0.0}})],
    )?;
    Ok(id)
}

/// A document with the measurements whose states the tests read, in creation order: an angle whose
/// first arm is zero (coincident); a dihedral whose middle bond is zero (coincident); a dihedral
/// whose first three atoms are collinear, and one whose last three are (both collinear); and a
/// distance to two atoms without coordinates (ok in 2D, needs_3d in 3D). Returns the document id.
fn states_document(app: &App, request: &str) -> TestResult<String> {
    let id = atoms_document(
        app,
        request,
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((0.0, 30.0), Some([0.0, 1.0, 0.0])),
            ((30.0, 30.0), Some([1.0, 1.0, 0.0])),
            ((30.0, 60.0), Some([1.0, 1.0, 0.0])),
            ((60.0, 30.0), Some([2.0, 1.0, 1.0])),
            ((0.0, 90.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 90.0), Some([1.0, 0.0, 0.0])),
            ((60.0, 90.0), Some([2.0, 0.0, 0.0])),
            ((60.0, 120.0), Some([2.0, 1.0, 0.0])),
            ((0.0, 120.0), Some([0.0, 1.0, 0.0])),
            ((0.0, 150.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 150.0), Some([1.0, 0.0, 0.0])),
            ((60.0, 150.0), Some([2.0, 0.0, 0.0])),
            ((100.0, 0.0), None),
            ((130.0, 0.0), None),
        ],
    )?;
    apply(
        app,
        &id,
        "measurements",
        &[
            add_measurement("angle", in_s1(&["a1", "a2", "a3"])),
            add_measurement("dihedral", in_s1(&["a4", "a5", "a6", "a7"])),
            add_measurement("dihedral", in_s1(&["a8", "a9", "a10", "a11"])),
            add_measurement("dihedral", in_s1(&["a12", "a13", "a14", "a15"])),
            add_measurement("distance", in_s1(&["a16", "a17"])),
        ],
    )?;
    Ok(id)
}

#[test]
fn the_reply_names_the_model_and_lists_measurements_beside_the_geometry() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "model",
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([3.0, 0.0, 0.0])),
            ((0.0, 30.0), Some([0.0, 3.0, 0.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "objects",
        &[
            add_geometry("centroid", in_s1(&["a1", "a2", "a3"])),
            add_measurement("distance", in_s1(&["a1", "a2"])),
        ],
    )?;
    let centroid = only(ids_of_kind(&app, &id, "geometry")?)?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    let reply = inspect_all(&app, "model-inspect", &id)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(reply["model_id"], "chemifree-geometry-2", "{reply}");
    assert_eq!(
        keys(&reply["result"]),
        ["measurements", "objects", "snapshot"],
        "{reply}"
    );
    assert_eq!(listed(&reply), [centroid.as_str()], "{reply}");
    assert_eq!(measured_ids(&reply), [distance.as_str()], "{reply}");
    // The geometry item keeps its keys and values: the mean of the 2D points and of the 3D points.
    let geometry = item(&reply, &centroid)?;
    assert_eq!(keys(geometry), ["d2", "d3", "geometry", "id"], "{reply}");
    assert_matches(
        "the centroid in 2D: the mean of (0, 0), (30, 0) and (0, 30) pt",
        &geometry["d2"],
        &json!({"state": "ok", "value": {"x": 10.0, "y": 10.0}}),
    );
    assert_matches(
        "the centroid in 3D: the mean of (0, 0, 0), (3, 0, 0) and (0, 3, 0) angstrom",
        &geometry["d3"],
        &json!({"state": "ok", "value": {"x": 1.0, "y": 1.0, "z": 0.0}}),
    );
    let found = measured(&reply, &distance)?;
    assert_eq!(
        keys(found),
        ["d2", "d3", "id", "kind", "measurement"],
        "{reply}"
    );
    assert_eq!(found["id"], distance.as_str(), "{reply}");
    assert_eq!(found["kind"], "measurement", "{reply}");
    assert_eq!(found["measurement"], "distance", "{reply}");
    Ok(())
}

#[test]
fn every_measurement_item_has_the_documented_keys_and_units_in_every_state() -> TestResult {
    let (app, _directory) = application()?;
    let id = states_document(&app, "shape")?;
    let reply = inspect_all(&app, "shape-inspect", &id)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let objects = ids_of_kind(&app, &id, "measurement")?;
    let kinds = ["angle", "dihedral", "dihedral", "dihedral", "distance"];
    assert_eq!(objects.len(), kinds.len(), "one object per kind: {reply}");
    assert_eq!(measured_ids(&reply).len(), kinds.len(), "{reply}");
    for (index, (object, kind)) in objects.iter().zip(kinds).enumerate() {
        let label = format!("measurement {index}");
        let found = measured(&reply, object)?;
        assert_eq!(
            keys(found),
            ["d2", "d3", "id", "kind", "measurement"],
            "{label}: {found}"
        );
        assert_eq!(found["kind"], "measurement", "{label}: {found}");
        assert_eq!(found["measurement"], kind, "{label}: {found}");
        let unit = if kind == "distance" {
            "angstrom"
        } else {
            "degree"
        };
        for space in ["d2", "d3"] {
            assert_measured_space_keys(&format!("{label} {space}"), &found[space]);
            assert_eq!(found[space]["unit"], unit, "{label} {space}: {found}");
        }
    }
    Ok(())
}

#[test]
fn units_follow_the_kind_in_every_state() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "units",
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((0.0, 30.0), Some([0.0, 1.0, 0.0])),
            ((0.0, 60.0), Some([0.0, 0.0, 2.0])),
            ((60.0, 30.0), Some([0.0, 0.0, 1.0])),
            ((90.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((120.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((120.0, 30.0), Some([0.0, 0.0, 1.0])),
            ((120.0, 60.0), Some([0.0, 1.0, 1.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "planes",
        &[
            add_geometry("plane", in_s1(&["a1", "a2", "a3"])),
            add_geometry("plane", in_s1(&["a1", "a3", "a5"])),
        ],
    )?;
    let planes = ids_of_kind(&app, &id, "geometry")?;
    let (first, second) = (nth(&planes, 0)?, nth(&planes, 1)?);
    apply(
        &app,
        &id,
        "measurements",
        &[
            add_measurement("distance", vec![placed("s1", "a4"), of_object(first)]),
            add_measurement("angle", vec![of_object(first), of_object(second)]),
            add_measurement("dihedral", in_s1(&["a6", "a7", "a8", "a9"])),
        ],
    )?;
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    let (distance, angle, dihedral) = (
        nth(&measurements, 0)?,
        nth(&measurements, 1)?,
        nth(&measurements, 2)?,
    );

    // The distance has a plane basis, so 2D is not applicable. In 3D, (0, 0, 2) is 2 angstrom
    // from the plane z = 0. The angle between the planes z = 0 and x = 0 is 90 degrees. The
    // dihedral is the right-handed fixture of the IUPAC test, which is +90 degrees.
    let before = inspect_all(&app, "units-before", &id)?;
    let expected_before = [
        (
            "the distance in 2D",
            distance,
            "d2",
            json!({"state": "not_applicable", "unit": "angstrom"}),
        ),
        (
            "the distance in 3D",
            distance,
            "d3",
            json!({"state": "ok", "value": 2.0, "unit": "angstrom"}),
        ),
        (
            "the angle in 2D",
            angle,
            "d2",
            json!({"state": "not_applicable", "unit": "degree"}),
        ),
        (
            "the angle in 3D",
            angle,
            "d3",
            json!({"state": "ok", "value": 90.0, "unit": "degree"}),
        ),
        (
            "the dihedral in 2D",
            dihedral,
            "d2",
            json!({"state": "not_applicable", "unit": "degree"}),
        ),
        (
            "the dihedral in 3D",
            dihedral,
            "d3",
            json!({"state": "ok", "value": 90.0, "unit": "degree"}),
        ),
    ];
    for (label, object, space, expected) in expected_before {
        assert_matches(label, &measured(&before, object)?[space], &expected);
    }

    // Clearing the coordinates of a4 and a9 changes only the 3D states of the two measurements
    // that use them. The angle uses a1, a2, a3 and a5 only, so its 3D value stays.
    apply(
        &app,
        &id,
        "clear",
        &[set_xyz("s1", &[("a4", None), ("a9", None)])],
    )?;
    let after = inspect_all(&app, "units-after", &id)?;
    let expected_after = [
        (
            "the distance in 3D without a4",
            distance,
            "d3",
            json!({"state": "needs_3d", "unit": "angstrom"}),
        ),
        (
            "the angle in 3D without a4 and a9",
            angle,
            "d3",
            json!({"state": "ok", "value": 90.0, "unit": "degree"}),
        ),
        (
            "the dihedral in 3D without a9",
            dihedral,
            "d3",
            json!({"state": "needs_3d", "unit": "degree"}),
        ),
    ];
    for (label, object, space, expected) in expected_after {
        assert_matches(label, &measured(&after, object)?[space], &expected);
    }
    for (label, object, unit) in [
        ("the distance in 2D after clearing", distance, "angstrom"),
        ("the angle in 2D after clearing", angle, "degree"),
        ("the dihedral in 2D after clearing", dihedral, "degree"),
    ] {
        assert_matches(
            label,
            &measured(&after, object)?["d2"],
            &json!({"state": "not_applicable", "unit": unit}),
        );
    }
    Ok(())
}

#[test]
fn a_two_dimensional_distance_is_pt_over_the_bond_length_times_1_523() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(&app, "bond", &[((0.0, 0.0), None), ((30.0, 0.0), None)])?;
    apply(&app, &id, "bond", &[add_bond("a1", "a2")])?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement("distance", in_s1(&["a1", "a2"]))],
    )?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    let reply = inspect_all(&app, "bond-30", &id)?;
    assert_eq!(
        reply["result"]["snapshot"]["document"]["settings"]["bond_length_pt"], 30.0,
        "the default bond length is the 30 pt of this test: {reply}"
    );
    // The atoms are 30 pt apart and the bond length is 30 pt, so 30 pt is 1.523 angstrom.
    assert_matches(
        "30 pt at bond length 30 pt",
        &measured(&reply, &distance)?["d2"],
        &json!({"state": "ok", "value": 1.523, "unit": "angstrom"}),
    );
    apply(
        &app,
        &id,
        "settings",
        &[json!({"op": "update_settings", "bond_length_pt": 60.0})],
    )?;
    let reply = inspect_all(&app, "bond-60", &id)?;
    // At 60 pt the same 30 pt is 30 x 1.523 / 60 = 0.7615 angstrom.
    assert_matches(
        "30 pt at bond length 60 pt",
        &measured(&reply, &distance)?["d2"],
        &json!({"state": "ok", "value": 0.7615, "unit": "angstrom"}),
    );
    Ok(())
}

#[test]
fn a_two_dimensional_distance_is_the_length_in_points_scaled_by_the_bond_length() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(&app, "euclid", &[((0.0, 0.0), None), ((30.0, 40.0), None)])?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement("distance", in_s1(&["a1", "a2"]))],
    )?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    let reply = inspect_all(&app, "euclid-inspect", &id)?;
    // (0, 0) to (30, 40) pt is a 3-4-5 triangle with hypotenuse 50 pt. At 30 pt per bond length,
    // that is 50 x 1.523 / 30 = 76.15 / 30 angstrom.
    assert_matches(
        "the 2D length is the Euclidean length in points",
        &measured(&reply, &distance)?["d2"],
        &json!({"state": "ok", "value": 76.15 / 30.0, "unit": "angstrom"}),
    );
    Ok(())
}

#[test]
fn a_three_dimensional_distance_is_the_stored_length_and_is_not_rounded() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "length",
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([1.0, 1.0, 1.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement("distance", in_s1(&["a1", "a2"]))],
    )?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    let reply = inspect_all(&app, "length-inspect", &id)?;
    // The stored offset (1, 1, 1) angstrom has length sqrt(3) = 1.7320508075688772. Rounded to
    // three decimals it would be 1.732, which lies far outside the tolerance.
    assert_matches(
        "the 3D length",
        &measured(&reply, &distance)?["d3"],
        &json!({"state": "ok", "value": 1.7320508075688772, "unit": "angstrom"}),
    );
    assert_matches(
        "the 2D length of the same atoms: 30 pt at bond length 30 pt",
        &measured(&reply, &distance)?["d2"],
        &json!({"state": "ok", "value": 1.523, "unit": "angstrom"}),
    );
    Ok(())
}

#[test]
fn a_point_to_a_line_or_a_plane_is_the_perpendicular_distance() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "perpendicular",
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((15.0, 30.0), Some([0.0, 2.0, 0.0])),
            ((0.0, 30.0), Some([0.0, 1.0, 0.0])),
            ((0.0, 60.0), Some([0.0, 0.0, 2.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "geometry",
        &[
            add_geometry("line", in_s1(&["a1", "a2"])),
            add_geometry("plane", in_s1(&["a1", "a2", "a4"])),
        ],
    )?;
    let geometry = ids_of_kind(&app, &id, "geometry")?;
    let (line, plane) = (nth(&geometry, 0)?, nth(&geometry, 1)?);
    apply(
        &app,
        &id,
        "measurements",
        &[
            add_measurement("distance", vec![placed("s1", "a3"), of_object(line)]),
            add_measurement("distance", vec![placed("s1", "a5"), of_object(plane)]),
        ],
    )?;
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    let (to_line, to_plane) = (nth(&measurements, 0)?, nth(&measurements, 1)?);
    let reply = inspect_all(&app, "perpendicular-inspect", &id)?;
    // The line through (0, 0, 0) and (1, 0, 0) is the x axis, and (0, 2, 0) is 2 angstrom from it.
    // In 2D the line through (0, 0) and (30, 0) pt is 30 pt from (15, 30) pt: 30 x 1.523 / 30.
    assert_matches(
        "the point to the line in 2D",
        &measured(&reply, to_line)?["d2"],
        &json!({"state": "ok", "value": 1.523, "unit": "angstrom"}),
    );
    assert_matches(
        "the point to the line in 3D",
        &measured(&reply, to_line)?["d3"],
        &json!({"state": "ok", "value": 2.0, "unit": "angstrom"}),
    );
    // The plane z = 0 through (0, 0, 0), (1, 0, 0) and (0, 1, 0) is 2 angstrom from (0, 0, 2).
    // A plane basis has no 2D value.
    assert_matches(
        "the point to the plane in 2D",
        &measured(&reply, to_plane)?["d2"],
        &json!({"state": "not_applicable", "unit": "angstrom"}),
    );
    assert_matches(
        "the point to the plane in 3D",
        &measured(&reply, to_plane)?["d3"],
        &json!({"state": "ok", "value": 2.0, "unit": "angstrom"}),
    );
    Ok(())
}

#[test]
fn vertex_angles_are_unsigned_and_lie_in_0_to_180_degrees() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "vertex",
        &[
            ((30.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((0.0, 30.0), Some([0.0, 1.0, 0.0])),
            ((-30.0, 0.0), Some([-1.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((60.0, 0.0), Some([2.0, 0.0, 0.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "measurements",
        &[
            add_measurement("angle", in_s1(&["a1", "a2", "a3"])),
            add_measurement("angle", in_s1(&["a3", "a2", "a1"])),
            add_measurement("angle", in_s1(&["a4", "a2", "a5"])),
            add_measurement("angle", in_s1(&["a1", "a2", "a6"])),
        ],
    )?;
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    let reply = inspect_all(&app, "vertex-inspect", &id)?;
    // The first arm (30, 0) and the second (0, 30) pt make a right angle, in either order.
    // Straight: (-30, 0) and (30, 0) about (0, 0) is 180. One ray: (30, 0) and (60, 0) is 0.
    let expected = [
        ("the right angle", 90.0),
        ("the same angle in reverse order", 90.0),
        ("the straight angle", 180.0),
        ("the zero angle on one ray", 0.0),
    ];
    for (object, (label, degrees)) in measurements.iter().zip(expected) {
        assert_matches(
            &format!("{label} in 2D"),
            &measured(&reply, object)?["d2"],
            &json!({"state": "ok", "value": degrees, "unit": "degree"}),
        );
        assert_matches(
            &format!("{label} in 3D"),
            &measured(&reply, object)?["d3"],
            &json!({"state": "ok", "value": degrees, "unit": "degree"}),
        );
    }
    Ok(())
}

#[test]
fn line_and_plane_angles_are_acute_in_both_spaces() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "acute",
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((0.0, 30.0), Some([0.0, 1.0, 0.0])),
            ((60.0, 0.0), Some([1.0, 0.0, 1.0])),
            ((0.0, 60.0), Some([0.0, 0.0, 1.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "geometry",
        &[
            add_geometry("line", in_s1(&["a1", "a2"])),
            add_geometry("line", in_s1(&["a1", "a3"])),
            add_geometry("line", in_s1(&["a2", "a3"])),
            add_geometry("line", in_s1(&["a1", "a4"])),
            add_geometry("plane", in_s1(&["a1", "a2", "a3"])),
            add_geometry("plane", in_s1(&["a1", "a3", "a5"])),
        ],
    )?;
    let geometry = ids_of_kind(&app, &id, "geometry")?;
    let g = |index: usize| nth(&geometry, index);
    apply(
        &app,
        &id,
        "measurements",
        &[
            // Perpendicular lines: (1, 0) and (0, 1).
            add_measurement("angle", vec![of_object(g(0)?), of_object(g(1)?)]),
            // Lines at 135 degrees, so the acute angle is 45: (1, 0) and (-1, 1) / sqrt(2).
            add_measurement("angle", vec![of_object(g(0)?), of_object(g(2)?)]),
            // The line (1, 0, 1) / sqrt(2) and the plane z = 0: 90 minus 45 degrees to the normal.
            add_measurement("angle", vec![of_object(g(3)?), of_object(g(4)?)]),
            // The normals (0, 0, 1) and (1, 0, 0) of the planes z = 0 and x = 0.
            add_measurement("angle", vec![of_object(g(4)?), of_object(g(5)?)]),
        ],
    )?;
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    let reply = inspect_all(&app, "acute-inspect", &id)?;
    assert_matches(
        "perpendicular lines in 2D",
        &measured(&reply, nth(&measurements, 0)?)?["d2"],
        &json!({"state": "ok", "value": 90.0, "unit": "degree"}),
    );
    assert_matches(
        "perpendicular lines in 3D",
        &measured(&reply, nth(&measurements, 0)?)?["d3"],
        &json!({"state": "ok", "value": 90.0, "unit": "degree"}),
    );
    assert_matches(
        "lines 135 degrees apart in 2D",
        &measured(&reply, nth(&measurements, 1)?)?["d2"],
        &json!({"state": "ok", "value": 45.0, "unit": "degree"}),
    );
    assert_matches(
        "lines 135 degrees apart in 3D",
        &measured(&reply, nth(&measurements, 1)?)?["d3"],
        &json!({"state": "ok", "value": 45.0, "unit": "degree"}),
    );
    assert_matches(
        "a line and a plane in 2D",
        &measured(&reply, nth(&measurements, 2)?)?["d2"],
        &json!({"state": "not_applicable", "unit": "degree"}),
    );
    assert_matches(
        "a line and a plane in 3D",
        &measured(&reply, nth(&measurements, 2)?)?["d3"],
        &json!({"state": "ok", "value": 45.0, "unit": "degree"}),
    );
    assert_matches(
        "two planes in 2D",
        &measured(&reply, nth(&measurements, 3)?)?["d2"],
        &json!({"state": "not_applicable", "unit": "degree"}),
    );
    assert_matches(
        "two planes in 3D",
        &measured(&reply, nth(&measurements, 3)?)?["d3"],
        &json!({"state": "ok", "value": 90.0, "unit": "degree"}),
    );
    Ok(())
}

#[test]
fn the_iupac_dihedral_is_signed_by_the_right_hand_rule_and_never_minus_180() -> TestResult {
    let (app, _directory) = application()?;
    // The chain A (1, 0, 0), B (0, 0, 0), C (0, 0, 1) has the bond BC along +z. The fourth atom
    // D is (0, 1, 1) on one side, (0, -1, 1) on the other, and (-1, 0, 1) in line with A.
    // The atoms take their 2D positions only so that they exist.
    let id = atoms_document(
        &app,
        "dihedral",
        &[
            ((0.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 30.0), Some([0.0, 0.0, 1.0])),
            ((60.0, 30.0), Some([0.0, 1.0, 1.0])),
            ((60.0, 60.0), Some([0.0, -1.0, 1.0])),
            ((0.0, 60.0), Some([-1.0, 0.0, 1.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "measurements",
        &[
            add_measurement("dihedral", in_s1(&["a1", "a2", "a3", "a4"])),
            add_measurement("dihedral", in_s1(&["a1", "a2", "a3", "a5"])),
            add_measurement("dihedral", in_s1(&["a1", "a2", "a3", "a6"])),
        ],
    )?;
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    let reply = inspect_all(&app, "dihedral-inspect", &id)?;
    // b1 = B - A = (-1, 0, 0), b2 = C - B = (0, 0, 1), b3 = D - C = (0, 1, 0), so
    // b2 x b3 = (-1, 0, 0) and b1 x b2 = (0, 1, 0). The formula atan2(|b2| b1.(b2 x b3),
    // (b1 x b2).(b2 x b3)) is atan2(1, 0) = +90 degrees for the first fixture.
    let expected = [
        ("right-handed, +90", 90.0),
        ("the mirror image, -90", -90.0),
        ("in line with A, +180 and never -180", 180.0),
    ];
    for (object, (label, degrees)) in measurements.iter().zip(expected) {
        assert_matches(
            &format!("{label} in 3D"),
            &measured(&reply, object)?["d3"],
            &json!({"state": "ok", "value": degrees, "unit": "degree"}),
        );
        assert_matches(
            &format!("{label}: no 2D value"),
            &measured(&reply, object)?["d2"],
            &json!({"state": "not_applicable", "unit": "degree"}),
        );
    }
    Ok(())
}

#[test]
fn a_zero_distance_is_an_ok_value_in_both_spaces() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "zero",
        &[
            ((10.0, 10.0), Some([0.0, 0.0, 0.0])),
            ((10.0, 10.0), Some([0.0, 0.0, 0.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement("distance", in_s1(&["a1", "a2"]))],
    )?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    let reply = inspect_all(&app, "zero-inspect", &id)?;
    // Two distinct atoms at one position are 0 apart: an ok value, not coincident_points.
    assert_matches(
        "a zero distance in 2D",
        &measured(&reply, &distance)?["d2"],
        &json!({"state": "ok", "value": 0.0, "unit": "angstrom"}),
    );
    assert_matches(
        "a zero distance in 3D",
        &measured(&reply, &distance)?["d3"],
        &json!({"state": "ok", "value": 0.0, "unit": "angstrom"}),
    );
    Ok(())
}

#[test]
fn the_tolerance_is_one_millionth_of_a_point_for_an_angle_arm() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "tolerance",
        &[
            ((1e-7, 0.0), None),
            ((0.0, 0.0), None),
            ((0.0, 30.0), None),
            ((1e-5, 0.0), None),
            ((0.0, 0.0), None),
            ((0.0, 30.0), None),
        ],
    )?;
    apply(
        &app,
        &id,
        "measurements",
        &[
            add_measurement("angle", in_s1(&["a1", "a2", "a3"])),
            add_measurement("angle", in_s1(&["a4", "a5", "a6"])),
        ],
    )?;
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    let reply = inspect_all(&app, "tolerance-inspect", &id)?;
    // The first arm is 1e-7 pt, which is inside 1e-6, so the vertex coincides with it.
    assert_matches(
        "an arm of 1e-7 pt is coincident",
        &measured(&reply, nth(&measurements, 0)?)?["d2"],
        &json!({"state": "coincident_points", "unit": "degree"}),
    );
    // The second arm is 1e-5 pt, outside 1e-6: the right angle between (1e-5, 0) and (0, 30).
    assert_matches(
        "an arm of 1e-5 pt is ok",
        &measured(&reply, nth(&measurements, 1)?)?["d2"],
        &json!({"state": "ok", "value": 90.0, "unit": "degree"}),
    );
    Ok(())
}

#[test]
fn coincident_and_collinear_states_follow_the_rule_of_each_kind() -> TestResult {
    let (app, _directory) = application()?;
    let id = states_document(&app, "states")?;
    let reply = inspect_all(&app, "states-inspect", &id)?;
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    // The angle has its vertex on its first atom. The dihedral's middle atoms coincide in 3D.
    assert_matches(
        "the vertex on an arm: 2D",
        &measured(&reply, nth(&measurements, 0)?)?["d2"],
        &json!({"state": "coincident_points", "unit": "degree"}),
    );
    assert_matches(
        "the vertex on an arm: 3D",
        &measured(&reply, nth(&measurements, 0)?)?["d3"],
        &json!({"state": "coincident_points", "unit": "degree"}),
    );
    assert_matches(
        "B equal to C: 2D is not applicable",
        &measured(&reply, nth(&measurements, 1)?)?["d2"],
        &json!({"state": "not_applicable", "unit": "degree"}),
    );
    assert_matches(
        "B equal to C: 3D",
        &measured(&reply, nth(&measurements, 1)?)?["d3"],
        &json!({"state": "coincident_points", "unit": "degree"}),
    );
    // A, B and C on one line: the normal of the first bend is zero, so the bend is collinear.
    assert_matches(
        "A, B and C collinear: 3D",
        &measured(&reply, nth(&measurements, 2)?)?["d3"],
        &json!({"state": "collinear_points", "unit": "degree"}),
    );
    // B, C and D on one line: the normal of the last bend is zero.
    assert_matches(
        "B, C and D collinear: 3D",
        &measured(&reply, nth(&measurements, 3)?)?["d3"],
        &json!({"state": "collinear_points", "unit": "degree"}),
    );
    assert_matches(
        "a distance without coordinates: 2D is ok",
        &measured(&reply, nth(&measurements, 4)?)?["d2"],
        &json!({"state": "ok", "value": 1.523, "unit": "angstrom"}),
    );
    assert_matches(
        "a distance without coordinates: 3D",
        &measured(&reply, nth(&measurements, 4)?)?["d3"],
        &json!({"state": "needs_3d", "unit": "angstrom"}),
    );
    Ok(())
}

#[test]
fn a_dihedral_with_coincident_middle_atoms_is_coincident_not_collinear() -> TestResult {
    let (app, _directory) = application()?;
    // B equals C, and A, B and D lie on one line. The coincident middle bond comes first.
    let id = atoms_document(
        &app,
        "precedence",
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((30.0, 30.0), Some([1.0, 0.0, 0.0])),
            ((60.0, 0.0), Some([2.0, 0.0, 0.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement(
            "dihedral",
            in_s1(&["a1", "a2", "a3", "a4"]),
        )],
    )?;
    let dihedral = only(ids_of_kind(&app, &id, "measurement")?)?;
    let reply = inspect_all(&app, "precedence-inspect", &id)?;
    assert_matches(
        "B equal to C: 3D is coincident_points, not collinear_points",
        &measured(&reply, &dihedral)?["d3"],
        &json!({"state": "coincident_points", "unit": "degree"}),
    );
    Ok(())
}

#[test]
fn a_basis_that_is_not_ok_is_basis_degenerate_before_the_vertex_rule() -> TestResult {
    let (app, _directory) = application()?;
    // The centroid of two coincident atoms is coincident_points in both spaces. The angle's vertex
    // and its second arm coincide, which the vertex rule would call coincident_points.
    let id = atoms_document(
        &app,
        "basis",
        &[
            ((50.0, 50.0), Some([1.0, 1.0, 1.0])),
            ((50.0, 50.0), Some([1.0, 1.0, 1.0])),
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "geometry",
        &[add_geometry("centroid", in_s1(&["a1", "a2"]))],
    )?;
    let centroid = only(ids_of_kind(&app, &id, "geometry")?)?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement(
            "angle",
            vec![of_object(&centroid), placed("s1", "a3"), placed("s1", "a4")],
        )],
    )?;
    let angle = only(ids_of_kind(&app, &id, "measurement")?)?;
    let reply = inspect_all(&app, "basis-inspect", &id)?;
    assert_matches(
        "a coincident centroid basis in 2D",
        &measured(&reply, &angle)?["d2"],
        &json!({"state": "basis_degenerate", "unit": "degree"}),
    );
    assert_matches(
        "a coincident centroid basis in 3D",
        &measured(&reply, &angle)?["d3"],
        &json!({"state": "basis_degenerate", "unit": "degree"}),
    );
    Ok(())
}

#[test]
fn a_line_with_coincident_3d_points_is_basis_degenerate_in_3d_only() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "line",
        &[
            ((0.0, 0.0), Some([1.0, 1.0, 1.0])),
            ((30.0, 0.0), Some([1.0, 1.0, 1.0])),
            ((0.0, 30.0), Some([0.0, 0.0, 0.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "geometry",
        &[add_geometry("line", in_s1(&["a1", "a2"]))],
    )?;
    let line = only(ids_of_kind(&app, &id, "geometry")?)?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement(
            "distance",
            vec![placed("s1", "a3"), of_object(&line)],
        )],
    )?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    let reply = inspect_all(&app, "line-inspect", &id)?;
    // The 2D line through (0, 0) and (30, 0) pt is 30 pt from (0, 30) pt.
    assert_matches(
        "the 2D line is usable",
        &measured(&reply, &distance)?["d2"],
        &json!({"state": "ok", "value": 1.523, "unit": "angstrom"}),
    );
    // Both 3D points of the line are (1, 1, 1), so the line has no 3D value.
    assert_matches(
        "the 3D line is coincident, so the basis is degenerate",
        &measured(&reply, &distance)?["d3"],
        &json!({"state": "basis_degenerate", "unit": "angstrom"}),
    );
    Ok(())
}

#[test]
fn a_two_dimensional_dihedral_is_not_applicable_even_when_its_atoms_lose_coordinates() -> TestResult
{
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "not-applicable",
        &[
            ((0.0, 0.0), Some([1.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 30.0), Some([0.0, 0.0, 1.0])),
            ((60.0, 30.0), Some([0.0, 1.0, 1.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement(
            "dihedral",
            in_s1(&["a1", "a2", "a3", "a4"]),
        )],
    )?;
    let dihedral = only(ids_of_kind(&app, &id, "measurement")?)?;
    let before = inspect_all(&app, "not-applicable-before", &id)?;
    assert_matches(
        "the dihedral with coordinates: 3D is +90",
        &measured(&before, &dihedral)?["d3"],
        &json!({"state": "ok", "value": 90.0, "unit": "degree"}),
    );
    apply(
        &app,
        &id,
        "clear",
        &[set_xyz(
            "s1",
            &[("a1", None), ("a2", None), ("a3", None), ("a4", None)],
        )],
    )?;
    let after = inspect_all(&app, "not-applicable-after", &id)?;
    // A dihedral has no 2D value at all, so clearing coordinates leaves 2D not applicable.
    assert_matches(
        "the dihedral without coordinates: 2D",
        &measured(&after, &dihedral)?["d2"],
        &json!({"state": "not_applicable", "unit": "degree"}),
    );
    assert_matches(
        "the dihedral without coordinates: 3D",
        &measured(&after, &dihedral)?["d3"],
        &json!({"state": "needs_3d", "unit": "degree"}),
    );
    Ok(())
}

#[test]
fn two_instances_are_mixed_instances_in_3d_when_every_coordinate_is_stored() -> TestResult {
    let (app, _directory) = application()?;
    let id = two_instance_document(&app, "mixed")?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement(
            "distance",
            vec![placed("s1", "a1"), placed("s2", "a2")],
        )],
    )?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    let reply = inspect_all(&app, "mixed-inspect", &id)?;
    // The second placement of a2 is at (230, 0) pt, so the 2D distance from (0, 0) is
    // 230 x 1.523 / 30 = 350.29 / 30 angstrom. Both placements have coordinates, so 3D spans two
    // instances.
    assert_matches(
        "across two instances in 2D",
        &measured(&reply, &distance)?["d2"],
        &json!({"state": "ok", "value": 350.29 / 30.0, "unit": "angstrom"}),
    );
    assert_matches(
        "across two instances in 3D",
        &measured(&reply, &distance)?["d3"],
        &json!({"state": "mixed_instances", "unit": "angstrom"}),
    );
    Ok(())
}

#[test]
fn a_missing_coordinate_is_needs_3d_before_mixed_instances() -> TestResult {
    let (app, _directory) = application()?;
    let id = two_instance_document(&app, "missing")?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement(
            "distance",
            vec![placed("s1", "a1"), placed("s2", "a2")],
        )],
    )?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    apply(&app, &id, "clear", &[set_xyz("s2", &[("a2", None)])])?;
    let reply = inspect_all(&app, "missing-inspect", &id)?;
    // The placement of a2 in s2 has no coordinates, so 3D is needs_3d, not mixed_instances.
    assert_matches(
        "a missing coordinate across instances in 3D",
        &measured(&reply, &distance)?["d3"],
        &json!({"state": "needs_3d", "unit": "angstrom"}),
    );
    assert_matches(
        "a missing coordinate leaves the 2D value",
        &measured(&reply, &distance)?["d2"],
        &json!({"state": "ok", "value": 350.29 / 30.0, "unit": "angstrom"}),
    );
    Ok(())
}

#[test]
fn two_dimensional_transforms_move_only_the_two_dimensional_value() -> TestResult {
    // a2 starts at (30, 0) pt, and a1 stays at (0, 0). The three rows move a2 alone:
    // a half turn about (60, 0) and a mirror across x = 60 both take it to (90, 0), so the distance
    // is 90 pt, which is 90 x 1.523 / 30 = 4.569 angstrom. A mirror across y = 20 takes it to
    // (30, 40), a 3-4-5 distance of 50 pt, which is 76.15 / 30 angstrom.
    let rows: [(&str, Value, f64, f64, f64); 3] = [
        (
            "a half turn about (60, 0)",
            json!({"type": "rotate", "degrees": 180}),
            60.0,
            0.0,
            4.569,
        ),
        (
            "a mirror across x = 60",
            json!({"type": "reflect_vertical"}),
            60.0,
            0.0,
            4.569,
        ),
        (
            "a mirror across y = 20",
            json!({"type": "reflect_horizontal"}),
            0.0,
            20.0,
            76.15 / 30.0,
        ),
    ];
    for (label, transform, pivot_x, pivot_y, expected) in rows {
        let (app, _directory) = application()?;
        let id = atoms_document(
            &app,
            "transform",
            &[
                ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
                ((30.0, 0.0), Some([1.523, 0.0, 0.0])),
            ],
        )?;
        apply(
            &app,
            &id,
            "measurements",
            &[add_measurement("distance", in_s1(&["a1", "a2"]))],
        )?;
        let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
        let before = inspect_all(&app, "before", &id)?;
        apply(
            &app,
            &id,
            "transform",
            &[json!({
                "op": "transform_selection",
                "selection": {"atoms": ["a2"]},
                "instance": "s1",
                "pivot": {"x": pivot_x, "y": pivot_y},
                "transform": transform,
            })],
        )?;
        let after = inspect_all(&app, "after", &id)?;
        assert_matches(
            &format!("{label}: the 3D value is unchanged"),
            &measured(&after, &distance)?["d3"],
            &measured(&before, &distance)?["d3"],
        );
        assert_matches(
            &format!("{label}: the 3D value is still 1.523"),
            &measured(&after, &distance)?["d3"],
            &json!({"state": "ok", "value": 1.523, "unit": "angstrom"}),
        );
        assert_matches(
            &format!("{label}: the 2D value follows the moved atom"),
            &measured(&after, &distance)?["d2"],
            &json!({"state": "ok", "value": expected, "unit": "angstrom"}),
        );
    }
    Ok(())
}

#[test]
fn a_whole_instance_transform_changes_neither_value() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "whole",
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([1.523, 0.0, 0.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement("distance", in_s1(&["a1", "a2"]))],
    )?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    let before = inspect_all(&app, "whole-before", &id)?;
    // A quarter turn of both atoms about (60, 0) pt moves the whole pair rigidly.
    apply(
        &app,
        &id,
        "transform",
        &[json!({
            "op": "transform_selection",
            "selection": {"atoms": ["a1", "a2"]},
            "instance": "s1",
            "pivot": {"x": 60.0, "y": 0.0},
            "transform": {"type": "rotate", "degrees": 90},
        })],
    )?;
    let after = inspect_all(&app, "whole-after", &id)?;
    assert_matches(
        "the whole pair: the 2D value",
        &measured(&after, &distance)?["d2"],
        &measured(&before, &distance)?["d2"],
    );
    assert_matches(
        "the whole pair: the 3D value",
        &measured(&after, &distance)?["d3"],
        &measured(&before, &distance)?["d3"],
    );
    Ok(())
}

#[test]
fn clearing_a_coordinate_changes_only_the_3d_state() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "clearing",
        &[
            ((0.0, 0.0), Some([0.0, 0.0, 0.0])),
            ((30.0, 0.0), Some([3.0, 0.0, 0.0])),
        ],
    )?;
    apply(
        &app,
        &id,
        "measurements",
        &[add_measurement("distance", in_s1(&["a1", "a2"]))],
    )?;
    let distance = only(ids_of_kind(&app, &id, "measurement")?)?;
    let before = inspect_all(&app, "clearing-before", &id)?;
    assert_matches(
        "before: 3D is 3 angstrom",
        &measured(&before, &distance)?["d3"],
        &json!({"state": "ok", "value": 3.0, "unit": "angstrom"}),
    );
    // A null coordinate is accepted on a basis atom, and it changes only the 3D state.
    apply(&app, &id, "clear", &[set_xyz("s1", &[("a2", None)])])?;
    let after = inspect_all(&app, "clearing-after", &id)?;
    assert_matches(
        "after: the 2D value is unchanged",
        &measured(&after, &distance)?["d2"],
        &measured(&before, &distance)?["d2"],
    );
    assert_matches(
        "after: 3D needs coordinates",
        &measured(&after, &distance)?["d3"],
        &json!({"state": "needs_3d", "unit": "angstrom"}),
    );
    assert_eq!(measured_ids(&after), [distance.as_str()], "{after}");
    Ok(())
}

#[test]
fn the_objects_filter_names_measurements_and_geometry_in_drawing_order() -> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "filter",
        &[((0.0, 0.0), None), ((30.0, 0.0), None), ((0.0, 30.0), None)],
    )?;
    apply(
        &app,
        &id,
        "objects",
        &[
            add_geometry("centroid", in_s1(&["a1", "a2", "a3"])),
            add_measurement("distance", in_s1(&["a1", "a2"])),
            add_geometry("centroid", in_s1(&["a2", "a3"])),
            add_measurement("angle", in_s1(&["a2", "a1", "a3"])),
        ],
    )?;
    apply(&app, &id, "graphic", &[add_line_graphic()])?;
    let geometry = ids_of_kind(&app, &id, "geometry")?;
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    let (first, second) = (nth(&geometry, 0)?, nth(&geometry, 1)?);
    let (near, far) = (nth(&measurements, 0)?, nth(&measurements, 1)?);

    let all = inspect_all(&app, "all", &id)?;
    assert_eq!(listed(&all), [first, second], "{all}");
    assert_eq!(measured_ids(&all), [near, far], "{all}");
    let both = inspect(
        &app,
        "both",
        &json!({"document_id": id, "objects": [far, near, second, first]}),
    )?;
    assert_eq!(
        listed(&both),
        [first, second],
        "drawing order, whatever order the filter names: {both}"
    );
    assert_eq!(measured_ids(&both), [near, far], "{both}");
    let one = inspect(&app, "one", &json!({"document_id": id, "objects": [far]}))?;
    assert!(
        listed(&one).is_empty(),
        "a measurement names no geometry: {one}"
    );
    assert_eq!(measured_ids(&one), [far], "{one}");
    let geometry_only = inspect(
        &app,
        "geometry-only",
        &json!({"document_id": id, "objects": [second]}),
    )?;
    assert_eq!(listed(&geometry_only), [second], "{geometry_only}");
    assert!(
        measured_ids(&geometry_only).is_empty(),
        "a geometry object names no measurement: {geometry_only}"
    );
    let none = inspect(&app, "none", &json!({"document_id": id, "objects": []}))?;
    assert_eq!(none["outcome"], "ok", "{none}");
    assert!(
        listed(&none).is_empty() && measured_ids(&none).is_empty(),
        "an empty filter names no object: {none}"
    );
    Ok(())
}

#[test]
fn the_objects_filter_refuses_unknown_graphic_instance_malformed_repeated_and_extra_input()
-> TestResult {
    let (app, _directory) = application()?;
    let id = atoms_document(
        &app,
        "refusals",
        &[((0.0, 0.0), None), ((30.0, 0.0), None), ((0.0, 30.0), None)],
    )?;
    apply(
        &app,
        &id,
        "objects",
        &[
            add_measurement("distance", in_s1(&["a1", "a2"])),
            add_line_graphic(),
        ],
    )?;
    let measurement = only(ids_of_kind(&app, &id, "measurement")?)?;
    let graphic = only(ids_of_kind(&app, &id, "graphic")?)?;
    let cases = [
        (
            "unknown-object",
            json!({"document_id": id, "objects": ["s999"]}),
            "invalid_command",
            Some("object_unknown"),
        ),
        (
            "graphic",
            json!({"document_id": id, "objects": [graphic]}),
            "invalid_command",
            Some("object_kind_mismatch"),
        ),
        (
            "instance",
            json!({"document_id": id, "objects": ["s1"]}),
            "invalid_command",
            Some("object_kind_mismatch"),
        ),
        (
            "malformed",
            json!({"document_id": id, "objects": ["bad"]}),
            "invalid_request",
            None,
        ),
        (
            "repeated",
            json!({"document_id": id, "objects": [measurement, measurement]}),
            "invalid_request",
            None,
        ),
        (
            "extra-parameter",
            json!({"document_id": id, "all": true}),
            "invalid_request",
            None,
        ),
    ];
    for (request, parameters, code, reason) in cases {
        let reply = inspect(&app, request, &parameters)?;
        assert_eq!(reply["outcome"], "error", "{request}: {reply}");
        assert_eq!(reply["result"], Value::Null, "{request}: {reply}");
        let diagnostic = &reply["diagnostics"][0];
        assert_eq!(diagnostic["code"], code, "{request}: {reply}");
        assert_eq!(
            diagnostic["details"].get("reason").and_then(Value::as_str),
            reason,
            "{request}: {reply}"
        );
    }
    Ok(())
}

#[test]
fn an_inspection_changes_nothing_and_stores_no_measurement() -> TestResult {
    let (app, _directory) = application()?;
    let id = states_document(&app, "read-only")?;
    let before = serde_json::to_value(app.document(&id)?)?;
    let first = inspect_all(&app, "same-id", &id)?;
    let second = inspect_all(&app, "same-id", &id)?;
    assert_eq!(
        first, second,
        "an unchanged document and request give equal replies"
    );
    assert_eq!(
        serde_json::to_value(app.document(&id)?)?,
        before,
        "revision, session, history and selection are as they were"
    );
    assert_eq!(first["model_id"], "chemifree-geometry-2", "{first}");
    assert_eq!(
        first["document_revision"], before["document"]["revision"],
        "{first}"
    );
    assert_eq!(
        first["result"]["snapshot"]["document"], before["document"],
        "the snapshot is the exact document that was read"
    );
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    assert_eq!(
        measured_ids(&first),
        measurements.iter().map(String::as_str).collect::<Vec<_>>(),
        "{first}"
    );
    Ok(())
}

#[test]
fn every_number_in_a_reply_with_degenerate_measurements_is_finite() -> TestResult {
    let (app, _directory) = application()?;
    let id = states_document(&app, "finite")?;
    let reply = inspect_all(&app, "finite-inspect", &id)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_finite("the states reply", &reply);
    let measurements = ids_of_kind(&app, &id, "measurement")?;
    let filtered = inspect(
        &app,
        "finite-filter",
        &json!({"document_id": id, "objects": measurements}),
    )?;
    assert_eq!(filtered["outcome"], "ok", "{filtered}");
    assert_finite("the filtered states reply", &filtered);
    Ok(())
}
