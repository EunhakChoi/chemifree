//! Orbital placement refusals (P37 S4a): each `place_orbital` row that is refused, with its reason, its
//! command index and the document state that it leaves alone; the order of the checks; the scene
//! object limit; the malformed requests that never reach the domain; and the non-finite offset that
//! only the domain can express. The fixture reads its object IDs back from the snapshot. The wire
//! helpers are in `support/image_wire.rs`.

use chemifree_domain::document::{
    Atom, AtomId, AtomRef, Command, Document, DocumentId, EditError, NewAtomPositions, Point,
};
use chemifree_domain::element::Element;
use chemifree_domain::scene::{
    GeometryBasisRef, GeometryState, MAX_OBJECTS, OrbitalFill, OrbitalKind,
};
use serde_json::{Value, json};

#[path = "support/image_wire.rs"]
mod image_wire;

use image_wire::{
    App, TestResult, app, assert_point, create, id_of, line_command, point_of, snapshot, transact,
};

/// The 3D coordinates, in angstrom, of a1 to a3. They are not collinear, so the plane and the normal
/// of the fixture have a value in 3D.
const A1_XYZ: [f64; 3] = [1.5, -2.25, 0.125];
const A2_XYZ: [f64; 3] = [0.5, 0.25, -0.75];
const A3_XYZ: [f64; 3] = [-7.0, 4.0, 0.0];

/// The diagnostic reasons that these tests name.
const PLACEMENT_INVALID: &str = "orbital_placement_invalid";
const PLACEMENT_UNAVAILABLE: &str = "orbital_placement_unavailable";
const ORBITAL_INVALID: &str = "orbital_invalid";
const OBJECT_UNKNOWN: &str = "object_unknown";
const OBJECT_KIND_MISMATCH: &str = "object_kind_mismatch";
const INDEX_OUT_OF_RANGE: &str = "index_out_of_range";
const OBJECT_LIMIT: &str = "object_limit";

/// The slack allowed for an exact expected angle, in degrees.
const TOLERANCE: f64 = 1e-9;

/// One row of the refusal table: its label, the command that it sends after a rename, the reason
/// that it must give, and the fragment that its diagnostic message must contain, when there is one.
type Refusal = (&'static str, Value, &'static str, Option<&'static str>);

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

/// The add command of a carbon atom at (`x`, `y`) pt in instance s1.
fn carbon(x: f64, y: f64) -> Value {
    json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": y}})
}

/// The `add_geometry` command for an object of kind `kind` on `basis`.
fn geometry(kind: &str, basis: Value) -> Value {
    json!({"op": "add_geometry", "geometry": kind, "basis": basis})
}

/// The `add_measurement` command for a measurement of kind `kind` on `basis`.
fn measure(kind: &str, basis: Value) -> Value {
    json!({"op": "add_measurement", "measurement": kind, "basis": basis})
}

/// `command` with `key` set to `value`.
fn with(mut command: Value, key: &str, value: Value) -> Value {
    command[key] = value;
    command
}

/// The transaction command that renames the document. It is the first command of each refused
/// transaction, so every refusal must roll it back.
fn rename(title: &str) -> Value {
    json!({"op": "rename", "title": title})
}

/// The `place_orbital` command of a `p` orbital at `at`, with every other field defaulted.
fn place(at: Value) -> Value {
    json!({"op": "place_orbital", "orbital": "p", "at": at})
}

/// The `place_orbital` command of a `p` orbital at `at`, turned toward `direction`.
fn place_towards(at: Value, direction: Value) -> Value {
    with(place(at), "direction", direction)
}

/// The `place_orbital` command of a `p` orbital at atom a1 of instance s1.
fn place_on_a1() -> Value {
    place(placed("s1", "a1"))
}

/// The `set_atom_coordinates_3d` command that stores `atoms` of instance s1.
fn set_coordinates(atoms: &[(&str, [f64; 3])]) -> Value {
    let entries: Vec<Value> = atoms
        .iter()
        .map(|(atom, [x, y, z])| json!({"atom": atom, "xyz": {"x": x, "y": y, "z": z}}))
        .collect();
    json!({"op": "set_atom_coordinates_3d", "instance": "s1", "atoms": entries})
}

/// Sends `commands` to document `id` as one transaction, which must be accepted.
fn accepted(application: &App, id: &str, commands: Value) -> TestResult<Value> {
    let reply = transact(application, id, commands)?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply)
}

