//! Stored 3D atom coordinates over the operation boundary (P37 S1a): `set_atom_coordinates_3d` and its
//! refusals, the atom and placement views, undo and redo, the 2D and graph edits that keep or drop the
//! stored values, the native clipboards, page duplicate and save as copy. Every check compares the bit
//! patterns of the stored values, so a changed value, a changed sign or a lost coordinate fails where it
//! happens. The wire helpers are in `support/image_wire.rs`.

use std::collections::BTreeMap;

use chemifree_domain::document::{Coordinate3d, EditError};
use serde_json::{Value, json};

#[path = "support/image_wire.rs"]
mod image_wire;

use image_wire::{App, TestResult, app, call, create, history, revision_of, snapshot, transact};

/// The bit patterns of one stored coordinate: x, y and z.
type Bits = [u64; 3];

/// One placement of an atom in a scene instance, as the document view shows it.
#[derive(Clone, Debug, PartialEq)]
struct Placement {
    x: f64,
    y: f64,
    xyz: Option<Bits>,
}

/// Every placement of a document view, keyed by instance ID and atom ID.
type Placements = BTreeMap<(String, String), Placement>;

/// Coordinates the tests store. `A1` holds exact binary fractions; `A2` holds decimals whose bit
/// patterns only a lossless round trip keeps.
const A1: [f64; 3] = [1.5, -2.25, 0.125];
const A2: [f64; 3] = [0.1, 0.2, 0.3];
const A3: [f64; 3] = [-7.0, 4.0, 0.0];

/// The bit patterns of `xyz`: a tolerance would hide a change, and `==` would equate -0.0 with 0.0.
fn bits(xyz: [f64; 3]) -> Bits {
    xyz.map(f64::to_bits)
}

/// The bit patterns of an `xyz` object of a view.
fn bits_of(xyz: &Value) -> TestResult<Bits> {
    let component = |axis: &str| -> TestResult<u64> {
        let value = xyz[axis]
            .as_f64()
            .ok_or_else(|| format!("{xyz} has no number for {axis}"))?;
        Ok(value.to_bits())
    };
    Ok([component("x")?, component("y")?, component("z")?])
}

/// The stored coordinate of a view object, or `None` when the object has no `xyz` key. The views leave
/// the key out when there is no coordinate, so a `null` here is an error.
fn stored(object: &Value) -> TestResult<Option<Bits>> {
    object.get("xyz").map(bits_of).transpose()
}

/// The items of a JSON array.
fn array(value: &Value) -> TestResult<&[Value]> {
    match value.as_array() {
        Some(items) => Ok(items.as_slice()),
        None => Err(format!("expected an array: {value}").into()),
    }
}

/// The text in field `key` of `object`.
fn text(object: &Value, key: &str) -> TestResult<String> {
    let value = object[key]
        .as_str()
        .ok_or_else(|| format!("{object} has no text for {key}"))?;
    Ok(value.to_owned())
}

/// The number in field `key` of `object`.
fn number(object: &Value, key: &str) -> TestResult<f64> {
    let value = object[key]
        .as_f64()
        .ok_or_else(|| format!("{object} has no number for {key}"))?;
    Ok(value)
}

/// Every placement of a document view (`scene.instances[].positions[]`).
fn placements(view: &Value) -> TestResult<Placements> {
    let mut map = Placements::new();
    for instance in array(&view["document"]["scene"]["instances"])? {
        let instance_id = text(instance, "id")?;
        for position in array(&instance["positions"])? {
            let placed = Placement {
                x: number(position, "x")?,
                y: number(position, "y")?,
                xyz: stored(position)?,
            };
            map.insert((instance_id.clone(), text(position, "atom")?), placed);
        }
    }
    Ok(map)
}

/// Every atom's stored coordinate in the atom view (`document.atoms[]`), keyed by atom ID.
fn atom_coordinates(view: &Value) -> TestResult<BTreeMap<String, Option<Bits>>> {
    let mut map = BTreeMap::new();
    for atom in array(&view["document"]["atoms"])? {
        map.insert(text(atom, "id")?, stored(atom)?);
    }
    Ok(map)
}

