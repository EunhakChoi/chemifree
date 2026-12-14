//! Orbital placement (P37 S4a) through the public contract. `place_orbital` adds an ordinary orbital at an
//! atom or a point geometry object, turned toward an optional direction (an atom, a point object or a line)
//! and then by `offset_deg`. The placement is 2D only and keeps no link to its basis. Every expected position
//! and angle is worked out by hand from the contract (pt with y growing down, up 0 and clockwise), never read
//! from the code under test. The wire helpers are in `support/image_wire.rs`.

use serde_json::{Value, json};

#[path = "support/image_wire.rs"]
mod image_wire;

use image_wire::{
    App, EPSILON, TestResult, app, assert_point, call, create, history, id_of, line_command,
    point_of, revision_of, snapshot, transact,
};

/// The nine orbital kinds by their wire names. The placement formula is the same for each kind.
const KINDS: [&str; 9] = [
    "s",
    "oval",
    "lobe",
    "p",
    "hybrid_plus",
    "hybrid_minus",
    "dz2_plus",
    "dz2_minus",
    "dxy",
];

/// The keys of an ordinary orbital record, sorted.
const RECORD_KEYS: [&str; 9] = [
    "angle_deg",
    "color",
    "fill",
    "id",
    "kind",
    "orbital",
    "parent",
    "position",
    "size",
];

/// The six fixture atoms a1 to a6 of placement s1: carbons with no bond, at these positions in pt.
const ATOMS: [(&str, f64, f64); 6] = [
    ("a1", 100.0, 100.0),
    ("a2", 100.0, 60.0),
    ("a3", 140.0, 100.0),
    ("a4", 100.0, 140.0),
    ("a5", 60.0, 100.0),
    ("a6", 130.0, 70.0),
];

/// The atoms that turn an orbital at a1 (100, 100) pt, each with the angle that the contract gives it: up 0,
/// right 90, down 180, left 270, and up-right 45 for d = (30, -30).
const DIRECTIONS: [(&str, f64); 5] = [
    ("a2", 0.0),
    ("a3", 90.0),
    ("a4", 180.0),
    ("a5", 270.0),
    ("a6", 45.0),
];

/// The angle table: the atom that gives the direction (none for a free angle), the offset in degrees
/// (none for the default 0) and the angle that the contract gives.
const OFFSETS: [(Option<&str>, Option<f64>, f64); 8] = [
    (Some("a2"), Some(-90.0), 270.0),
    (Some("a3"), Some(300.0), 30.0),
    (Some("a5"), Some(100.0), 10.0),
    (None, None, 0.0),
    (None, Some(450.0), 90.0),
    (None, Some(-30.0), 330.0),
    (None, Some(720.5), 0.5),
    (None, Some(-0.0), 0.0),
];

/// A basis entry that names atom `atom` of scene instance `instance`.
fn placed(instance: &str, atom: &str) -> Value {
    json!({"instance": instance, "atom": atom})
}

/// A basis entry that names the geometry object `object`, an ID or a `$N` reference.
fn object_entry(object: &str) -> Value {
    json!({"object": object})
}

/// The basis of atoms a1 and a3 of placement s1: 40 pt apart along the x axis.
fn a1_and_a3() -> Value {
    json!([placed("s1", "a1"), placed("s1", "a3")])
}

/// The `add_geometry` command for an object of kind `kind` on `basis`.
fn geometry(kind: &str, basis: Value) -> Value {
    json!({"op": "add_geometry", "geometry": kind, "basis": basis})
}

/// The `place_orbital` command for an orbital of kind `orbital` at `at`, turned toward `direction` when one
/// is given. A test adds `offset_deg`, `size`, `fill`, `color`, `parent` or `index` with `with`.
fn place(orbital: &str, at: Value, direction: Option<Value>) -> Value {
    let mut command = json!({"op": "place_orbital", "orbital": orbital, "at": at});
    if let Some(direction) = direction {
        command["direction"] = direction;
    }
    command
}