/// The document with its revision, and the session's undo, redo and unsaved counts: what a refused
/// transaction must leave alone.
fn state(view: &Value) -> Value {
    json!({
        "document": view["document"],
        "undo_depth": view["session"]["undo_depth"],
        "redo_depth": view["session"]["redo_depth"],
        "unsaved_changes": view["session"]["unsaved_changes"],
    })
}

/// The scene objects of a snapshot view, in scene order.
fn scene_objects(view: &Value) -> TestResult<&[Value]> {
    view["document"]["scene"]["objects"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("the snapshot lists no scene objects: {view}").into())
}

/// The ID of the one scene object of `view` for which `matches` holds.
fn only_id(view: &Value, what: &str, matches: impl Fn(&Value) -> bool) -> TestResult<String> {
    let mut ids = Vec::new();
    for object in scene_objects(view)? {
        if matches(object) {
            ids.push(id_of(object)?);
        }
    }
    match ids.as_slice() {
        [single] => Ok(single.clone()),
        other => Err(format!("expected one {what}, found {}", other.len()).into()),
    }
}

/// The ID of the one geometry object of kind `geometry` whose basis is `basis`.
fn geometry_on(view: &Value, geometry: &str, basis: &Value) -> TestResult<String> {
    only_id(view, geometry, |object| {
        object["kind"] == "geometry" && object["geometry"] == geometry && object["basis"] == *basis
    })
}

/// Asserts that `reply` refuses its request as an invalid command that names `command_index` and the
/// reason `reason` (none when it is `None`), and that it returns no result. `label` says which case
/// failed.
fn assert_refused(reply: &Value, label: &str, reason: Option<&str>, command_index: u64) {
    assert_eq!(reply["outcome"], "error", "{label}: {reply}");
    assert_eq!(reply["result"], Value::Null, "{label}: {reply}");
    let diagnostic = &reply["diagnostics"][0];
    assert_eq!(diagnostic["code"], "invalid_command", "{label}: {reply}");
    assert_eq!(
        diagnostic["details"]["command_index"], command_index,
        "{label}: {reply}"
    );
    let expected = reason.map_or(Value::Null, |reason| json!(reason));
    assert_eq!(
        diagnostic["details"]["reason"], expected,
        "{label}: {reply}"
    );
}

/// Asserts that `reply` refuses its request as a malformed request, which names no command and no
/// reason. `label` says which case failed.
fn assert_invalid_request(reply: &Value, label: &str) {
    assert_eq!(reply["outcome"], "error", "{label}: {reply}");
    let diagnostic = &reply["diagnostics"][0];
    assert_eq!(diagnostic["code"], "invalid_request", "{label}: {reply}");
    assert_eq!(
        diagnostic["details"]["command_index"],
        Value::Null,
        "{label}: {reply}"
    );
    assert_eq!(
        diagnostic["details"]["reason"],
        Value::Null,
        "{label}: {reply}"
    );
}

/// The fixture document, and the IDs of the objects that the refusal rows name, read back from its
/// snapshot.
struct Fixture {
    id: String,
    /// A line object through a1 and a3.
    line: String,
    /// A plane through a1, a2 and a3.
    plane: String,
    /// A normal of a2 and the plane.
    normal: String,
    /// A centroid of the coincident atoms a4 and a5.
    centroid: String,
    /// A line through the coincident atoms a4 and a5.
    coincident_line: String,
    /// A point_at_fraction of value 100 on a7 and a8, which is at (200000, 0) pt in 2D.
    far: String,
    /// A distance measurement of a1 and a3.
    measurement: String,
    /// A line graphic.
    graphic: String,
}

