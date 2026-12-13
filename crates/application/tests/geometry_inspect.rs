//! `document.geometry_inspect` (P37 S2a1) through the operation contract. The tests cover the
//! reply's keys and states, every geometry kind in 2D (scene points) and 3D (angstrom), the
//! `objects` filter and its refusals, the read-only contract, the 1e-6 tolerance, and that every
//! number in a reply is finite. Documents are built by transactions sent to the Application, and
//! each expected value is hand arithmetic written as a literal beside its assertion, not the
//! code's own formula.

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
        .create_document(Some(request), Some("Geometry"))?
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

/// The reply to `document.geometry_inspect` for every geometry object of document `id`.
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

/// `add_graphic`: a line graphic, which is a scene object but not a geometry object.
fn add_line_graphic() -> Value {
    json!({"op": "add_graphic", "shape": "line", "points": [{"x": 0, "y": 50}, {"x": 20, "y": 50}]})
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

/// `add_geometry` of `geometry` over `basis`, with `value` when the kind takes one.
fn add_geometry(geometry: &str, basis: Vec<Value>, value: Option<f64>) -> Value {
    let mut command = json!({"op": "add_geometry", "geometry": geometry, "basis": basis});
    if let Some(value) = value {
        command["value"] = json!(value);
    }
    command
}

/// The basis entry of atom `atom` placed in `instance`.
fn placed(instance: &str, atom: &str) -> Value {
    json!({"instance": instance, "atom": atom})
}

/// The basis entry of the geometry object `object`: an id, or `$N` for command N of the same
/// transaction.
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

/// The item of inspection `reply` for object `id`.
fn item<'a>(reply: &'a Value, id: &str) -> TestResult<&'a Value> {
    reply["result"]["objects"]
        .as_array()
        .and_then(|items| items.iter().find(|entry| entry["id"] == id))
        .ok_or_else(|| format!("no item for {id} in {reply}").into())
}

/// The ids of the items of inspection `reply`, in reply order.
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