/// The atom IDs of a document view, in view order.
fn atom_ids(view: &Value) -> TestResult<Vec<String>> {
    array(&view["document"]["atoms"])?
        .iter()
        .map(|atom| text(atom, "id"))
        .collect()
}

/// The stored coordinate of `atom` as the atom view shows it, and as its placement in `instance` shows it.
fn coordinates_of(
    view: &Value,
    instance: &str,
    atom: &str,
) -> TestResult<(Option<Bits>, Option<Bits>)> {
    let atoms = atom_coordinates(view)?;
    let in_atom_view = *atoms
        .get(atom)
        .ok_or_else(|| format!("no atom {atom} in the view"))?;
    let all = placements(view)?;
    let in_placement = all
        .get(&(instance.to_owned(), atom.to_owned()))
        .and_then(|placed| placed.xyz);
    Ok((in_atom_view, in_placement))
}

/// What undo, redo and refusals must leave unchanged: the document view with its revision, and the
/// session's undo, redo and unsaved counts. Recovery-draft fields are left out, since autosave timing
/// changes them without any edit.
fn state(view: &Value) -> Value {
    json!({
        "document": view["document"],
        "undo_depth": view["session"]["undo_depth"],
        "redo_depth": view["session"]["redo_depth"],
        "unsaved_changes": view["session"]["unsaved_changes"],
    })
}

/// Asserts that `reply` refused its request with the invalid-command code and the given `reason` (absent
/// when `None`), and that the diagnostic names `command_index` when one is given.
fn assert_refused(reply: &Value, reason: Option<&str>, command_index: Option<u64>) {
    let diagnostic = &reply["diagnostics"][0];
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert_eq!(reply["result"], Value::Null, "{reply}");
    assert_eq!(diagnostic["code"], "invalid_command", "{reply}");
    assert_eq!(
        diagnostic["details"].get("reason").and_then(Value::as_str),
        reason,
        "{reply}"
    );
    assert_eq!(
        diagnostic["details"]
            .get("command_index")
            .and_then(Value::as_u64),
        command_index,
        "{reply}"
    );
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

/// One `add_atom` command for a carbon at `x` on the line y = 0 of the only placement.
fn carbon(x: f64) -> Value {
    json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": 0.0}})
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

/// A new document whose only placement holds `chain(count)`.
fn chain_document(application: &App, count: usize) -> TestResult<String> {
    let id = create(application)?;
    let reply = transact(application, &id, chain(count))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(id)
}

/// Stores `atoms` of `instance` in one transaction, and returns its reply.
fn set_xyz(
    application: &App,
    id: &str,
    instance: &str,
    atoms: &[(&str, Option<[f64; 3]>)],
) -> TestResult<Value> {
    let reply = transact(application, id, json!([set_command(instance, atoms)]))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply)
}

/// Three carbons in s1 with a coordinate on each atom, and s2, a copy of s1 moved by (100, 40) pt whose
/// atoms carry the same coordinates.
fn two_placements(application: &App) -> TestResult<String> {
    let id = chain_document(application, 3)?;
    set_xyz(
        application,
        &id,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2)), ("a3", Some(A3))],
    )?;
    let reply = transact(
        application,
        &id,
        json!([{"op": "add_instance", "source": "s1", "offset": {"x": 100, "y": 40}}]),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(id)
}

/// The ID that the next `add_atom` creates in a document of two carbons. The same history gives the same
/// ID in every such document, so a second document can name it inside one transaction.
fn next_atom_id(application: &App) -> TestResult<String> {
    let id = chain_document(application, 2)?;
    let before = atom_ids(&snapshot(application, &id)?)?;
    let reply = transact(application, &id, json!([carbon(120.0)]))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let created: Vec<String> = atom_ids(&snapshot(application, &id)?)?
        .into_iter()
        .filter(|atom| !before.contains(atom))
        .collect();
    let [carbon_id] = created.as_slice() else {
        return Err(format!("one carbon must be created: {reply}").into());
    };
    Ok(carbon_id.clone())
}