/// A document in which instance s1 holds a1 to a9, a second instance s2 is offset by (100, 40) pt,
/// and each object that the rows name exists. a4 and a5 coincide at (50, 50). a6 is 5e-7 pt from a1,
/// and a9 is 1e-5 pt from a1.
fn build_fixture(application: &App) -> TestResult<Fixture> {
    let id = create(application)?;
    accepted(
        application,
        &id,
        json!([
            carbon(100.0, 100.0),
            carbon(100.0, 60.0),
            carbon(140.0, 100.0),
            carbon(50.0, 50.0),
            carbon(50.0, 50.0),
            carbon(100.0000005, 100.0),
            carbon(0.0, 0.0),
            carbon(2000.0, 0.0),
            carbon(100.00001, 100.0),
        ]),
    )?;
    accepted(
        application,
        &id,
        json!([set_coordinates(&[
            ("a1", A1_XYZ),
            ("a2", A2_XYZ),
            ("a3", A3_XYZ),
        ])]),
    )?;
    accepted(
        application,
        &id,
        json!([{"op": "add_instance", "source": "s1", "offset": {"x": 100, "y": 40}}]),
    )?;
    accepted(
        application,
        &id,
        json!([
            line_command((0.0, 50.0), (20.0, 50.0)),
            measure("distance", on_atoms(&["a1", "a3"])),
        ]),
    )?;
    accepted(
        application,
        &id,
        json!([
            geometry("line", on_atoms(&["a1", "a3"])),
            geometry("plane", on_atoms(&["a1", "a2", "a3"])),
            geometry("normal", json!([placed("s1", "a2"), object_entry("$1")])),
            geometry("centroid", on_atoms(&["a4", "a5"])),
            geometry("line", on_atoms(&["a4", "a5"])),
            with(
                geometry("point_at_fraction", on_atoms(&["a7", "a8"])),
                "value",
                json!(100.0),
            ),
        ]),
    )?;
    let view = snapshot(application, &id)?;
    Ok(Fixture {
        line: geometry_on(&view, "line", &on_atoms(&["a1", "a3"]))?,
        plane: geometry_on(&view, "plane", &on_atoms(&["a1", "a2", "a3"]))?,
        normal: only_id(&view, "normal", |object| {
            object["kind"] == "geometry" && object["geometry"] == "normal"
        })?,
        centroid: geometry_on(&view, "centroid", &on_atoms(&["a4", "a5"]))?,
        coincident_line: geometry_on(&view, "line", &on_atoms(&["a4", "a5"]))?,
        far: geometry_on(&view, "point_at_fraction", &on_atoms(&["a7", "a8"]))?,
        measurement: only_id(&view, "measurement", |object| {
            object["kind"] == "measurement"
        })?,
        graphic: only_id(&view, "graphic", |object| object["kind"] == "graphic")?,
        id,
    })
}

/// The rows of the refusal table. Each command is sent after a rename, so it is the second command of
/// its transaction. Each row must be refused with its reason, and must leave the state unchanged.
fn refusal_rows(fixture: &Fixture) -> Vec<Refusal> {
    let a1 = || placed("s1", "a1");
    vec![
        (
            "an atom that names no atom",
            place(placed("s1", "a99")),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "an atom of an unknown instance",
            place(placed("s99", "a1")),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "an object that names no object",
            place(object_entry("s999")),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a line as at",
            place(object_entry(&fixture.line)),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a plane as at",
            place(object_entry(&fixture.plane)),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a normal as at",
            place(object_entry(&fixture.normal)),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a measurement as at",
            place(object_entry(&fixture.measurement)),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a graphic as at",
            place(object_entry(&fixture.graphic)),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a direction atom that names no atom",
            place_towards(a1(), placed("s1", "a99")),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a direction object that names no object",
            place_towards(a1(), object_entry("s999")),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a plane as direction",
            place_towards(a1(), object_entry(&fixture.plane)),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a normal as direction",
            place_towards(a1(), object_entry(&fixture.normal)),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a measurement as direction",
            place_towards(a1(), object_entry(&fixture.measurement)),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "a direction that is the at entry",
            place_towards(a1(), a1()),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "at its own $1",
            place(object_entry("$1")),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "at a forward $2",
            place(object_entry("$2")),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "at $0, which names the rename",
            place(object_entry("$0")),
            PLACEMENT_INVALID,
            None,
        ),
        (
            "at a centroid of coincident atoms",
            place(object_entry(&fixture.centroid)),
            PLACEMENT_UNAVAILABLE,
            Some("coincident_points"),
        ),
        (
            "a direction that is a centroid of coincident atoms",
            place_towards(a1(), object_entry(&fixture.centroid)),
            PLACEMENT_UNAVAILABLE,
            Some("coincident_points"),
        ),
        (
            "a direction that is a line of coincident atoms",
            place_towards(a1(), object_entry(&fixture.coincident_line)),
            PLACEMENT_UNAVAILABLE,
            Some("coincident_points"),
        ),
        (
            "a direction atom at the position of at",
            place_towards(placed("s1", "a4"), placed("s1", "a5")),
            PLACEMENT_UNAVAILABLE,
            Some("coincident_points"),
        ),
        (
            "a direction atom 5e-7 pt from at",
            place_towards(a1(), placed("s1", "a6")),
            PLACEMENT_UNAVAILABLE,
            Some("coincident_points"),
        ),
    ]
}