/// `command` with `key` set to `value`.
fn with(mut command: Value, key: &str, value: Value) -> Value {
    command[key] = value;
    command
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

/// The scene objects of document view `view`, in scene order.
fn scene_objects(view: &Value) -> TestResult<&Vec<Value>> {
    let objects = view["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the view lists no scene objects")?;
    Ok(objects)
}

/// The IDs of the scene objects of `view` whose kind is `kind`, in scene order.
fn ids_of_kind(view: &Value, kind: &str) -> TestResult<Vec<String>> {
    scene_objects(view)?
        .iter()
        .filter(|object| object["kind"] == kind)
        .map(id_of)
        .collect()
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

/// The IDs of the instances of `view`, in view order.
fn instance_ids(view: &Value) -> TestResult<Vec<String>> {
    let instances = view["document"]["scene"]["instances"]
        .as_array()
        .ok_or("the view lists no instances")?;
    instances.iter().map(id_of).collect()
}

/// The scene references of document view `view`.
fn references_of(view: &Value) -> Value {
    view["document"]["scene"]["references"].clone()
}

/// The IDs that `after` holds and `before` does not, in `after` order.
fn fresh(before: &[String], after: &[String]) -> Vec<String> {
    after
        .iter()
        .filter(|id| !before.contains(id))
        .cloned()
        .collect()
}

/// Sends `command` as one transaction, which must be accepted, and returns the ID of the one object of kind
/// `kind` that it adds.
fn add_one(application: &App, id: &str, kind: &str, command: Value) -> TestResult<String> {
    let before = ids_of_kind(&snapshot(application, id)?, kind)?;
    let reply = accepted(application, id, json!([command]))?;
    let after = ids_of_kind(&snapshot(application, id)?, kind)?;
    let added = fresh(&before, &after);
    match added.as_slice() {
        [only] => Ok(only.clone()),
        other => Err(format!("one {kind} must be added, found {}: {reply}", other.len()).into()),
    }
}

/// Places one orbital with `command` and returns its stored record.
fn place_one(application: &App, id: &str, command: Value) -> TestResult<Value> {
    let orbital = add_one(application, id, "orbital", command)?;
    record_of(&snapshot(application, id)?, &orbital)
}

/// The stored record of the only orbital of `view`.
fn only_orbital(view: &Value) -> TestResult<Value> {
    let orbitals = ids_of_kind(view, "orbital")?;
    match orbitals.as_slice() {
        [only] => record_of(view, only),
        other => Err(format!("one orbital must exist, found {}", other.len()).into()),
    }
}

/// A new document with the fixture atoms in placement s1 and no bond. Its atoms are named a1 to a6 in order.
fn atoms_document(application: &App) -> TestResult<String> {
    let id = create(application)?;
    let commands: Vec<Value> = ATOMS
        .iter()
        .map(|(_, x, y)| json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": y}}))
        .collect();
    accepted(application, &id, Value::Array(commands))?;
    let names: Vec<&str> = ATOMS.iter().map(|(name, _, _)| *name).collect();
    assert_eq!(
        atom_ids(&snapshot(application, &id)?)?,
        names,
        "the fixture names its atoms a1 to a6"
    );
    Ok(id)
}

/// The `position` of an orbital record, in pt.
fn position_of(record: &Value) -> TestResult<(f64, f64)> {
    point_of(&record["position"])
}

/// The `angle_deg` of an orbital record.
fn angle_of(record: &Value) -> TestResult<f64> {
    record["angle_deg"]
        .as_f64()
        .ok_or_else(|| format!("an orbital record has no angle_deg: {record}").into())
}

/// Asserts that an orbital record has exactly the nine keys of an ordinary orbital.
fn assert_record_keys(label: &str, record: &Value) -> TestResult {
    let object = record
        .as_object()
        .ok_or("an orbital is not a JSON object")?;
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys, RECORD_KEYS,
        "{label}: the record has exactly these keys: {record}"
    );
    Ok(())
}

/// Asserts that an orbital record sits at `position` in pt and turns to `angle`, within `EPSILON`.
fn assert_placed(label: &str, record: &Value, position: (f64, f64), angle: f64) -> TestResult {
    assert_point(label, position_of(record)?, position);
    let actual = angle_of(record)?;
    assert!(
        (actual - angle).abs() <= EPSILON,
        "{label}: angle {actual} is not {angle}: {record}"
    );
    Ok(())
}

/// As `assert_placed`, but the angle must have the same bits as `angle`, so a value one ulp away and a
/// negative zero both fail.
fn assert_placed_exact(
    label: &str,
    record: &Value,
    position: (f64, f64),
    angle: f64,
) -> TestResult {
    assert_point(label, position_of(record)?, position);
    let actual = angle_of(record)?;
    assert_eq!(
        actual.to_bits(),
        angle.to_bits(),
        "{label}: angle {actual} is not {angle} bit for bit: {record}"
    );
    Ok(())
}

/// Sends `parameters` for `operation` under the fixed request ID `request_id`, as its JSON reply. A second
/// send with the same ID is a replay.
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

/// The document of `view` without its revision, to compare across undo and redo, which advance the revision.
fn content(view: &Value) -> Value {
    let mut document = view["document"].clone();
    if let Some(map) = document.as_object_mut() {
        map.remove("revision");
    }
    document
}

/// A group of two graphic lines in document `id`, and its ID.
fn make_group(application: &App, id: &str) -> TestResult<String> {
    let first = add_one(
        application,
        id,
        "graphic",
        line_command((0.0, 0.0), (10.0, 0.0)),
    )?;
    let second = add_one(
        application,
        id,
        "graphic",
        line_command((0.0, 5.0), (10.0, 5.0)),
    )?;
    add_one(
        application,
        id,
        "group",
        json!({"op": "group", "objects": [first, second]}),
    )
}

/// Every kind turns toward each direction from a1 by the formula of the contract: the position is a1's, and
/// the angle has the bits of the hand-derived value.
#[test]
fn cardinal_and_diagonal_directions() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    for kind in KINDS {
        for (atom, angle) in DIRECTIONS {
            let label = format!("{kind} at a1 toward {atom}");
            let command = place(kind, placed("s1", "a1"), Some(placed("s1", atom)));
            let record = place_one(&application, &id, command)?;
            assert_placed_exact(&label, &record, (100.0, 100.0), angle)?;
        }
    }
    Ok(())
}

/// The offset wraps into [0, 360), a free angle is the offset alone, and a negative zero comes out positive.
#[test]
fn offset_wraps_and_no_direction() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    for kind in KINDS {
        for (atom, offset, angle) in OFFSETS {
            let label = format!("{kind} toward {atom:?} with offset {offset:?}");
            let direction = atom.map(|atom| placed("s1", atom));
            let mut command = place(kind, placed("s1", "a1"), direction);
            if let Some(offset) = offset {
                command = with(command, "offset_deg", json!(offset));
            }
            let record = place_one(&application, &id, command)?;
            assert_placed_exact(&label, &record, (100.0, 100.0), angle)?;
        }
    }
    Ok(())
}