/// `document.clipboard_copy` of `atoms` and `bonds` in s1, and its reply.
fn copy_graph(application: &App, id: &str, atoms: &[&str], bonds: &[&str]) -> TestResult<Value> {
    let reply = call(
        application,
        "document.clipboard_copy",
        json!({"document_id": id, "selection": {"atoms": atoms, "bonds": bonds}, "instance": "s1"}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply)
}

/// The clipboard text of a copy reply.
fn payload_of(reply: &Value) -> TestResult<String> {
    text(&reply["result"], "payload")
}

/// The ID of the first graphic scene object of a document view.
fn graphic_id(view: &Value) -> TestResult<String> {
    let graphic = array(&view["document"]["scene"]["objects"])?
        .iter()
        .find(|object| object["kind"] == "graphic")
        .ok_or("the document view names no graphic")?;
    text(graphic, "id")
}

/// The coordinate whose component `position` (0 = x, 1 = y, 2 = z) is `value`, with the others zero.
fn only(position: usize, value: f64) -> [f64; 3] {
    let mut xyz = [0.0; 3];
    for (index, component) in xyz.iter_mut().enumerate() {
        if index == position {
            *component = value;
        }
    }
    xyz
}

/// Two 200 pt cells side by side with 20 pt margins. Cell 0 holds the content of the page tests.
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

/// One 2D edit of the two-placement document: a transaction command, or the layout operation's apply.
enum TwoD {
    Command(Value),
    Layout,
}

/// The 2D edits that the stored coordinates must survive, by name. Each one moves at least one placed atom
/// or instance.
fn two_d_edits() -> Vec<(&'static str, TwoD)> {
    let rotate = json!({"op": "transform_selection", "selection": {"atoms": ["a1", "a2", "a3"]},
        "instance": "s1", "pivot": {"x": 0, "y": 0}, "transform": {"type": "rotate", "degrees": 90}});
    // The chain lies on y = 0, which a horizontal reflection (about y = pivot.y) leaves in place; the
    // vertical one mirrors about x = pivot.x and moves every atom.
    let reflect = json!({"op": "transform_selection", "selection": {"atoms": ["a1", "a2", "a3"]},
        "instance": "s1", "pivot": {"x": 0, "y": 0}, "transform": {"type": "reflect_vertical"}});
    vec![
        (
            "move_atoms",
            TwoD::Command(json!({"op": "move_atoms", "atoms": ["a1", "a2"],
                "delta": {"x": 5, "y": -3}, "instance": "s1"})),
        ),
        (
            "move_instance",
            TwoD::Command(
                json!({"op": "move_instance", "instance": "s2", "offset": {"x": 5, "y": 6}}),
            ),
        ),
        (
            "move_selection",
            TwoD::Command(
                json!({"op": "move_selection", "selection": {"atoms": ["a2"]},
                "delta": {"x": 2, "y": 3}, "instance": "s1"}),
            ),
        ),
        (
            "move_objects",
            TwoD::Command(
                json!({"op": "move_objects", "objects": ["s2"], "delta": {"x": 3, "y": 4}}),
            ),
        ),
        ("transform_selection rotate", TwoD::Command(rotate)),
        ("transform_selection reflect", TwoD::Command(reflect)),
        (
            "arrange_objects align_left",
            TwoD::Command(
                json!({"op": "arrange_objects", "objects": ["s1", "s2"], "mode": "align_left"}),
            ),
        ),
        ("layout.structure apply", TwoD::Layout),
    ]
}

/// The first atom object of a clipboard payload, for the tests that alter it.
fn first_atom(payload: &mut Value) -> TestResult<&mut Value> {
    let atom = payload["atoms"]
        .as_array_mut()
        .and_then(|atoms| atoms.first_mut())
        .ok_or("the payload has no atom")?;
    Ok(atom)
}

#[test]
fn set_reads_back_in_both_view_places() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 3)?;
    let before = snapshot(&application, &id)?;
    set_xyz(&application, &id, "s1", &[("a1", Some(A1))])?;
    let after = snapshot(&application, &id)?;
    assert_eq!(
        revision_of(&after)?,
        revision_of(&before)? + 1,
        "one transaction is one revision: {after}"
    );
    assert_eq!(
        coordinates_of(&after, "s1", "a1")?,
        (Some(bits(A1)), Some(bits(A1))),
        "a1 reads back in the atom view and in its placement: {after}"
    );
    for atom in ["a2", "a3"] {
        assert_eq!(
            coordinates_of(&after, "s1", atom)?,
            (None, None),
            "{atom} was not set, so neither view has an xyz key: {after}"
        );
    }
    history(&application, &id, "history.undo")?;
    let undone = snapshot(&application, &id)?;
    assert_eq!(
        coordinates_of(&undone, "s1", "a1")?,
        (None, None),
        "undo removes the coordinate from both views: {undone}"
    );
    history(&application, &id, "history.redo")?;
    let redone = snapshot(&application, &id)?;
    assert_eq!(
        coordinates_of(&redone, "s1", "a1")?,
        (Some(bits(A1)), Some(bits(A1))),
        "redo restores the same bit patterns: {redone}"
    );
    Ok(())
}