#[test]
fn refusal_table_refuses_every_row_and_keeps_the_state() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let fixture = build_fixture(&application)?;
    let before = state(&snapshot(&application, &fixture.id)?);
    for (label, command, reason, fragment) in refusal_rows(&fixture) {
        let reply = transact(
            &application,
            &fixture.id,
            json!([rename("rollback"), command]),
        )?;
        assert_refused(&reply, label, Some(reason), 1);
        if let Some(fragment) = fragment {
            let message = reply["diagnostics"][0]["message"]
                .as_str()
                .unwrap_or_default();
            assert!(
                message.contains(fragment),
                "{label}: the message names the state {fragment}: {reply}"
            );
        }
        assert_eq!(
            state(&snapshot(&application, &fixture.id)?),
            before,
            "{label}: a refused transaction changes nothing"
        );
    }
    Ok(())
}

#[test]
fn duplicate_after_dollar_n_is_one_entry_and_is_refused() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    let before = state(&snapshot(&application, &id)?);
    let reply = transact(
        &application,
        &id,
        json!([
            carbon(10.0, 10.0),
            place_towards(placed("s1", "$0"), placed("s1", "$0")),
        ]),
    )?;
    assert_refused(&reply, "the same $0 twice", Some(PLACEMENT_INVALID), 1);
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "the atom that the first command added is rolled back"
    );
    Ok(())
}

#[test]
fn a_direction_just_above_the_threshold_is_accepted() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let fixture = build_fixture(&application)?;
    // a9 lies 1e-5 pt to the right of a1, which is above the 1e-6 pt threshold.
    accepted(
        &application,
        &fixture.id,
        json!([place_towards(placed("s1", "a1"), placed("s1", "a9"))]),
    )?;
    let view = snapshot(&application, &fixture.id)?;
    let orbital = scene_objects(&view)?
        .iter()
        .find(|object| object["kind"] == "orbital")
        .ok_or("the placed orbital is missing")?;
    assert_point(
        "the orbital is at a1",
        point_of(&orbital["position"])?,
        (100.0, 100.0),
    );
    let angle = orbital["angle_deg"]
        .as_f64()
        .ok_or("the placed orbital has no angle")?;
    assert!(
        (angle - 90.0).abs() <= TOLERANCE,
        "a direction to the right turns the orbital to 90 degrees, got {angle}"
    );
    Ok(())
}

#[test]
fn orbital_field_checks_keep_the_orbital_invalid_code() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let fixture = build_fixture(&application)?;
    let before = state(&snapshot(&application, &fixture.id)?);
    let rows = [
        ("a size of 3.99", with(place_on_a1(), "size", json!(3.99))),
        (
            "a size of 200.01",
            with(place_on_a1(), "size", json!(200.01)),
        ),
        (
            "a shaded hybrid_plus",
            with(
                with(place_on_a1(), "orbital", json!("hybrid_plus")),
                "fill",
                json!("shaded"),
            ),
        ),
        (
            "a colour with a lower-case hex digit",
            with(place_on_a1(), "color", json!("#ff0000")),
        ),
    ];
    for (label, command) in rows {
        let reply = transact(
            &application,
            &fixture.id,
            json!([rename("rollback"), command]),
        )?;
        assert_refused(&reply, label, Some(ORBITAL_INVALID), 1);
        assert_eq!(
            state(&snapshot(&application, &fixture.id)?),
            before,
            "{label}: a refused transaction changes nothing"
        );
    }
    Ok(())
}

#[test]
fn a_position_beyond_the_coordinate_bound_is_refused_without_a_reason() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let fixture = build_fixture(&application)?;
    let before = state(&snapshot(&application, &fixture.id)?);
    let reply = transact(
        &application,
        &fixture.id,
        json!([rename("rollback"), place(object_entry(&fixture.far))]),
    )?;
    assert_refused(&reply, "a far point", None, 1);
    assert_eq!(
        state(&snapshot(&application, &fixture.id)?),
        before,
        "a refused position changes nothing"
    );
    Ok(())
}