/// An ordinary orbital: exactly the nine keys and the add_orbital defaults, and the size bounds, the fill,
/// the colour, and a group parent with its index, all stored as given.
#[test]
fn ordinary_record_and_bounds() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    for kind in KINDS {
        let label = format!("{kind} by default");
        let record = place_one(&application, &id, place(kind, placed("s1", "a1"), None))?;
        assert_record_keys(&label, &record)?;
        assert_eq!(record["kind"], "orbital", "{label}: {record}");
        assert_eq!(record["orbital"], kind, "{label}: {record}");
        assert_eq!(
            record["parent"],
            Value::Null,
            "{label}: a page root: {record}"
        );
        assert_placed_exact(&label, &record, (100.0, 100.0), 0.0)?;
        assert_eq!(
            record["size"],
            json!(20.0),
            "{label}: the default size: {record}"
        );
        assert_eq!(
            record["fill"], "open",
            "{label}: the default fill: {record}"
        );
        assert_eq!(
            record["color"],
            Value::Null,
            "{label}: the default colour: {record}"
        );
    }
    for size in [4.0, 200.0] {
        let label = format!("p at size {size}");
        let command = with(place("p", placed("s1", "a1"), None), "size", json!(size));
        let record = place_one(&application, &id, command)?;
        assert_eq!(record["size"], json!(size), "{label}: {record}");
    }
    let command = with(
        with(
            place("p", placed("s1", "a1"), None),
            "fill",
            json!("shaded"),
        ),
        "color",
        json!("#00FF00"),
    );
    let record = place_one(&application, &id, command)?;
    assert_eq!(record["fill"], "shaded", "a shaded p: {record}");
    assert_eq!(record["color"], "#00FF00", "a green p: {record}");
    let group = make_group(&application, &id)?;
    let command = with(
        with(place("p", placed("s1", "a1"), None), "parent", json!(group)),
        "index",
        json!(0),
    );
    let record = place_one(&application, &id, command)?;
    assert_eq!(
        record["parent"],
        json!(group),
        "the parent is the group: {record}"
    );
    let children = record_of(&snapshot(&application, &id)?, &group)?["children"].clone();
    assert_eq!(
        children.as_array().and_then(|list| list.first()),
        Some(&record["id"]),
        "index 0 puts the orbital first in its group: {children}"
    );
    Ok(())
}