/// Asserts that a space has exactly the key `state`, or exactly `state` and `value` in state `ok`.
fn assert_space_keys(label: &str, space: &Value) {
    if space["state"] == "ok" {
        assert_eq!(keys(space), ["state", "value"], "{label}: {space}");
    } else {
        assert_eq!(keys(space), ["state"], "{label}: {space}");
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

/// Creates document `request` with atoms a1 (0, 0), a2 (30, 0) and a3 (0, 30) pt, stored at
/// (0, 0, 0), (3, 0, 0) and (0, 3, 0) angstrom. Returns the document id.
fn triangle_document(app: &App, request: &str) -> TestResult<String> {
    let id = created(app, request)?;
    apply(
        app,
        &id,
        "atoms",
        &[
            add_atom("C", 0.0, 0.0),
            add_atom("C", 30.0, 0.0),
            add_atom("C", 0.0, 30.0),
        ],
    )?;
    apply(
        app,
        &id,
        "coordinates",
        &[set_xyz(
            "s1",
            &[
                ("a1", Some([0.0, 0.0, 0.0])),
                ("a2", Some([3.0, 0.0, 0.0])),
                ("a3", Some([0.0, 3.0, 0.0])),
            ],
        )],
    )?;
    Ok(id)
}

/// The triangle document with one centroid over its three atoms. Returns the document id and the
/// centroid's id.
fn triangle(app: &App) -> TestResult<(String, String)> {
    let id = triangle_document(app, "triangle")?;
    apply(
        app,
        &id,
        "centroid",
        &[add_geometry("centroid", in_s1(&["a1", "a2", "a3"]), None)],
    )?;
    let centroid = only(ids_of_kind(app, &id, "geometry")?)?;
    Ok((id, centroid))
}

/// The triangle document with a centroid over a1 to a3, a line graphic, and a centroid over a2
/// and a3, in that order. Returns the document id, the two geometry ids and the graphic's id.
fn with_graphic(app: &App) -> TestResult<(String, Vec<String>, String)> {
    let id = triangle_document(app, "with-graphic")?;
    apply(
        app,
        &id,
        "objects",
        &[
            add_geometry("centroid", in_s1(&["a1", "a2", "a3"]), None),
            add_line_graphic(),
            add_geometry("centroid", in_s1(&["a2", "a3"]), None),
        ],
    )?;
    let geometry = ids_of_kind(app, &id, "geometry")?;
    let graphic = only(ids_of_kind(app, &id, "graphic")?)?;
    Ok((id, geometry, graphic))
}

/// A document with fourteen atoms and fifteen geometry objects that cover every kind, every state
/// except `mixed_instances`, and the sign of a normal. The geometry objects are in creation order.
struct Kitchen {
    app: App,
    _directory: TempDir,
    id: String,
    geometry: Vec<String>,
}

fn kitchen() -> TestResult<Kitchen> {
    let (app, directory) = application()?;
    let id = created(&app, "kitchen")?;
    // Atoms a1 to a14 in creation order. a5 and a6 never get stored coordinates.
    apply(
        &app,
        &id,
        "atoms",
        &[
            add_atom("C", 0.0, 0.0),
            add_atom("C", 30.0, 0.0),
            add_atom("C", 0.0, 30.0),
            add_atom("C", 60.0, 0.0),
            add_atom("C", 100.0, 0.0),
            add_atom("C", 100.0, 40.0),
            add_atom("C", 50.0, 50.0),
            add_atom("C", 50.0, 50.0),
            add_atom("C", 80.0, 50.0),
            add_atom("C", 0.0, 100.0),
            add_atom("C", 10.0, 100.0),
            add_atom("C", 20.0, 100.0),
            add_atom("C", 90.0, 30.0),
            add_atom("C", 120.0, 30.0),
        ],
    )?;
    apply(
        &app,
        &id,
        "coordinates",
        &[set_xyz(
            "s1",
            &[
                ("a1", Some([0.0, 0.0, 0.0])),
                ("a2", Some([3.0, 0.0, 0.0])),
                ("a3", Some([0.0, 3.0, 0.0])),
                ("a4", Some([6.0, 0.0, 0.0])),
                ("a7", Some([1.0, 1.0, 1.0])),
                ("a8", Some([1.0, 1.0, 1.0])),
                ("a9", Some([4.0, 1.0, 1.0])),
                ("a10", Some([0.0, 0.0, 0.0])),
                ("a11", Some([1.0, 0.0, 0.0])),
                ("a12", Some([2.0, 0.0, 0.0])),
                ("a13", Some([0.0, 0.0, 5.0])),
                ("a14", Some([3.0, 4.0, 0.0])),
            ],
        )],
    )?;
    // Command numbers: 5 is the plane, 7 the centroid of a7 and a8.
    apply(
        &app,
        &id,
        "geometry",
        &[
            add_geometry("centroid", in_s1(&["a1", "a2", "a3"]), None),
            add_geometry("point_at_fraction", in_s1(&["a1", "a2"]), Some(2.0)),
            add_geometry("point_at_distance", in_s1(&["a1", "a2"]), Some(1.5)),
            add_geometry("point_at_distance", in_s1(&["a5", "a6"]), Some(1.523)),
            add_geometry("line", in_s1(&["a1", "a2", "a3"]), None),
            add_geometry("plane", in_s1(&["a1", "a2", "a3"]), None),
            add_geometry("normal", vec![placed("s1", "a4"), of_object("$5")], None),
            add_geometry("centroid", in_s1(&["a7", "a8"]), None),
            add_geometry("point_at_fraction", in_s1(&["a7", "a8"]), Some(0.5)),
            add_geometry("plane", in_s1(&["a10", "a11", "a12"]), None),
            add_geometry(
                "point_at_fraction",
                vec![of_object("$7"), placed("s1", "a9")],
                Some(0.5),
            ),
            add_geometry("line", in_s1(&["a5", "a6"]), None),
            add_geometry("normal", vec![placed("s1", "a13"), of_object("$5")], None),
            add_geometry("normal", vec![placed("s1", "a14"), of_object("$5")], None),
            add_geometry("point_at_fraction", in_s1(&["a1", "a2"]), Some(-1.0)),
        ],
    )?;
    let geometry = ids_of_kind(&app, &id, "geometry")?;
    Ok(Kitchen {
        app,
        _directory: directory,
        id,
        geometry,
    })
}

/// The expected d2 and d3 of each kitchen object in creation order, by hand. d2 is in scene points
/// and d3 in angstrom. The comments give the arithmetic.
fn kitchen_expected() -> Vec<(&'static str, Value, Value)> {
    // 1 / sqrt(2): the components of the unit axes (-1, 1) / sqrt(2) and (1, -1) / sqrt(2).
    let half = 1.0 / 2f64.sqrt();
    vec![
        // The mean of (0, 0), (30, 0) and (0, 30) pt, and of (0, 0, 0), (3, 0, 0) and (0, 3, 0).
        (
            "centroid",
            json!({"state": "ok", "value": {"x": 10.0, "y": 10.0}}),
            json!({"state": "ok", "value": {"x": 1.0, "y": 1.0, "z": 0.0}}),
        ),
        // t = 2 from (0, 0) to (30, 0) pt is (60, 0); from (0, 0, 0) to (3, 0, 0) it is (6, 0, 0).
        (
            "point_at_fraction",
            json!({"state": "ok", "value": {"x": 60.0, "y": 0.0}}),
            json!({"state": "ok", "value": {"x": 6.0, "y": 0.0, "z": 0.0}}),
        ),
        // 1.5 angstrom along a 3 angstrom span is t = 0.5, which 2D reuses: (15, 0) pt.
        (
            "point_at_distance",
            json!({"state": "ok", "value": {"x": 15.0, "y": 0.0}}),
            json!({"state": "ok", "value": {"x": 1.5, "y": 0.0, "z": 0.0}}),
        ),
        // Without stored coordinates, 2D uses t = (1.523 / 1.523) x 30 pt / 40 pt = 0.75 on the
        // segment from (100, 0) to (100, 40): (100, 30).
        (
            "point_at_distance",
            json!({"state": "ok", "value": {"x": 100.0, "y": 30.0}}),
            json!({"state": "needs_3d"}),
        ),
        // Total least squares through the three points: origin (10, 10) pt and (1, 1, 0). The
        // principal axis is signed so that the last point (0, 30) is on the positive side of the
        // first point (0, 0), which gives (-1, 1) / sqrt(2).
        (
            "line",
            json!({"state": "ok", "value": {
                "origin": {"x": 10.0, "y": 10.0},
                "direction": {"x": -half, "y": half}}}),
            json!({"state": "ok", "value": {
                "origin": {"x": 1.0, "y": 1.0, "z": 0.0},
                "direction": {"x": -half, "y": half, "z": 0.0}}}),
        ),
        // The plane of the same points has origin (1, 1, 0) and normal (0, 0, 1), the cross
        // product (3, 0, 0) x (0, 3, 0) normalized. A plane has no 2D evaluation.
        (
            "plane",
            json!({"state": "not_applicable"}),
            json!({"state": "ok", "value": {
                "origin": {"x": 1.0, "y": 1.0, "z": 0.0},
                "normal": {"x": 0.0, "y": 0.0, "z": 1.0}}}),
        ),
        // (6, 0, 0) lies on that plane, so its foot is itself; the direction is the plane's normal.
        (
            "normal",
            json!({"state": "not_applicable"}),
            json!({"state": "ok", "value": {
                "origin": {"x": 6.0, "y": 0.0, "z": 0.0},
                "direction": {"x": 0.0, "y": 0.0, "z": 1.0}}}),
        ),
        // Two atoms at (50, 50) pt with the same coordinates.
        (
            "centroid",
            json!({"state": "coincident_points"}),
            json!({"state": "coincident_points"}),
        ),
        (
            "point_at_fraction",
            json!({"state": "coincident_points"}),
            json!({"state": "coincident_points"}),
        ),
        // (0, 0, 0), (1, 0, 0) and (2, 0, 0) are collinear, so no plane exists. No plane is 2D.
        (
            "plane",
            json!({"state": "not_applicable"}),
            json!({"state": "collinear_points"}),
        ),
        // The first point is the coincident centroid of item 7, so it has no point value.
        (
            "point_at_fraction",
            json!({"state": "basis_degenerate"}),
            json!({"state": "basis_degenerate"}),
        ),
        // Two points: origin (100, 20) and direction (0, 1), the unit vector from (100, 0) to
        // (100, 40). Without stored coordinates it needs 3D.
        (
            "line",
            json!({"state": "ok", "value": {
                "origin": {"x": 100.0, "y": 20.0},
                "direction": {"x": 0.0, "y": 1.0}}}),
            json!({"state": "needs_3d"}),
        ),
        // (0, 0, 5) is 5 angstrom above the plane z = 0, so its foot is (0, 0, 0).
        (
            "normal",
            json!({"state": "not_applicable"}),
            json!({"state": "ok", "value": {
                "origin": {"x": 0.0, "y": 0.0, "z": 0.0},
                "direction": {"x": 0.0, "y": 0.0, "z": 1.0}}}),
        ),
        // (3, 4, 0) is on the plane, so its foot is itself.
        (
            "normal",
            json!({"state": "not_applicable"}),
            json!({"state": "ok", "value": {
                "origin": {"x": 3.0, "y": 4.0, "z": 0.0},
                "direction": {"x": 0.0, "y": 0.0, "z": 1.0}}}),
        ),
        // t = -1: (0, 0) to (30, 0) pt gives (-30, 0), and (0, 0, 0) to (3, 0, 0) gives (-3, 0, 0).
        // A fraction beyond the first point is allowed.
        (
            "point_at_fraction",
            json!({"state": "ok", "value": {"x": -30.0, "y": 0.0}}),
            json!({"state": "ok", "value": {"x": -3.0, "y": 0.0, "z": 0.0}}),
        ),
    ]
}

#[test]
fn an_inspection_changes_nothing_and_an_unchanged_request_id_is_computed_again() -> TestResult {
    let (app, _directory) = application()?;
    let (id, centroid) = triangle(&app)?;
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
    assert_eq!(first["envelope"], "operation_result", "{first}");
    assert_eq!(first["operation"], "document.geometry_inspect", "{first}");
    assert_eq!(first["outcome"], "ok", "{first}");
    assert_eq!(first["model_id"], "chemifree-geometry-2", "{first}");
    assert_eq!(first["loss_report"], json!([]), "{first}");
    assert_eq!(
        first["document_revision"], before["document"]["revision"],
        "{first}"
    );
    assert_eq!(
        first["result"]["snapshot"]["document"], before["document"],
        "the snapshot is the exact document that was read"
    );
    assert_matches(
        "the centroid before any edit",
        &item(&first, &centroid)?["d2"],
        &json!({"state": "ok", "value": {"x": 10.0, "y": 10.0}}),
    );

    apply(
        &app,
        &id,
        "move-a1",
        &[
            json!({"op": "move_atoms", "atoms": ["a1"], "delta": {"x": 10.0, "y": 0.0},
                 "instance": "s1"}),
        ],
    )?;
    let after = inspect_all(&app, "same-id", &id)?;
    assert_eq!(
        after["document_revision"],
        json!(app.document(&id)?.document.revision),
        "the same request id reports the new revision"
    );
    assert_ne!(
        after["document_revision"], first["document_revision"],
        "the edit made a new revision"
    );
    // The mean of (10, 0), (30, 0) and (0, 30) pt is (40 / 3, 10) pt.
    assert_matches(
        "the centroid is computed again after the edit",
        &item(&after, &centroid)?["d2"],
        &json!({"state": "ok", "value": {"x": 40.0 / 3.0, "y": 10.0}}),
    );
    assert_eq!(
        item(&after, &centroid)?["d3"],
        item(&first, &centroid)?["d3"],
        "stored coordinates did not change, so 3D is the same"
    );
    Ok(())
}

#[test]
fn the_reply_has_the_documented_keys_and_a_value_only_in_state_ok() -> TestResult {
    let kitchen = kitchen()?;
    let reply = inspect_all(&kitchen.app, "shape", &kitchen.id)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(
        keys(&reply["result"]),
        ["measurements", "objects", "snapshot"],
        "{reply}"
    );
    let view = serde_json::to_value(kitchen.app.document(&kitchen.id)?)?;
    assert_eq!(
        reply["result"]["snapshot"]["document"], view["document"],
        "the snapshot is the exact document that was read"
    );
    assert_eq!(
        reply["document_revision"], view["document"]["revision"],
        "{reply}"
    );

    let expected = kitchen_expected();
    let entries = reply["result"]["objects"]
        .as_array()
        .ok_or("the reply lists no objects")?;
    assert_eq!(
        entries.len(),
        expected.len(),
        "one item per geometry object"
    );
    for (index, (entry, (kind, d2, d3))) in entries.iter().zip(&expected).enumerate() {
        let label = format!("object {index}");
        let id = kitchen
            .geometry
            .get(index)
            .ok_or("no kitchen geometry id")?;
        assert_eq!(keys(entry), ["d2", "d3", "geometry", "id"], "{label}");
        assert_eq!(entry["id"], id.as_str(), "{label}");
        assert_eq!(entry["geometry"], *kind, "{label}");
        assert_space_keys(&format!("{label} d2"), &entry["d2"]);
        assert_space_keys(&format!("{label} d3"), &entry["d3"]);
        assert_matches(&format!("{label} d2"), &entry["d2"], d2);
        assert_matches(&format!("{label} d3"), &entry["d3"], d3);
    }
    Ok(())
}

#[test]
fn point_at_distance_in_3d_takes_the_angstrom_fraction_and_2d_reuses_it() -> TestResult {
    let (app, _directory) = application()?;
    let id = created(&app, "ends")?;
    apply(
        &app,
        &id,
        "atoms",
        &[add_atom("C", 0.0, 0.0), add_atom("C", 30.0, 0.0)],
    )?;
    apply(
        &app,
        &id,
        "coordinates",
        &[set_xyz(
            "s1",
            &[("a1", Some([0.0, 0.0, 0.0])), ("a2", Some([3.0, 0.0, 0.0]))],
        )],
    )?;
    apply(
        &app,
        &id,
        "geometry",
        &[add_geometry(
            "point_at_distance",
            in_s1(&["a1", "a2"]),
            Some(1.5),
        )],
    )?;
    let object = only(ids_of_kind(&app, &id, "geometry")?)?;
    let reply = inspect_all(&app, "ends-inspect", &id)?;
    let found = item(&reply, &object)?;
    // 1.5 angstrom from (0, 0, 0) toward (3, 0, 0) is half of the 3 angstrom span: (1.5, 0, 0).
    assert_matches(
        "the 3D point",
        &found["d3"],
        &json!({"state": "ok", "value": {"x": 1.5, "y": 0.0, "z": 0.0}}),
    );
    // The 3D fraction 0.5 applied to the drawn ends (0, 0) and (30, 0) pt is (15, 0) pt. The
    // bond-length rule would give about (29.55, 0), so this assertion separates the two rules.
    assert_matches(
        "the 2D point reuses the 3D fraction",
        &found["d2"],
        &json!({"state": "ok", "value": {"x": 15.0, "y": 0.0}}),
    );
    Ok(())
}

#[test]
fn point_at_distance_without_coordinates_scales_the_bond_length_in_2d_and_follows_the_setting()
-> TestResult {
    let (app, _directory) = application()?;
    let id = created(&app, "bond-length")?;
    apply(
        &app,
        &id,
        "atoms",
        &[add_atom("C", 100.0, 0.0), add_atom("C", 100.0, 40.0)],
    )?;
    apply(
        &app,
        &id,
        "geometry",
        &[add_geometry(
            "point_at_distance",
            in_s1(&["a1", "a2"]),
            Some(1.523),
        )],
    )?;
    let object = only(ids_of_kind(&app, &id, "geometry")?)?;
    let before = inspect_all(&app, "default-bond", &id)?;
    let found = item(&before, &object)?;
    // 1.523 angstrom is one bond length, 30 pt by default: t = 30 / 40 = 0.75 on the segment from
    // (100, 0) to (100, 40), which gives (100, 30).
    assert_matches(
        "2D at the default bond length",
        &found["d2"],
        &json!({"state": "ok", "value": {"x": 100.0, "y": 30.0}}),
    );
    assert_matches(
        "no stored coordinates",
        &found["d3"],
        &json!({"state": "needs_3d"}),
    );

    apply(
        &app,
        &id,
        "settings",
        &[json!({"op": "update_settings", "bond_length_pt": 60.0})],
    )?;
    let after = inspect_all(&app, "bond-60", &id)?;
    // The same 1.523 angstrom is now 60 pt, so t = 60 / 40 = 1.5, which gives (100, 60).
    assert_matches(
        "2D after bond_length_pt is 60",
        &item(&after, &object)?["d2"],
        &json!({"state": "ok", "value": {"x": 100.0, "y": 60.0}}),
    );
    Ok(())
}

#[test]
fn line_sign_follows_the_last_point_of_the_basis_in_both_spaces() -> TestResult {
    let (app, _directory) = application()?;
    let id = created(&app, "line")?;
    apply(
        &app,
        &id,
        "atoms",
        &[
            add_atom("C", 0.0, 0.0),
            add_atom("C", 10.0, 0.0),
            add_atom("C", 20.0, 0.0),
        ],
    )?;
    apply(
        &app,
        &id,
        "coordinates",
        &[set_xyz(
            "s1",
            &[
                ("a1", Some([0.0, 0.0, 0.0])),
                ("a2", Some([1.0, 0.0, 0.0])),
                ("a3", Some([2.0, 0.0, 0.0])),
            ],
        )],
    )?;
    apply(
        &app,
        &id,
        "lines",
        &[
            add_geometry("line", in_s1(&["a1", "a2", "a3"]), None),
            add_geometry("line", in_s1(&["a3", "a2", "a1"]), None),
        ],
    )?;
    let lines = ids_of_kind(&app, &id, "geometry")?;
    let reply = inspect_all(&app, "lines-inspect", &id)?;
    // Both lines pass through the mean, (10, 0) pt and (1, 0, 0) angstrom. In basis order the last
    // point (20, 0) lies on the positive side of the first, so the direction is (1, 0).
    let forward = item(&reply, nth(&lines, 0)?)?;
    assert_matches(
        "basis order, 2D",
        &forward["d2"],
        &json!({"state": "ok", "value": {
            "origin": {"x": 10.0, "y": 0.0}, "direction": {"x": 1.0, "y": 0.0}}}),
    );
    assert_matches(
        "basis order, 3D",
        &forward["d3"],
        &json!({"state": "ok", "value": {
            "origin": {"x": 1.0, "y": 0.0, "z": 0.0},
            "direction": {"x": 1.0, "y": 0.0, "z": 0.0}}}),
    );
    // Reversed, the last point (0, 0) lies on the negative side, so the direction is (-1, 0).
    let backward = item(&reply, nth(&lines, 1)?)?;
    assert_matches(
        "reversed basis, 2D",
        &backward["d2"],
        &json!({"state": "ok", "value": {
            "origin": {"x": 10.0, "y": 0.0}, "direction": {"x": -1.0, "y": 0.0}}}),
    );
    assert_matches(
        "reversed basis, 3D",
        &backward["d3"],
        &json!({"state": "ok", "value": {
            "origin": {"x": 1.0, "y": 0.0, "z": 0.0},
            "direction": {"x": -1.0, "y": 0.0, "z": 0.0}}}),
    );
    Ok(())
}

#[test]
fn plane_sign_follows_the_first_three_non_collinear_points() -> TestResult {
    let (app, _directory) = application()?;
    let id = created(&app, "plane")?;
    apply(
        &app,
        &id,
        "atoms",
        &[
            add_atom("C", 0.0, 0.0),
            add_atom("C", 20.0, 0.0),
            add_atom("C", 0.0, 20.0),
            add_atom("C", 20.0, 20.0),
            add_atom("C", 100.0, 0.0),
            add_atom("C", 110.0, 0.0),
            add_atom("C", 100.0, 10.0),
        ],
    )?;
    apply(
        &app,
        &id,
        "coordinates",
        &[set_xyz(
            "s1",
            &[
                ("a1", Some([0.0, 0.0, 0.0])),
                ("a2", Some([2.0, 0.0, 0.0])),
                ("a3", Some([0.0, 2.0, 0.0])),
                ("a4", Some([2.0, 2.0, 0.0])),
                ("a5", Some([0.0, 0.0, 0.0])),
                ("a6", Some([1.0, 0.0, 0.0])),
                ("a7", Some([0.0, 1.0, 0.0])),
            ],
        )],
    )?;
    apply(
        &app,
        &id,
        "planes",
        &[
            add_geometry("plane", in_s1(&["a1", "a2", "a3", "a4"]), None),
            add_geometry("plane", in_s1(&["a1", "a3", "a2", "a4"]), None),
            add_geometry("plane", in_s1(&["a5", "a6", "a7"]), None),
        ],
    )?;
    let planes = ids_of_kind(&app, &id, "geometry")?;
    let reply = inspect_all(&app, "planes-inspect", &id)?;
    // Four coplanar points with origin (1, 1, 0). The first three give the cross product
    // (2, 0, 0) x (0, 2, 0), which points to +z. The reordered basis gives (0, 2, 0) x (2, 0, 0).
    assert_matches(
        "four points in basis order",
        &item(&reply, nth(&planes, 0)?)?["d3"],
        &json!({"state": "ok", "value": {
            "origin": {"x": 1.0, "y": 1.0, "z": 0.0}, "normal": {"x": 0.0, "y": 0.0, "z": 1.0}}}),
    );
    assert_matches(
        "four points, first three reordered",
        &item(&reply, nth(&planes, 1)?)?["d3"],
        &json!({"state": "ok", "value": {
            "origin": {"x": 1.0, "y": 1.0, "z": 0.0}, "normal": {"x": 0.0, "y": 0.0, "z": -1.0}}}),
    );
    // Three points (0, 0, 0), (1, 0, 0), (0, 1, 0): origin (1/3, 1/3, 0) and normal (0, 0, 1).
    assert_matches(
        "three points",
        &item(&reply, nth(&planes, 2)?)?["d3"],
        &json!({"state": "ok", "value": {
            "origin": {"x": 0.3333333333, "y": 0.3333333333, "z": 0.0},
            "normal": {"x": 0.0, "y": 0.0, "z": 1.0}}}),
    );
    for index in 0..3 {
        let label = format!("plane {index} in 2D");
        let plane = nth(&planes, index)?;
        assert_matches(
            &label,
            &item(&reply, plane)?["d2"],
            &json!({"state": "not_applicable"}),
        );
    }
    Ok(())
}

#[test]
fn needs_3d_follows_the_stored_coordinates_of_the_basis_and_returns_when_they_are_set_again()
-> TestResult {
    let (app, _directory) = application()?;
    let id = created(&app, "needs-3d")?;
    apply(
        &app,
        &id,
        "atoms",
        &[
            add_atom("C", 0.0, 0.0),
            add_atom("C", 30.0, 0.0),
            add_atom("C", 0.0, 30.0),
            add_atom("C", 60.0, 0.0),
        ],
    )?;
    apply(
        &app,
        &id,
        "coordinates",
        &[set_xyz(
            "s1",
            &[
                ("a1", Some([0.0, 0.0, 0.0])),
                ("a2", Some([3.0, 0.0, 0.0])),
                ("a3", Some([0.0, 3.0, 0.0])),
                ("a4", Some([6.0, 0.0, 0.0])),
            ],
        )],
    )?;
    apply(
        &app,
        &id,
        "geometry",
        &[
            add_geometry("plane", in_s1(&["a1", "a2", "a3"]), None),
            add_geometry("normal", vec![placed("s1", "a4"), of_object("$0")], None),
        ],
    )?;
    let objects = ids_of_kind(&app, &id, "geometry")?;
    let plane = nth(&objects, 0)?;
    let normal = nth(&objects, 1)?;
    let plane_value = json!({"state": "ok", "value": {
        "origin": {"x": 1.0, "y": 1.0, "z": 0.0}, "normal": {"x": 0.0, "y": 0.0, "z": 1.0}}});
    let normal_value = json!({"state": "ok", "value": {
        "origin": {"x": 6.0, "y": 0.0, "z": 0.0}, "direction": {"x": 0.0, "y": 0.0, "z": 1.0}}});

    let whole = inspect_all(&app, "whole", &id)?;
    assert_matches(
        "plane with all coordinates",
        &item(&whole, plane)?["d3"],
        &plane_value,
    );
    assert_matches(
        "normal with all coordinates",
        &item(&whole, normal)?["d3"],
        &normal_value,
    );

    apply(&app, &id, "clear", &[set_xyz("s1", &[("a1", None)])])?;
    let cleared = inspect_all(&app, "cleared", &id)?;
    assert_matches(
        "plane with a cleared basis atom",
        &item(&cleared, plane)?["d3"],
        &json!({"state": "needs_3d"}),
    );
    assert_matches(
        "normal on that plane",
        &item(&cleared, normal)?["d3"],
        &json!({"state": "needs_3d"}),
    );
    assert_matches(
        "a plane has no 2D evaluation",
        &item(&cleared, plane)?["d2"],
        &json!({"state": "not_applicable"}),
    );

    apply(
        &app,
        &id,
        "restore",
        &[set_xyz("s1", &[("a1", Some([0.0, 0.0, 0.0]))])],
    )?;
    let restored = inspect_all(&app, "restored", &id)?;
    assert_matches(
        "plane after its coordinates are set again",
        &item(&restored, plane)?["d3"],
        &plane_value,
    );
    assert_matches(
        "normal after its coordinates are set again",
        &item(&restored, normal)?["d3"],
        &normal_value,
    );
    Ok(())
}

#[test]
fn mixed_instances_are_reported_in_3d_only() -> TestResult {
    let (app, _directory) = application()?;
    let id = created(&app, "mixed")?;
    apply(
        &app,
        &id,
        "atoms",
        &[add_atom("C", 0.0, 0.0), add_atom("C", 30.0, 0.0)],
    )?;
    apply(
        &app,
        &id,
        "coordinates",
        &[set_xyz(
            "s1",
            &[("a1", Some([0.0, 0.0, 0.0])), ("a2", Some([3.0, 0.0, 0.0]))],
        )],
    )?;
    apply(
        &app,
        &id,
        "second-instance",
        &[json!({"op": "add_instance", "offset": {"x": 200.0, "y": 0.0}})],
    )?;
    apply(
        &app,
        &id,
        "centroids",
        &[
            add_geometry(
                "centroid",
                vec![placed("s1", "a1"), placed("s2", "a1")],
                None,
            ),
            add_geometry("centroid", in_s1(&["a1", "a2"]), None),
        ],
    )?;
    let centroids = ids_of_kind(&app, &id, "geometry")?;
    let reply = inspect_all(&app, "mixed-inspect", &id)?;
    // The placements of a1 are (0, 0) pt in s1 and (200, 0) pt in s2, so the 2D mean is (100, 0).
    // The basis spans two instances, so 3D is mixed_instances.
    let spanning = item(&reply, nth(&centroids, 0)?)?;
    assert_matches(
        "two instances, 2D",
        &spanning["d2"],
        &json!({"state": "ok", "value": {"x": 100.0, "y": 0.0}}),
    );
    assert_matches(
        "two instances, 3D",
        &spanning["d3"],
        &json!({"state": "mixed_instances"}),
    );
    // One instance: the mean of (0, 0) and (30, 0) pt is (15, 0); of (0, 0, 0) and (3, 0, 0) it is
    // (1.5, 0, 0).
    let single = item(&reply, nth(&centroids, 1)?)?;
    assert_matches(
        "one instance, 2D",
        &single["d2"],
        &json!({"state": "ok", "value": {"x": 15.0, "y": 0.0}}),
    );
    assert_matches(
        "one instance, 3D",
        &single["d3"],
        &json!({"state": "ok", "value": {"x": 1.5, "y": 0.0, "z": 0.0}}),
    );
    Ok(())
}

#[test]
fn the_tolerance_is_one_millionth_in_the_evaluation_unit_on_each_side() -> TestResult {
    let (app, _directory) = application()?;
    let id = created(&app, "tolerance")?;
    apply(
        &app,
        &id,
        "atoms",
        &[
            add_atom("C", 100.0, 0.0),
            add_atom("C", 110.0, 0.0),
            add_atom("C", 100.0, 20.0),
            add_atom("C", 110.0, 20.0),
        ],
    )?;
    apply(
        &app,
        &id,
        "coordinates",
        &[set_xyz(
            "s1",
            &[
                ("a1", Some([1.0, 1.0, 1.0])),
                ("a2", Some([1.0, 1.0, 1.0000005])),
                ("a3", Some([1.0, 1.0, 1.0])),
                ("a4", Some([1.0, 1.0, 1.000002])),
            ],
        )],
    )?;
    apply(
        &app,
        &id,
        "centroids",
        &[
            add_geometry("centroid", in_s1(&["a1", "a2"]), None),
            add_geometry("centroid", in_s1(&["a3", "a4"]), None),
        ],
    )?;
    let centroids = ids_of_kind(&app, &id, "geometry")?;
    let reply = inspect_all(&app, "tolerance-inspect", &id)?;
    // The first pair is 5e-7 angstrom apart, inside 1e-6, so its 3D points coincide.
    let inside = item(&reply, nth(&centroids, 0)?)?;
    assert_matches(
        "5e-7 apart is coincident in 3D",
        &inside["d3"],
        &json!({"state": "coincident_points"}),
    );
    assert_matches(
        "the same pair is 2D ok, the mean of (100, 0) and (110, 0)",
        &inside["d2"],
        &json!({"state": "ok", "value": {"x": 105.0, "y": 0.0}}),
    );
    // The second pair is 2e-6 apart, outside 1e-6, so the mean is (1, 1, 1.000001).
    let outside = item(&reply, nth(&centroids, 1)?)?;
    assert_matches(
        "2e-6 apart is not coincident",
        &outside["d3"],
        &json!({"state": "ok", "value": {"x": 1.0, "y": 1.0, "z": 1.000001}}),
    );
    assert_matches(
        "the second pair in 2D, the mean of (100, 20) and (110, 20)",
        &outside["d2"],
        &json!({"state": "ok", "value": {"x": 105.0, "y": 20.0}}),
    );
    Ok(())
}

#[test]
fn the_objects_filter_lists_the_named_objects_in_drawing_order_and_an_empty_filter_lists_none()
-> TestResult {
    let (app, _directory) = application()?;
    let (id, geometry, _graphic) = with_graphic(&app)?;
    let first = nth(&geometry, 0)?;
    let second = nth(&geometry, 1)?;

    let both = inspect(
        &app,
        "both",
        &json!({"document_id": id, "objects": [second, first]}),
    )?;
    assert_eq!(both["outcome"], "ok", "{both}");
    assert_eq!(
        listed(&both),
        [first, second],
        "drawing order, whatever order the filter names"
    );
    let one = inspect(
        &app,
        "one",
        &json!({"document_id": id, "objects": [second]}),
    )?;
    assert_eq!(listed(&one), [second], "only the named object");
    let none = inspect(&app, "none", &json!({"document_id": id, "objects": []}))?;
    assert_eq!(none["outcome"], "ok", "{none}");
    assert!(
        listed(&none).is_empty(),
        "an empty filter names no object: {none}"
    );
    let all = inspect_all(&app, "all", &id)?;
    assert_eq!(
        listed(&all),
        [first, second],
        "without a filter every geometry object is listed"
    );

    let empty = created(&app, "no-geometry")?;
    let unlisted = inspect_all(&app, "no-geometry-inspect", &empty)?;
    assert_eq!(unlisted["outcome"], "ok", "{unlisted}");
    assert_eq!(
        unlisted["result"]["objects"],
        json!([]),
        "a document without geometry lists none"
    );
    Ok(())
}

#[test]
fn the_objects_filter_refuses_unknown_graphic_instance_malformed_repeated_and_extra_input()
-> TestResult {
    let (app, _directory) = application()?;
    let (id, geometry, graphic) = with_graphic(&app)?;
    let first = nth(&geometry, 0)?;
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
            json!({"document_id": id, "objects": [first, first]}),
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
fn two_dimensional_moves_change_only_the_two_dimensional_evaluation() -> TestResult {
    let (app, _directory) = application()?;
    let (id, centroid) = triangle(&app)?;
    let before = inspect_all(&app, "before-move", &id)?;
    apply(
        &app,
        &id,
        "move",
        &[
            json!({"op": "move_atoms", "atoms": ["a1"], "delta": {"x": 10.0, "y": 0.0},
                 "instance": "s1"}),
        ],
    )?;
    let after = inspect_all(&app, "after-move", &id)?;
    assert_matches(
        "2D before the move",
        &item(&before, &centroid)?["d2"],
        &json!({"state": "ok", "value": {"x": 10.0, "y": 10.0}}),
    );
    // a1 moves from (0, 0) to (10, 0) pt, so the mean is (40 / 3, 10) pt.
    assert_matches(
        "2D after the move",
        &item(&after, &centroid)?["d2"],
        &json!({"state": "ok", "value": {"x": 40.0 / 3.0, "y": 10.0}}),
    );
    assert_eq!(
        item(&after, &centroid)?["d3"],
        item(&before, &centroid)?["d3"],
        "a 2D move leaves the stored coordinates, so 3D is bit-identical"
    );
    Ok(())
}

#[test]
fn every_number_in_every_reply_is_finite() -> TestResult {
    let kitchen = kitchen()?;
    let reply = inspect_all(&kitchen.app, "finite", &kitchen.id)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_finite("the kitchen reply", &reply);
    let filtered = inspect(
        &kitchen.app,
        "finite-filter",
        &json!({"document_id": kitchen.id, "objects": kitchen.geometry}),
    )?;
    assert_eq!(filtered["outcome"], "ok", "{filtered}");
    assert_finite("the filtered reply", &filtered);
    Ok(())
}