#[test]
fn placement_checks_run_in_the_documented_order() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let fixture = build_fixture(&application)?;
    let before = state(&snapshot(&application, &fixture.id)?);
    let rows: [(&str, Value, Option<&str>); 5] = [
        (
            "an unknown atom with a size of 300",
            with(place(placed("s1", "a99")), "size", json!(300)),
            Some(PLACEMENT_INVALID),
        ),
        (
            "a coincident direction with a size of 300",
            with(
                place_towards(placed("s1", "a4"), placed("s1", "a5")),
                "size",
                json!(300),
            ),
            Some(PLACEMENT_UNAVAILABLE),
        ),
        (
            "a far point with a size of 300",
            with(place(object_entry(&fixture.far)), "size", json!(300)),
            None,
        ),
        (
            "a far point with a coincident centroid direction",
            place_towards(object_entry(&fixture.far), object_entry(&fixture.centroid)),
            Some(PLACEMENT_UNAVAILABLE),
        ),
        (
            "a size of 300 with an unknown parent",
            with(
                with(place_on_a1(), "size", json!(300)),
                "parent",
                json!("s999"),
            ),
            Some(ORBITAL_INVALID),
        ),
    ];
    for (label, command, reason) in rows {
        let reply = transact(
            &application,
            &fixture.id,
            json!([rename("rollback"), command]),
        )?;
        assert_refused(&reply, label, reason, 1);
        assert_eq!(
            state(&snapshot(&application, &fixture.id)?),
            before,
            "{label}: a refused transaction changes nothing"
        );
    }
    Ok(())
}

#[test]
fn a_parent_or_index_that_does_not_fit_is_refused() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let fixture = build_fixture(&application)?;
    let before = state(&snapshot(&application, &fixture.id)?);
    let rows = [
        (
            "a parent that names no object",
            with(place_on_a1(), "parent", json!("s999")),
            OBJECT_UNKNOWN,
        ),
        (
            "a parent that is an instance",
            with(place_on_a1(), "parent", json!("s1")),
            OBJECT_KIND_MISMATCH,
        ),
        (
            "an index past the last object",
            with(place_on_a1(), "index", json!(99)),
            INDEX_OUT_OF_RANGE,
        ),
    ];
    for (label, command, reason) in rows {
        let reply = transact(
            &application,
            &fixture.id,
            json!([rename("rollback"), command]),
        )?;
        assert_refused(&reply, label, Some(reason), 1);
        assert_eq!(
            state(&snapshot(&application, &fixture.id)?),
            before,
            "{label}: a refused transaction changes nothing"
        );
    }
    Ok(())
}

#[test]
fn a_placement_beyond_the_scene_object_limit_is_refused() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    accepted(&application, &id, json!([carbon(0.0, 0.0)]))?;
    let mut count = scene_objects(&snapshot(&application, &id)?)?.len();
    // Fill the scene to one object short of the limit, in batches of at most 500 orbitals.
    while count + 1 < MAX_OBJECTS {
        let batch = (MAX_OBJECTS - 1 - count).min(500);
        let orbitals: Vec<Value> = (0..batch)
            .map(|index| {
                json!({
                    "op": "add_orbital",
                    "orbital": "s",
                    "position": {"x": 300 + index % 50 * 4, "y": 300 + index / 50 * 4},
                })
            })
            .collect();
        accepted(&application, &id, Value::Array(orbitals))?;
        count += batch;
    }
    // The placement that fills the last slot is accepted; the next one is refused.
    accepted(&application, &id, json!([place_on_a1()]))?;
    let view = snapshot(&application, &id)?;
    assert_eq!(
        scene_objects(&view)?.len(),
        MAX_OBJECTS,
        "the scene is full"
    );
    let before = state(&view);
    let reply = transact(
        &application,
        &id,
        json!([rename("rollback"), place_on_a1()]),
    )?;
    assert_refused(
        &reply,
        "a placement beyond the limit",
        Some(OBJECT_LIMIT),
        1,
    );
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "a refused placement changes nothing"
    );
    Ok(())
}