/// `at` names an atom, a centroid, a point at a fraction, a point at a distance (with no xyz, so the document
/// bond length of 30 pt scales it), or an atom of a second placement that an offset moves.
#[test]
fn at_targets() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    let centroid = add_one(
        &application,
        &id,
        "geometry",
        geometry("centroid", a1_and_a3()),
    )?;
    let fraction = add_one(
        &application,
        &id,
        "geometry",
        with(
            geometry("point_at_fraction", a1_and_a3()),
            "value",
            json!(0.25),
        ),
    )?;
    let distance = add_one(
        &application,
        &id,
        "geometry",
        with(
            geometry("point_at_distance", a1_and_a3()),
            "value",
            json!(0.7615),
        ),
    )?;
    let before = instance_ids(&snapshot(&application, &id)?)?;
    accepted(
        &application,
        &id,
        json!([{"op": "add_instance", "source": "s1", "offset": {"x": 100, "y": 40}}]),
    )?;
    let added = fresh(&before, &instance_ids(&snapshot(&application, &id)?)?);
    let [second] = added.as_slice() else {
        return Err(format!("one instance must be added, found {}", added.len()).into());
    };

    let at_centroid = place_one(&application, &id, place("p", object_entry(&centroid), None))?;
    assert_placed(
        "the centroid of a1 and a3",
        &at_centroid,
        (120.0, 100.0),
        0.0,
    )?;
    let at_fraction = place_one(&application, &id, place("p", object_entry(&fraction), None))?;
    assert_placed(
        "a point at fraction 0.25 from a1 to a3",
        &at_fraction,
        (110.0, 100.0),
        0.0,
    )?;
    let at_distance = place_one(&application, &id, place("p", object_entry(&distance), None))?;
    assert_placed(
        "a point at distance 0.7615 from a1 to a3",
        &at_distance,
        (115.0, 100.0),
        0.0,
    )?;
    let at_second = place_one(&application, &id, place("p", placed(second, "a1"), None))?;
    assert_placed(
        "a1 of the second placement, offset by (100, 40)",
        &at_second,
        (200.0, 140.0),
        0.0,
    )?;
    // d = (200, 140) - (100, 100) = (100, 40): a direction may name an atom of the other placement.
    let across = place_one(
        &application,
        &id,
        place("p", placed("s1", "a1"), Some(placed(second, "a1"))),
    )?;
    assert_placed(
        "a1 of s1 toward a1 of the second placement",
        &across,
        (100.0, 100.0),
        111.801409486352,
    )?;
    Ok(())
}