/// Both signs of every component are accepted at 10000 angstrom, and one step past it refuses the whole
/// transaction, including the valid command before it.
#[test]
fn bounds_are_inclusive() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    for (position, axis) in ["x", "y", "z"].into_iter().enumerate() {
        for value in [10_000.0, -10_000.0] {
            let expected = bits(only(position, value));
            set_xyz(
                &application,
                &id,
                "s1",
                &[("a1", Some(only(position, value)))],
            )?;
            let view = snapshot(&application, &id)?;
            assert_eq!(
                coordinates_of(&view, "s1", "a1")?,
                (Some(expected), Some(expected)),
                "{axis} = {value} is within the bound and must be stored: {view}"
            );
        }
        for value in [10000.0001, -10000.0001] {
            let before = state(&snapshot(&application, &id)?);
            let reply = transact(
                &application,
                &id,
                json!([
                    set_command("s1", &[("a2", Some(A2))]),
                    set_command("s1", &[("a1", Some(only(position, value)))]),
                ]),
            )?;
            assert_refused(&reply, Some("coordinates_3d_invalid"), Some(1));
            assert_eq!(
                state(&snapshot(&application, &id)?),
                before,
                "{axis} = {value} is refused, and command 0 is not applied: {reply}"
            );
        }
    }
    Ok(())
}

#[test]
fn non_finite_values_are_refused_by_the_type() -> TestResult {
    for [x, y, z] in [
        [f64::NAN, 0.0, 0.0],
        [0.0, f64::INFINITY, 0.0],
        [0.0, 0.0, f64::NEG_INFINITY],
    ] {
        assert!(
            matches!(
                Coordinate3d::new(x, y, z),
                Err(EditError::Coordinates3dInvalid)
            ),
            "({x}, {y}, {z}) is not finite and must be refused"
        );
    }
    let bound = Coordinate3d::new(10_000.0, -10_000.0, 0.0)?;
    assert_eq!(
        (bound.x(), bound.y(), bound.z()),
        (10_000.0, -10_000.0, 0.0)
    );
    Ok(())
}

#[test]
fn duplicate_entries_refuse_the_command() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    let before = state(&snapshot(&application, &id)?);
    let reply = transact(
        &application,
        &id,
        json!([set_command("s1", &[("a1", Some(A1)), ("a1", Some(A2))])]),
    )?;
    assert_refused(&reply, Some("coordinates_3d_invalid"), Some(0));
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "a duplicate refuses the whole command: {reply}"
    );

    // `$0` names the atom that the first command creates. Named again by its ID, it is the same atom
    // after resolution, so the second entry is a duplicate.
    let created = next_atom_id(&application)?;
    let second = chain_document(&application, 2)?;
    let before = state(&snapshot(&application, &second)?);
    let reply = transact(
        &application,
        &second,
        json!([
            carbon(120.0),
            set_command("s1", &[("$0", Some(A1)), (created.as_str(), Some(A2))]),
        ]),
    )?;
    assert_refused(&reply, Some("coordinates_3d_invalid"), Some(1));
    assert_eq!(
        state(&snapshot(&application, &second)?),
        before,
        "the atom the first command created is not kept either: {reply}"
    );
    Ok(())
}

#[test]
fn empty_list_is_refused() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    let before = state(&snapshot(&application, &id)?);
    let reply = transact(&application, &id, json!([set_command("s1", &[])]))?;
    assert_refused(&reply, None, Some(0));
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "an empty list changes nothing: {reply}"
    );
    Ok(())
}