#[test]
fn malformed_placements_are_invalid_requests() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let fixture = build_fixture(&application)?;
    let before = state(&snapshot(&application, &fixture.id)?);
    let rows = [
        (
            "an angle_deg key",
            with(place_on_a1(), "angle_deg", json!(90)),
        ),
        (
            "a position key",
            with(place_on_a1(), "position", json!({"x": 1, "y": 2})),
        ),
        (
            "a null direction",
            with(place_on_a1(), "direction", Value::Null),
        ),
        (
            "a null offset_deg",
            with(place_on_a1(), "offset_deg", Value::Null),
        ),
        (
            "an unknown shape",
            with(place_on_a1(), "orbital", json!("d")),
        ),
        (
            "a fill that is not one",
            with(place_on_a1(), "fill", json!("hatched")),
        ),
        (
            "a direction without an atom",
            with(place_on_a1(), "direction", json!({"instance": "s1"})),
        ),
        ("no at", json!({"op": "place_orbital", "orbital": "p"})),
    ];
    for (label, command) in rows {
        let reply = transact(
            &application,
            &fixture.id,
            json!([rename("rollback"), command]),
        )?;
        assert_invalid_request(&reply, label);
        assert_eq!(
            state(&snapshot(&application, &fixture.id)?),
            before,
            "{label}: a malformed request changes nothing"
        );
    }
    // An at that is not an object ID is refused by the command conversion, which names its index.
    let reply = transact(
        &application,
        &fixture.id,
        json!([rename("rollback"), place(object_entry("x9"))]),
    )?;
    assert_refused(&reply, "an at that is not an object ID", None, 1);
    assert_eq!(
        state(&snapshot(&application, &fixture.id)?),
        before,
        "a refused object ID changes nothing"
    );
    Ok(())
}

/// A carbon atom, which the domain adds to a placement.
fn carbon_atom() -> TestResult<Atom> {
    let element = Element::from_symbol("C").ok_or("C is not an element symbol")?;
    Ok(Atom::from(element))
}

#[test]
fn a_non_finite_offset_is_refused_before_the_coincident_direction() -> TestResult {
    let id =
        DocumentId::parse("orbital-offset").ok_or("orbital-offset is not a document identifier")?;
    let mut document = Document::new(id, "Non-finite offset")?;
    document.apply(&[
        Command::AddAtom {
            atom: carbon_atom()?,
            positions: NewAtomPositions::Single(Point::new(10.0, 10.0)?),
            bond_to: None,
        },
        Command::AddAtom {
            atom: carbon_atom()?,
            positions: NewAtomPositions::Single(Point::new(10.0, 10.0)?),
            bond_to: None,
        },
    ])?;
    let atoms: Vec<AtomId> = document.atoms().map(|(atom, _)| atom).collect();
    let [first, second] = atoms.as_slice() else {
        return Err("the two added atoms are missing".into());
    };
    let instance = document.first_instance();
    let before = document.clone();
    // Atoms `first` and `second` coincide, so a finite offset reaches the coincidence check.
    let placement = |offset_deg: f64| Command::PlaceOrbital {
        orbital: OrbitalKind::P,
        at: GeometryBasisRef::Atom {
            instance,
            atom: AtomRef::Id(*first),
        },
        direction: Some(GeometryBasisRef::Atom {
            instance,
            atom: AtomRef::Id(*second),
        }),
        offset_deg,
        size: 20.0,
        fill: OrbitalFill::Open,
        color: None,
        parent: None,
        index: None,
    };
    for offset_deg in [f64::NAN, f64::INFINITY] {
        let refusal = document.apply(&[placement(offset_deg)]).err();
        assert_eq!(
            refusal.map(|error| error.error),
            Some(EditError::OrbitalPlacementInvalid),
            "an offset of {offset_deg} is refused by the domain before the coincident direction"
        );
        assert_eq!(
            document, before,
            "a refused offset of {offset_deg} changes nothing"
        );
    }
    let control = document.apply(&[placement(0.0)]).err();
    assert_eq!(
        control.map(|error| error.error),
        Some(EditError::OrbitalPlacementUnavailable(
            GeometryState::CoincidentPoints
        )),
        "a finite offset reaches the coincidence check"
    );
    assert_eq!(document, before, "the coincident direction changes nothing");
    Ok(())
}