/// A direction is an atom, a point object (its vector from `at`) or a line (its fitted direction, signed so
/// that the last point projects after the first).
#[test]
fn direction_kinds_and_line_sign() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    let centroid = add_one(
        &application,
        &id,
        "geometry",
        geometry("centroid", a1_and_a3()),
    )?;
    let forward = add_one(&application, &id, "geometry", geometry("line", a1_and_a3()))?;
    let backward = add_one(
        &application,
        &id,
        "geometry",
        geometry("line", json!([placed("s1", "a3"), placed("s1", "a1")])),
    )?;

    // From a2 (100, 60) toward the centroid (120, 100): d = (20, 40).
    let toward_centroid = place_one(
        &application,
        &id,
        place("p", placed("s1", "a2"), Some(object_entry(&centroid))),
    )?;
    assert_placed(
        "a2 toward the centroid of a1 and a3",
        &toward_centroid,
        (100.0, 60.0),
        153.434948822922,
    )?;
    let along = place_one(
        &application,
        &id,
        place("p", placed("s1", "a1"), Some(object_entry(&forward))),
    )?;
    assert_placed(
        "a1 along the line from a1 to a3",
        &along,
        (100.0, 100.0),
        90.0,
    )?;
    let against = place_one(
        &application,
        &id,
        place("p", placed("s1", "a1"), Some(object_entry(&backward))),
    )?;
    assert_placed(
        "a1 along the line from a3 to a1",
        &against,
        (100.0, 100.0),
        270.0,
    )?;
    Ok(())
}

/// `$0` names the centroid of the same transaction, and `$1` names the orbital, which the selection after holds.
#[test]
fn dollar_n_in_one_transaction() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    let revision = revision_of(&snapshot(&application, &id)?)?;
    let reply = call(
        &application,
        "document.transaction",
        json!({
            "document_id": id,
            "expected_revision": revision,
            "commands": [
                geometry("centroid", a1_and_a3()),
                place("p", object_entry("$0"), Some(placed("s1", "a2"))),
            ],
            "selection_after": {"objects": ["$1"], "atoms": [], "bonds": []},
        }),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let view = snapshot(&application, &id)?;
    let orbital = only_orbital(&view)?;
    let orbital_id = id_of(&orbital)?;
    assert_eq!(
        reply["result"]["document"]["selection"],
        json!({"objects": [orbital_id], "atoms": [], "bonds": []}),
        "$1 names the new orbital in the selection after: {reply}"
    );
    // d = a2 - (120, 100) = (-20, -40), so the angle is atan2(-20, 40) in degrees, normalised.
    assert_placed(
        "$0 is the centroid of a1 and a3",
        &orbital,
        (120.0, 100.0),
        333.434948822922,
    )?;
    Ok(())
}

/// A move earlier in the same transaction is seen by the placement that follows it.
#[test]
fn earlier_move_is_seen() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let moved = atoms_document(&application)?;
    accepted(
        &application,
        &moved,
        json!([
            {"op": "move_atoms", "atoms": ["a2"], "instance": "s1", "delta": {"x": 40, "y": 40}},
            place("p", placed("s1", "a1"), Some(placed("s1", "a2"))),
        ]),
    )?;
    let record = only_orbital(&snapshot(&application, &moved)?)?;
    assert_placed(
        "a2 moved to (140, 100) before the placement",
        &record,
        (100.0, 100.0),
        90.0,
    )?;

    let unmoved = atoms_document(&application)?;
    let record = place_one(
        &application,
        &unmoved,
        place("p", placed("s1", "a1"), Some(placed("s1", "a2"))),
    )?;
    assert_placed(
        "a2 at (100, 60) without the move",
        &record,
        (100.0, 100.0),
        0.0,
    )?;
    Ok(())
}