#[test]
fn unknown_ids_refuse_the_whole_command() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    let line = transact(
        &application,
        &id,
        json!([{"op": "add_graphic", "shape": "line", "points": [{"x": 0, "y": 50}, {"x": 20, "y": 50}]}]),
    )?;
    assert_eq!(line["outcome"], "ok", "{line}");
    let view = snapshot(&application, &id)?;
    let graphic = graphic_id(&view)?;
    let before = state(&view);
    for (instance, reason) in [
        ("s99", "object_unknown"),
        (graphic.as_str(), "object_kind_mismatch"),
    ] {
        let reply = transact(
            &application,
            &id,
            json!([set_command(instance, &[("a1", Some(A1))])]),
        )?;
        assert_refused(&reply, Some(reason), Some(0));
        assert_eq!(
            state(&snapshot(&application, &id)?),
            before,
            "{instance} is not an instance: {reply}"
        );
    }
    let reply = transact(
        &application,
        &id,
        json!([set_command("s1", &[("a1", Some(A1)), ("a99", Some(A2))])]),
    )?;
    assert_refused(&reply, None, Some(0));
    assert!(
        reply["diagnostics"][0]["message"]
            .as_str()
            .is_some_and(|message| message.contains("a99")),
        "the message names the unknown atom: {reply}"
    );
    assert_eq!(
        state(&snapshot(&application, &id)?),
        before,
        "a1 keeps no coordinate when a99 is refused: {reply}"
    );
    Ok(())
}

#[test]
fn identical_values_are_a_no_op() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    set_xyz(&application, &id, "s1", &[("a1", Some(A1))])?;
    let before = snapshot(&application, &id)?;
    let reply = set_xyz(&application, &id, "s1", &[("a1", Some(A1))])?;
    assert_eq!(
        reply["document_revision"],
        revision_of(&before)?,
        "an identical value is no edit: {reply}"
    );
    assert_eq!(
        state(&snapshot(&application, &id)?),
        state(&before),
        "no undo entry and no unsaved change: {reply}"
    );
    Ok(())
}

#[test]
fn null_clears_only_that_atom() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 3)?;
    set_xyz(
        &application,
        &id,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2))],
    )?;
    set_xyz(&application, &id, "s1", &[("a1", None)])?;
    let cleared = snapshot(&application, &id)?;
    assert_eq!(
        coordinates_of(&cleared, "s1", "a1")?,
        (None, None),
        "a cleared atom has no xyz key in either view: {cleared}"
    );
    assert_eq!(
        coordinates_of(&cleared, "s1", "a2")?,
        (Some(bits(A2)), Some(bits(A2))),
        "clearing a1 leaves a2 alone: {cleared}"
    );
    history(&application, &id, "history.undo")?;
    let undone = snapshot(&application, &id)?;
    assert_eq!(
        coordinates_of(&undone, "s1", "a1")?,
        (Some(bits(A1)), Some(bits(A1))),
        "undo brings a1's coordinate back: {undone}"
    );
    Ok(())
}

#[test]
fn two_d_edits_keep_xyz() -> TestResult {
    for (name, edit) in two_d_edits() {
        let directory = tempfile::tempdir()?;
        let application = app(directory.path());
        let id = two_placements(&application)?;
        let before = snapshot(&application, &id)?;
        let before_placements = placements(&before)?;
        assert!(
            before_placements
                .values()
                .all(|placed| placed.xyz.is_some()),
            "{name}: every placement starts with a coordinate: {before}"
        );
        let reply = match edit {
            TwoD::Command(command) => transact(&application, &id, json!([command]))?,
            TwoD::Layout => call(
                &application,
                "layout.structure",
                json!({"document_id": id, "mode": "apply",
                    "expected_revision": revision_of(&before)?,
                    "selection": {"atoms": ["a1", "a2", "a3"]}, "instance": "s1"}),
            )?,
        };
        assert_eq!(reply["outcome"], "ok", "{name}: {reply}");
        let after = snapshot(&application, &id)?;
        let after_placements = placements(&after)?;
        assert!(
            before_placements.keys().eq(after_placements.keys()),
            "{name} keeps every placement: {reply}"
        );
        let moved = before_placements.iter().any(|(key, placed)| {
            after_placements
                .get(key)
                .is_some_and(|now| (now.x, now.y) != (placed.x, placed.y))
        });
        assert!(moved, "{name} must move at least one 2D position: {reply}");
        for (key, placed) in &before_placements {
            assert_eq!(
                after_placements.get(key).map(|now| now.xyz),
                Some(placed.xyz),
                "{name}: the stored coordinate of {key:?} changed: {reply}"
            );
        }
        assert_eq!(
            atom_coordinates(&after)?,
            atom_coordinates(&before)?,
            "{name}: a coordinate in the atom view changed: {reply}"
        );
    }
    Ok(())
}

#[test]
fn delete_atoms_drops_only_the_deleted_xyz() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = two_placements(&application)?;
    let before = placements(&snapshot(&application, &id)?)?;
    let reply = transact(
        &application,
        &id,
        json!([{"op": "delete_atoms", "atoms": ["a1"]}]),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let after = snapshot(&application, &id)?;
    assert_eq!(
        atom_ids(&after)?,
        ["a2", "a3"],
        "a1 is gone from the atom view: {reply}"
    );
    let kept: Placements = before
        .iter()
        .filter(|(key, _)| key.1 != "a1")
        .map(|(key, placed)| (key.clone(), placed.clone()))
        .collect();
    assert_eq!(
        placements(&after)?,
        kept,
        "a1 leaves both placements, and the other atoms keep their coordinates in both: {reply}"
    );
    history(&application, &id, "history.undo")?;
    assert_eq!(
        placements(&snapshot(&application, &id)?)?,
        before,
        "undo restores a1 with its coordinates in both placements"
    );
    // The redo replays the deletion through the same validation as undo; a coordinate left behind
    // by the deletion would refuse it.
    history(&application, &id, "history.redo")?;
    assert_eq!(
        placements(&snapshot(&application, &id)?)?,
        kept,
        "redo deletes a1 again and drops its coordinates in both placements"
    );
    Ok(())
}

#[test]
fn delete_instance_drops_only_that_instance() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = two_placements(&application)?;
    let before = placements(&snapshot(&application, &id)?)?;
    let reply = transact(
        &application,
        &id,
        json!([{"op": "delete_instance", "instance": "s2"}]),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let kept: Placements = before
        .iter()
        .filter(|(key, _)| key.0 == "s1")
        .map(|(key, placed)| (key.clone(), placed.clone()))
        .collect();
    assert_eq!(
        placements(&snapshot(&application, &id)?)?,
        kept,
        "s1 keeps every coordinate: {reply}"
    );
    history(&application, &id, "history.undo")?;
    assert_eq!(
        placements(&snapshot(&application, &id)?)?,
        before,
        "undo restores s2 with its coordinates"
    );
    // The redo replays the deletion through the same validation as undo; a coordinate left behind
    // by the deletion would refuse it.
    history(&application, &id, "history.redo")?;
    assert_eq!(
        placements(&snapshot(&application, &id)?)?,
        kept,
        "redo deletes s2 again and drops its coordinates with it"
    );
    Ok(())
}

#[test]
fn add_atom_has_none_and_add_instance_copies() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 2)?;
    set_xyz(
        &application,
        &id,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2))],
    )?;
    let reply = transact(&application, &id, json!([carbon(120.0)]))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let added = snapshot(&application, &id)?;
    assert_eq!(
        coordinates_of(&added, "s1", "a3")?,
        (None, None),
        "a new atom has no coordinate: {added}"
    );
    let s1_before = placements(&added)?;

    let reply = transact(
        &application,
        &id,
        json!([{"op": "add_instance", "source": "s1", "offset": {"x": 100, "y": 40}}]),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let all = placements(&snapshot(&application, &id)?)?;
    let s1_after: Placements = all
        .iter()
        .filter(|(key, _)| key.0 == "s1")
        .map(|(key, placed)| (key.clone(), placed.clone()))
        .collect();
    assert_eq!(
        s1_after, s1_before,
        "the source placement keeps its positions and coordinates: {reply}"
    );
    for atom in ["a1", "a2", "a3"] {
        let source = all
            .get(&("s1".to_owned(), atom.to_owned()))
            .ok_or_else(|| format!("no s1 placement of {atom}"))?;
        let copy = all
            .get(&("s2".to_owned(), atom.to_owned()))
            .ok_or_else(|| format!("no s2 placement of {atom}"))?;
        assert_eq!(
            copy.xyz.is_some(),
            atom != "a3",
            "{atom}: only the atoms that had a coordinate keep one in s2: {reply}"
        );
        assert_eq!(
            copy.xyz, source.xyz,
            "{atom}: the copy in s2 keeps the source's coordinate: {reply}"
        );
        assert_eq!(
            (copy.x, copy.y),
            (source.x + 100.0, source.y + 40.0),
            "{atom}: the offset moves the position and nothing else: {reply}"
        );
    }
    Ok(())
}