/// Placement reads 2D only: stored xyz, whether set, changed or cleared, leaves the placed orbital unchanged.
#[test]
fn two_d_only() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    let centroid = add_one(
        &application,
        &id,
        "geometry",
        geometry("centroid", a1_and_a3()),
    )?;
    accepted(
        &application,
        &id,
        json!([set_command(
            "s1",
            &[("a1", Some([0.0, 0.0, 0.0])), ("a3", Some([0.0, 0.0, 5.0]))]
        )]),
    )?;
    let record = place_one(
        &application,
        &id,
        place("p", object_entry(&centroid), Some(placed("s1", "a2"))),
    )?;
    assert_placed(
        "the 2D centroid, though the basis has xyz with different z",
        &record,
        (120.0, 100.0),
        333.434948822922,
    )?;
    let orbital = id_of(&record)?;

    accepted(
        &application,
        &id,
        json!([set_command(
            "s1",
            &[("a1", Some([1.0, 2.0, 3.0])), ("a3", Some([4.0, 5.0, 6.0]))]
        )]),
    )?;
    assert_eq!(
        record_of(&snapshot(&application, &id)?, &orbital)?,
        record,
        "changing the xyz of the basis leaves the orbital unchanged"
    );
    accepted(
        &application,
        &id,
        json!([set_command("s1", &[("a1", None), ("a3", None)])]),
    )?;
    assert_eq!(
        record_of(&snapshot(&application, &id)?, &orbital)?,
        record,
        "clearing the xyz of the basis leaves the orbital unchanged"
    );
    Ok(())
}

/// A placed orbital keeps no link to its basis: moving or deleting the basis atoms, or deleting the object it
/// was placed at, leaves it as it was, and placing adds no scene reference.
#[test]
fn no_link_after_placing() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    let references_before = references_of(&snapshot(&application, &id)?);
    let record = place_one(
        &application,
        &id,
        place("p", placed("s1", "a1"), Some(placed("s1", "a2"))),
    )?;
    let orbital = id_of(&record)?;
    assert_eq!(
        references_of(&snapshot(&application, &id)?),
        references_before,
        "placing adds no scene reference"
    );

    accepted(
        &application,
        &id,
        json!([{"op": "move_atoms", "atoms": ["a1"], "instance": "s1", "delta": {"x": 10, "y": 10}}]),
    )?;
    assert_eq!(
        record_of(&snapshot(&application, &id)?, &orbital)?,
        record,
        "moving the basis atom leaves the orbital"
    );

    accepted(
        &application,
        &id,
        json!([{"op": "delete_atoms", "atoms": ["a1", "a2"]}]),
    )?;
    let view = snapshot(&application, &id)?;
    assert_eq!(
        record_of(&view, &orbital)?,
        record,
        "deleting the basis atoms leaves the orbital"
    );
    assert_eq!(
        references_of(&view),
        references_before,
        "deleting the basis atoms adds no scene reference"
    );

    let centroid = add_one(
        &application,
        &id,
        "geometry",
        geometry("centroid", json!([placed("s1", "a4"), placed("s1", "a5")])),
    )?;
    let at_centroid = place_one(&application, &id, place("p", object_entry(&centroid), None))?;
    assert_placed(
        "the centroid of a4 and a5",
        &at_centroid,
        (80.0, 120.0),
        0.0,
    )?;
    accepted(
        &application,
        &id,
        json!([{"op": "delete_objects", "objects": [centroid], "mode": "object_only"}]),
    )?;
    let centred_id = id_of(&at_centroid)?;
    assert_eq!(
        record_of(&snapshot(&application, &id)?, &centred_id)?,
        at_centroid,
        "deleting the centroid leaves the orbital placed at it"
    );
    Ok(())
}