#[test]
fn copy_without_xyz_stays_version_1() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 3)?;
    let payload = payload_of(&copy_graph(&application, &id, &["a1", "a2"], &["b1"])?)?;
    assert!(
        !payload.contains("xyz"),
        "a copy without coordinates writes no xyz key: {payload}"
    );
    let parsed: Value = serde_json::from_str(&payload)?;
    assert_eq!(parsed["version"], 1, "{payload}");
    Ok(())
}

#[test]
fn copy_and_paste_keep_xyz() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = chain_document(&application, 3)?;
    set_xyz(
        &application,
        &id,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2))],
    )?;
    let source = snapshot(&application, &id)?;
    let payload = payload_of(&copy_graph(
        &application,
        &id,
        &["a1", "a2", "a3"],
        &["b1", "b2"],
    )?)?;
    let parsed: Value = serde_json::from_str(&payload)?;
    assert_eq!(
        parsed["version"], 2,
        "a copy with a coordinate is version 2: {payload}"
    );
    let carrying = array(&parsed["atoms"])?
        .iter()
        .filter(|atom| atom.get("xyz").is_some())
        .count();
    assert_eq!(
        carrying, 2,
        "only the two atoms with coordinates carry xyz: {payload}"
    );

    let target = create(&application)?;
    let revision = revision_of(&snapshot(&application, &target)?)?;
    let pasted = call(
        &application,
        "document.clipboard_paste",
        json!({"document_id": target, "expected_revision": revision,
            "payload": payload, "offset": {"x": 0, "y": 0}}),
    )?;
    assert_eq!(pasted["outcome"], "ok", "{pasted}");
    let pasted_view = snapshot(&application, &target)?;
    let original = atom_coordinates(&source)?;
    let copied = atom_coordinates(&pasted_view)?;
    let mapping = array(&pasted["result"]["mapping"]["atoms"])?;
    assert_eq!(mapping.len(), 3, "every copied atom is mapped: {pasted}");
    for entry in mapping {
        let from = text(entry, "source")?;
        let to = text(entry, "target")?;
        let before = original
            .get(&from)
            .ok_or_else(|| format!("no source atom {from}"))?;
        let after = copied
            .get(&to)
            .ok_or_else(|| format!("no pasted atom {to}"))?;
        assert_eq!(
            after, before,
            "{from} pasted as {to} keeps its coordinate: {pasted}"
        );
    }
    assert_eq!(
        placements(&pasted_view)?
            .values()
            .filter(|placed| placed.xyz.is_some())
            .count(),
        2,
        "the pasted placements carry two coordinates: {pasted}"
    );
    Ok(())
}

/// A version 1 body cannot carry an xyz key, a version 2 body cannot carry a null one, and a graphics
/// payload is not a graph payload. Each refusal leaves the target document as it was.
#[test]
fn closed_readers_refuse_malformed_xyz_and_foreign_payloads() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let source = chain_document(&application, 2)?;
    let plain = payload_of(&copy_graph(&application, &source, &["a1", "a2"], &["b1"])?)?;
    set_xyz(
        &application,
        &source,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2))],
    )?;
    let with_xyz = payload_of(&copy_graph(&application, &source, &["a1", "a2"], &["b1"])?)?;
    let line = transact(
        &application,
        &source,
        json!([{"op": "add_graphic", "shape": "line", "points": [{"x": 0, "y": 50}, {"x": 20, "y": 50}]}]),
    )?;
    assert_eq!(line["outcome"], "ok", "{line}");
    let graphic = graphic_id(&snapshot(&application, &source)?)?;
    let scene = payload_of(&call(
        &application,
        "document.clipboard_scene_copy",
        json!({"document_id": source, "selection": {"objects": [graphic]}}),
    )?)?;

    let mut injected: Value = serde_json::from_str(&plain)?;
    first_atom(&mut injected)?["xyz"] = json!({"x": 1.0, "y": 2.0, "z": 3.0});
    let mut nulled: Value = serde_json::from_str(&with_xyz)?;
    first_atom(&mut nulled)?["xyz"] = Value::Null;
    let cases = [
        (
            "a version 1 atom with xyz",
            injected.to_string(),
            "clipboard_fragment_invalid",
        ),
        (
            "a version 2 atom with a null xyz",
            nulled.to_string(),
            "clipboard_fragment_invalid",
        ),
        ("a graphics payload", scene, "clipboard_format_unsupported"),
    ];
    for (label, payload, reason) in cases {
        let target = create(&application)?;
        let before = state(&snapshot(&application, &target)?);
        let revision = revision_of(&snapshot(&application, &target)?)?;
        let reply = call(
            &application,
            "document.clipboard_paste",
            json!({"document_id": target, "expected_revision": revision,
                "payload": payload, "offset": {"x": 0, "y": 0}}),
        )?;
        assert_refused(&reply, Some(reason), None);
        assert_eq!(
            state(&snapshot(&application, &target)?),
            before,
            "{label} changes nothing: {reply}"
        );
    }
    Ok(())
}

#[test]
fn page_duplicate_keeps_xyz_on_the_copies() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    let setup = transact(&application, &id, json!([two_cells()]))?;
    assert_eq!(setup["outcome"], "ok", "{setup}");
    let content = transact(
        &application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 60, "y": 60}},
            {"op": "add_atom", "element": "C", "position": {"x": 86, "y": 75},
                "bond_to": {"atom": "a1", "order": "single"}},
        ]),
    )?;
    assert_eq!(content["outcome"], "ok", "{content}");
    set_xyz(
        &application,
        &id,
        "s1",
        &[("a1", Some(A1)), ("a2", Some(A2))],
    )?;
    let before = snapshot(&application, &id)?;
    let before_placements = placements(&before)?;
    let reply = call(
        &application,
        "document.page_duplicate",
        json!({"document_id": id, "expected_revision": revision_of(&before)?, "from": 0, "to": 1}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    let after = placements(&snapshot(&application, &id)?)?;
    let copies: Vec<(&(String, String), &Placement)> = after
        .iter()
        .filter(|(key, _)| !before_placements.contains_key(*key))
        .collect();
    assert_eq!(copies.len(), 2, "two atoms are copied into cell 1: {reply}");
    for (key, copy) in copies {
        let source = before_placements
            .values()
            .find(|placed| (placed.x + 200.0, placed.y) == (copy.x, copy.y))
            .ok_or_else(|| format!("{key:?} sits at no source position"))?;
        assert!(
            source.xyz.is_some(),
            "{key:?}: the source has a coordinate to copy: {reply}"
        );
        assert_eq!(
            copy.xyz, source.xyz,
            "{key:?} keeps the coordinate of its source: {reply}"
        );
    }
    Ok(())
}

#[test]
fn save_as_copy_keeps_xyz() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = two_placements(&application)?;
    let before = snapshot(&application, &id)?;
    let copied = application.save_as(
        &id,
        Some("coordinates-save-as"),
        revision_of(&before)?,
        None,
    )?;
    let copy_id = copied.copy.document.id.clone();
    assert_ne!(copy_id, id, "the copy is a new document");
    let in_session = serde_json::to_value(&copied.copy.document)?;
    assert_eq!(
        in_session["atoms"], before["document"]["atoms"],
        "the copy's atom view keeps every coordinate"
    );
    assert_eq!(
        in_session["scene"]["instances"], before["document"]["scene"]["instances"],
        "the copy's placements keep every coordinate"
    );
    drop(application);

    let reopened = app(directory.path());
    let stored_view = snapshot(&reopened, &copy_id)?;
    assert_eq!(
        stored_view["document"]["atoms"], before["document"]["atoms"],
        "the saved copy, read back, keeps every atom coordinate"
    );
    assert_eq!(
        stored_view["document"]["scene"]["instances"], before["document"]["scene"]["instances"],
        "the saved copy, read back, keeps every placement coordinate"
    );
    Ok(())
}