/// Undo removes the orbital, redo restores it exactly as placed, and a replayed request returns the recorded
/// reply and adds nothing.
#[test]
fn undo_redo_replay() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    let before = snapshot(&application, &id)?;
    let parameters = json!({
        "document_id": id,
        "expected_revision": revision_of(&before)?,
        "commands": [place("p", placed("s1", "a1"), Some(placed("s1", "a2")))],
    });
    let added = send_as(
        &application,
        "orbital-place",
        "document.transaction",
        parameters.clone(),
    )?;
    assert_eq!(added["outcome"], "ok", "{added}");
    let after = snapshot(&application, &id)?;
    assert_eq!(
        ids_of_kind(&after, "orbital")?.len(),
        1,
        "one orbital is placed: {after}"
    );

    history(&application, &id, "history.undo")?;
    assert_eq!(
        content(&snapshot(&application, &id)?),
        content(&before),
        "undo removes the orbital and restores the document"
    );
    history(&application, &id, "history.redo")?;
    assert_eq!(
        content(&snapshot(&application, &id)?),
        content(&after),
        "redo restores the orbital exactly as placed"
    );

    let replayed = send_as(
        &application,
        "orbital-place",
        "document.transaction",
        parameters,
    )?;
    assert_eq!(
        replayed, added,
        "the same request ID replays the recorded reply"
    );
    let replay_view = snapshot(&application, &id)?;
    assert_eq!(
        content(&replay_view),
        content(&after),
        "a replay changes nothing"
    );
    assert_eq!(
        ids_of_kind(&replay_view, "orbital")?.len(),
        1,
        "a replay adds no second orbital"
    );
    Ok(())
}

/// A saved copy reopens with the same orbital: the same nine keys, the same values and the same ID.
#[test]
fn save_reopen_ordinary_orbital() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    let record = place_one(
        &application,
        &id,
        place("p", placed("s1", "a1"), Some(placed("s1", "a2"))),
    )?;
    let orbital = id_of(&record)?;
    let before = snapshot(&application, &id)?;
    let copied = application.save_as(
        &id,
        Some("orbital-place-save-as"),
        revision_of(&before)?,
        None,
    )?;
    let copy_id = copied.copy.document.id.clone();
    assert_ne!(copy_id, id, "the copy is a new document");
    drop(application);

    let reopened = app(directory.path());
    let stored = record_of(&snapshot(&reopened, &copy_id)?, &orbital)?;
    assert_record_keys("the reopened orbital", &stored)?;
    assert_eq!(
        stored, record,
        "the saved copy keeps the orbital record exactly"
    );
    Ok(())
}

/// The accepted reply has no loss and no model, and the catalog lists `place_orbital` as a supported and
/// executable part of the transaction, which the scene tree carries.
#[test]
fn reply_and_catalog() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = atoms_document(&application)?;
    let reply = accepted(
        &application,
        &id,
        json!([place("p", placed("s1", "a1"), Some(placed("s1", "a2")))]),
    )?;
    assert_eq!(reply["loss_report"], json!([]), "{reply}");
    assert_eq!(reply["model_id"], Value::Null, "{reply}");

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
    let part = parts
        .iter()
        .find(|part| part["id"] == "place_orbital")
        .ok_or("the catalog has no place_orbital row")?;
    assert_eq!(part["representation"], "supported", "{part}");
    assert_eq!(part["execution"], "executable", "{part}");
    let scene_tree = parts
        .iter()
        .find(|part| part["id"] == "scene_tree")
        .ok_or("the catalog has no scene_tree capability")?;
    let carried = scene_tree["commands"]
        .as_array()
        .ok_or("scene_tree names no commands")?;
    assert!(
        carried.contains(&json!("place_orbital")),
        "scene_tree is carried out by place_orbital: {scene_tree}"
    );
    Ok(())
}
