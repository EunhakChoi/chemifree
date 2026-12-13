//! Native version 40 geometry objects. Every geometry state of a document or draft, the current
//! objects and both sides of each undo and redo entry, holds exactly the keys `kind`, `geometry`,
//! `basis`, `value` and `color`; each basis entry is an atom placement or an object; and no
//! evaluation is stored. Versions 38 and earlier refuse geometry in every state, including history,
//! and version 41 is refused untouched and cannot be saved over. Malformed geometry, chains deeper
//! than eight, and a history change that alters a geometry object's basis or kind are refused
//! untouched. A basis of 64 entries fits the persistence weight, and a recovery draft restores
//! geometry added after the last save.

use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{
    Atom, AtomId, AtomRef, Command, Coordinate3d, Document, DocumentId, NewAtomPositions, ObjectId,
    Point, Vector,
};
use chemifree_domain::element::Element;
use chemifree_domain::scene::{DeleteMode, GeometryBasisRef, GeometryKind, ObjectRef, SceneObject};
use chemifree_providers::FileDocumentRepository;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::path::PathBuf;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
/// An edit that a malformed case applies to a stored file.
type Edit = fn(&mut Value) -> TestResult;

const DOCUMENT_ID: &str = "geometry-format";
/// The serial of the instance that every new document holds.
const INSTANCE: u32 = 1;
/// The serials of the geometry objects of [`geometry_document`], in the order they are added.
const CENTROID: u32 = 2;
const LINE: u32 = 3;
const DISTANCE: u32 = 4;
const FRACTION: u32 = 5;
const PLANE: u32 = 6;
const NORMAL: u32 = 7;
/// The centroid that is added last and then undone, so only the redo list holds it.
const REDONE: u32 = 8;
/// The undo entries that add and then update the point_at_distance: the add is the fifth
/// transaction, and the update is the ninth.
const ADD_DISTANCE: usize = 4;
const UPDATE_DISTANCE: usize = 8;
/// The serial of the first of the nine centroids of [`chain_document`].
const CHAIN_FIRST: u32 = 2;
const CHAIN_LENGTH: u32 = 9;
/// The atoms of [`worst_document`], which places a centroid on every atom in both instances.
const WORST_ATOMS: u32 = 32;
const WORST_BASIS: usize = 64;
/// The serial of the centroid of [`worst_document`]. Its second instance takes serial 2.
const WORST_CENTROID: u32 = 3;
/// The refusal of a version 38 or earlier file that holds a geometry object in any state.
const FORBIDDEN: &str = "Geometry objects are forbidden in v1–38";
/// The refusal of a geometry state without its `color` key.
const MISSING_COLOR: &str = "Geometry color is required as null or a string in v39–40.";
/// The refusal of a geometry object whose arity, roles, value or colour the domain does not accept.
const INVALID: &str = "A geometry object needs the basis arity of its kind";
/// The refusal of a basis that names an atom or an object that does not exist.
const DANGLING: [&str; 2] = ["reference from", "is not valid"];
/// The refusal of a history change that changes an object's kind, which a basis change does too.
const KIND_CHANGE: &str = "changes an object's kind";
/// The refusal of a file in a version that this build cannot read.
const VERSION_41: &str = "version 41";

/// Which stored file a case reads or writes: the document file or the recovery draft.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Document,
    Draft,
}

const KINDS: [Kind; 2] = [Kind::Document, Kind::Draft];

/// A temporary repository holding the document under test.
struct Store {
    root: tempfile::TempDir,
    repo: FileDocumentRepository,
    id: DocumentId,
}

impl Store {
    fn new() -> TestResult<Self> {
        let root = tempfile::tempdir()?;
        let repo = FileDocumentRepository::new(root.path());
        Ok(Self {
            root,
            repo,
            id: document_id()?,
        })
    }

    /// The stored file of `kind`: the document file or the recovery draft.
    fn path(&self, kind: Kind) -> PathBuf {
        match kind {
            Kind::Document => self
                .root
                .path()
                .join(format!("documents/{DOCUMENT_ID}.json")),
            Kind::Draft => self.root.path().join(format!("drafts/{DOCUMENT_ID}.json")),
        }
    }

    /// Saves `document`, then writes it as the recovery draft. The draft is released so that a
    /// later claim reads the file.
    fn save_with_draft(&self, document: &Document) -> TestResult {
        self.repo.save(document, None)?;
        self.repo.write_draft(&draft_of(document))?;
        self.repo.release_draft(document.id());
        Ok(())
    }

    /// The parsed stored file of `kind`.
    fn read(&self, kind: Kind) -> TestResult<Value> {
        Ok(serde_json::from_slice(&fs::read(self.path(kind))?)?)
    }

    /// Writes `value` as the stored file of `kind`, then checks that reading refuses it with every
    /// needle in the refusal, and that the refused file keeps the bytes it was given.
    fn assert_refused(
        &self,
        name: &str,
        kind: Kind,
        value: &Value,
        needles: &[&str],
    ) -> TestResult {
        let path = self.path(kind);
        let bytes = serde_json::to_vec(value)?;
        fs::write(&path, &bytes)?;
        let message = match kind {
            Kind::Document => match self.repo.load(&self.id) {
                Err(error) => error.to_string(),
                Ok(_) => return Err(format!("{name}: a refused document loaded").into()),
            },
            Kind::Draft => {
                let claimed = self.repo.claim_draft(&self.id);
                self.repo.release_draft(&self.id);
                match claimed? {
                    Some(Err(message)) => message,
                    other => {
                        return Err(
                            format!("{name}: a refused draft was not refused: {other:?}").into(),
                        );
                    }
                }
            }
        };
        for &needle in needles {
            assert!(
                message.contains(needle),
                "{name}: expected {needle:?} in the refusal {message:?}"
            );
        }
        assert_eq!(
            fs::read(path)?,
            bytes,
            "{name}: refusing must not rewrite the stored file"
        );
        Ok(())
    }
}

fn document_id() -> TestResult<DocumentId> {
    DocumentId::parse(DOCUMENT_ID)
        .ok_or_else(|| format!("{DOCUMENT_ID} is not a document identifier").into())
}

fn object(serial: u32) -> TestResult<ObjectId> {
    ObjectId::from_serial(serial)
        .ok_or_else(|| format!("{serial} is not an object identifier").into())
}

fn draft_of(document: &Document) -> Draft {
    Draft {
        document: document.clone(),
        base_revision: document.revision(),
        saved_at_ms: 42,
    }
}

fn carbon() -> TestResult<Atom> {
    let element = Element::from_symbol("C").ok_or("C is not an element symbol")?;
    Ok(Atom::from(element))
}

/// A new document whose first instance holds `count` carbons at distinct places.
fn atoms_document(title: &str, count: u32) -> TestResult<Document> {
    let mut document = Document::new(document_id()?, title)?;
    let mut commands = Vec::new();
    for index in 0..count {
        commands.push(Command::AddAtom {
            atom: carbon()?,
            positions: NewAtomPositions::Single(Point::new(f64::from(index) * 30.0, 0.0)?),
            bond_to: None,
        });
    }
    document.apply(&commands)?;
    Ok(document)
}

/// Every atom of `document`, in the order the document lists them.
fn atom_ids(document: &Document) -> Vec<AtomId> {
    document.atoms().map(|(atom, _)| atom).collect()
}

/// The first `N` atoms of `document`, which must hold at least that many.
fn leading_atoms<const N: usize>(document: &Document) -> TestResult<[AtomId; N]> {
    let atoms = atom_ids(document);
    let leading = atoms.get(..N).ok_or("the document holds too few atoms")?;
    Ok(<[AtomId; N]>::try_from(leading)?)
}

/// A command that stores the 3D coordinates, in angstrom, of each atom in `instance`.
fn set_coordinates(instance: ObjectId, entries: &[(AtomId, [f64; 3])]) -> TestResult<Command> {
    let mut atoms = Vec::new();
    for &(atom, [x, y, z]) in entries {
        atoms.push((AtomRef::Id(atom), Some(Coordinate3d::new(x, y, z)?)));
    }
    Ok(Command::SetAtomCoordinates3d { instance, atoms })
}

/// A basis entry that names the atom placement of `atom` in `instance`.
fn on_atom(instance: ObjectId, atom: AtomId) -> GeometryBasisRef {
    GeometryBasisRef::Atom {
        instance,
        atom: AtomRef::Id(atom),
    }
}

/// A basis entry that names the geometry object `object`.
fn on_object(object: ObjectId) -> GeometryBasisRef {
    GeometryBasisRef::Object(ObjectRef::Id(object))
}

/// A command that adds a geometry object at the end of the page.
fn add_geometry(
    geometry: GeometryKind,
    basis: Vec<GeometryBasisRef>,
    value: Option<f64>,
    color: Option<&str>,
) -> Command {
    Command::AddGeometry {
        geometry,
        basis,
        value,
        color: color.map(str::to_owned),
        parent: None,
        index: None,
    }
}

/// Checks that the serials of [`geometry_document`] name current geometry objects of the kinds
/// that the cases edit, so a change of serial fails here rather than in a case.
fn assert_kinds(document: &Document) -> TestResult {
    let expected = [
        (CENTROID, GeometryKind::Centroid),
        (LINE, GeometryKind::Line),
        (DISTANCE, GeometryKind::PointAtDistance),
        (FRACTION, GeometryKind::PointAtFraction),
        (PLANE, GeometryKind::Plane),
        (NORMAL, GeometryKind::Normal),
    ];
    for (serial, kind) in expected {
        assert_eq!(
            geometry_kind(document, serial)?,
            kind,
            "object {serial} must be a current geometry object of its kind"
        );
    }
    Ok(())
}

/// The kind of the current geometry object `serial`.
fn geometry_kind(document: &Document, serial: u32) -> TestResult<GeometryKind> {
    match document.object(object(serial)?) {
        Some(SceneObject::Geometry(geometry)) => Ok(geometry.geometry),
        _ => Err(format!("object {serial} is not a current geometry object").into()),
    }
}

/// The value of the current geometry object `serial`.
fn geometry_value(document: &Document, serial: u32) -> TestResult<Option<f64>> {
    match document.object(object(serial)?) {
        Some(SceneObject::Geometry(geometry)) => Ok(geometry.value),
        _ => Err(format!("object {serial} is not a current geometry object").into()),
    }
}

/// Four carbons with stored 3D coordinates, then six geometry objects of every kind, an update of
/// the point_at_distance, and a centroid that is added and then undone. The current objects are
/// the six kinds, the undo list holds nine changes, and the redo list holds the undone centroid.
fn geometry_document() -> TestResult<Document> {
    let mut document = atoms_document("Geometry", 4)?;
    let instance = document.first_instance();
    let [a1, a2, a3, a4] = leading_atoms::<4>(&document)?;
    let commands = vec![
        set_coordinates(
            instance,
            &[
                (a1, [0.0, 0.0, 0.0]),
                (a2, [1.5, 0.0, 0.0]),
                (a3, [0.0, 1.25, 0.0]),
                (a4, [0.0, 0.0, 1.5]),
            ],
        )?,
        add_geometry(
            GeometryKind::Centroid,
            vec![
                on_atom(instance, a1),
                on_atom(instance, a2),
                on_atom(instance, a3),
            ],
            None,
            None,
        ),
        add_geometry(
            GeometryKind::Line,
            vec![
                on_atom(instance, a1),
                on_atom(instance, a4),
                on_object(object(CENTROID)?),
            ],
            None,
            None,
        ),
        add_geometry(
            GeometryKind::PointAtDistance,
            vec![on_atom(instance, a1), on_atom(instance, a2)],
            Some(1.5),
            None,
        ),
        add_geometry(
            GeometryKind::PointAtFraction,
            vec![on_object(object(DISTANCE)?), on_atom(instance, a4)],
            Some(-2.0),
            Some("#00FF00"),
        ),
        add_geometry(
            GeometryKind::Plane,
            vec![
                on_atom(instance, a1),
                on_atom(instance, a2),
                on_atom(instance, a3),
            ],
            None,
            None,
        ),
        add_geometry(
            GeometryKind::Normal,
            vec![on_atom(instance, a4), on_object(object(PLANE)?)],
            None,
            None,
        ),
        Command::UpdateGeometry {
            object: object(DISTANCE)?,
            value: Some(Some(2.5)),
            color: None,
        },
        add_geometry(
            GeometryKind::Centroid,
            vec![on_atom(instance, a2), on_atom(instance, a4)],
            None,
            None,
        ),
    ];
    for command in commands {
        document.apply(&[command])?;
    }
    document.undo()?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (9, 1),
        "nine transactions are undoable, and the last one is redoable"
    );
    assert_eq!(
        document.first_instance(),
        object(INSTANCE)?,
        "the first instance must be serial {INSTANCE}"
    );
    assert_kinds(&document)?;
    Ok(document)
}

/// Four carbons and a centroid of the first two, which the last command deletes, so the centroid
/// survives only in undo.
fn undo_only_document() -> TestResult<Document> {
    let mut document = atoms_document("Undo only", 4)?;
    let instance = document.first_instance();
    let [a1, a2] = leading_atoms::<2>(&document)?;
    document.apply(&[add_geometry(
        GeometryKind::Centroid,
        vec![on_atom(instance, a1), on_atom(instance, a2)],
        None,
        None,
    )])?;
    document.apply(&[Command::DeleteObjects {
        objects: vec![object(CENTROID)?],
        mode: DeleteMode::Subtree,
    }])?;
    assert!(
        document.object(object(CENTROID)?).is_none(),
        "the deleted centroid must be gone from the current objects"
    );
    Ok(document)
}

/// Four carbons and a centroid of the first two, which is then undone, so only redo holds it.
fn redo_only_document() -> TestResult<Document> {
    let mut document = atoms_document("Redo only", 4)?;
    let instance = document.first_instance();
    let [a1, a2] = leading_atoms::<2>(&document)?;
    document.apply(&[add_geometry(
        GeometryKind::Centroid,
        vec![on_atom(instance, a1), on_atom(instance, a2)],
        None,
        None,
    )])?;
    document.undo()?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (1, 1),
        "the centroid add must be redoable and nothing else"
    );
    Ok(document)
}

/// Two carbons and nine independent centroids of them, the first at [`CHAIN_FIRST`].
fn chain_document() -> TestResult<Document> {
    let mut document = atoms_document("Chain", 2)?;
    let instance = document.first_instance();
    let [a1, a2] = leading_atoms::<2>(&document)?;
    for _ in 0..CHAIN_LENGTH {
        document.apply(&[add_geometry(
            GeometryKind::Centroid,
            vec![on_atom(instance, a1), on_atom(instance, a2)],
            None,
            None,
        )])?;
    }
    Ok(document)
}

/// Two carbons and a chain of eight centroids, each resting on the one before it. The top of the
/// chain is eight deep, the deepest that the format accepts.
fn eight_chain_document() -> TestResult<Document> {
    let mut document = atoms_document("Eight deep", 2)?;
    let instance = document.first_instance();
    let [a1, a2] = leading_atoms::<2>(&document)?;
    document.apply(&[add_geometry(
        GeometryKind::Centroid,
        vec![on_atom(instance, a1), on_atom(instance, a2)],
        None,
        None,
    )])?;
    for serial in CHAIN_FIRST..CHAIN_FIRST + 7 {
        document.apply(&[add_geometry(
            GeometryKind::Centroid,
            vec![on_object(object(serial)?), on_atom(instance, a2)],
            None,
            None,
        )])?;
    }
    Ok(document)
}

/// Thirty-two carbons in two instances, and one centroid on each of the 64 placements.
fn worst_document() -> TestResult<Document> {
    let mut document = atoms_document("Worst case", WORST_ATOMS)?;
    document.apply(&[Command::AddInstance {
        source: None,
        offset: Vector { dx: 0.0, dy: 40.0 },
    }])?;
    let atoms = atom_ids(&document);
    let basis: Vec<GeometryBasisRef> = document
        .instances()
        .flat_map(|instance| atoms.iter().map(move |&atom| on_atom(instance, atom)))
        .collect();
    assert_eq!(
        basis.len(),
        WORST_BASIS,
        "the worst case must hold the largest basis"
    );
    document.apply(&[add_geometry(GeometryKind::Centroid, basis, None, None)])?;
    Ok(document)
}

/// The stored form of a geometry state.
fn geometry_state(geometry: &str, basis: Vec<Value>, value: Value, color: Value) -> Value {
    json!({"kind": "geometry", "geometry": geometry, "basis": basis, "value": value, "color": color})
}

/// The stored form of a basis entry that names the atom `atom` in `instance`.
fn atom_basis(instance: ObjectId, atom: AtomId) -> Value {
    json!({"instance": instance.to_string(), "atom": atom.to_string()})
}

/// The stored form of a basis entry that names the object `object`.
fn object_basis(object: ObjectId) -> Value {
    json!({"object": object.to_string()})
}

/// The stored states of the six current geometry objects of [`geometry_document`], as they must be
/// written.
fn expected_current_states(document: &Document) -> TestResult<Vec<(u32, Value)>> {
    let instance = document.first_instance();
    let [a1, a2, a3, a4] = leading_atoms::<4>(document)?;
    let place = |atom: AtomId| atom_basis(instance, atom);
    Ok(vec![
        (
            CENTROID,
            geometry_state(
                "centroid",
                vec![place(a1), place(a2), place(a3)],
                Value::Null,
                Value::Null,
            ),
        ),
        (
            LINE,
            geometry_state(
                "line",
                vec![place(a1), place(a4), object_basis(object(CENTROID)?)],
                Value::Null,
                Value::Null,
            ),
        ),
        (
            DISTANCE,
            geometry_state(
                "point_at_distance",
                vec![place(a1), place(a2)],
                json!(2.5),
                Value::Null,
            ),
        ),
        (
            FRACTION,
            geometry_state(
                "point_at_fraction",
                vec![object_basis(object(DISTANCE)?), place(a4)],
                json!(-2.0),
                json!("#00FF00"),
            ),
        ),
        (
            PLANE,
            geometry_state(
                "plane",
                vec![place(a1), place(a2), place(a3)],
                Value::Null,
                Value::Null,
            ),
        ),
        (
            NORMAL,
            geometry_state(
                "normal",
                vec![place(a4), object_basis(object(PLANE)?)],
                Value::Null,
                Value::Null,
            ),
        ),
    ])
}

/// The stored state of the current object `serial`.
fn current_state(value: &Value, serial: u32) -> TestResult<&Value> {
    let id = object(serial)?.to_string();
    value
        .pointer("/document/objects")
        .and_then(Value::as_array)
        .and_then(|entries| {
            entries
                .iter()
                .find(|entry| entry.get("id").and_then(Value::as_str) == Some(id.as_str()))
        })
        .and_then(|entry| entry.get("state"))
        .ok_or_else(|| format!("the stored file has no current object {id}").into())
}

/// The stored state of the current object `serial`, for editing.
fn current_state_mut(value: &mut Value, serial: u32) -> TestResult<&mut Value> {
    let id = object(serial)?.to_string();
    value
        .pointer_mut("/document/objects")
        .and_then(Value::as_array_mut)
        .and_then(|entries| {
            entries
                .iter_mut()
                .find(|entry| entry.get("id").and_then(Value::as_str) == Some(id.as_str()))
        })
        .and_then(|entry| entry.get_mut("state"))
        .ok_or_else(|| format!("the stored file has no current object {id}").into())
}

/// The stored change of the object `serial` in the `index`th entry of history `stack`, which is
/// `undo` or `redo`.
fn change_mut<'a>(
    value: &'a mut Value,
    stack: &str,
    index: usize,
    serial: u32,
) -> TestResult<&'a mut Value> {
    let id = object(serial)?.to_string();
    let pointer = format!("/history/{stack}/{index}/objects");
    let changes = value
        .pointer_mut(&pointer)
        .and_then(Value::as_array_mut)
        .ok_or_else(|| format!("no object changes at {pointer}"))?;
    changes
        .iter_mut()
        .find(|change| change.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or_else(|| format!("no change to {id} at {pointer}").into())
}

/// Sets one side, `before` or `after`, of the change of object `serial` in a history entry.
fn set_change_side(
    value: &mut Value,
    stack: &str,
    index: usize,
    serial: u32,
    side: &str,
    state: Value,
) -> TestResult {
    let change = change_mut(value, stack, index, serial)?;
    change
        .as_object_mut()
        .ok_or("a history change is not an object")?
        .insert(side.to_owned(), state);
    Ok(())
}

/// Sets `key` of the stored state `state`, which must be an object.
fn set_key(state: &mut Value, key: &str, field: Value) -> TestResult {
    state
        .as_object_mut()
        .ok_or("a stored geometry state is not an object")?
        .insert(key.to_owned(), field);
    Ok(())
}

/// Removes `key` from the stored state `state`, which must be an object.
fn remove_key(state: &mut Value, key: &str) -> TestResult {
    state
        .as_object_mut()
        .ok_or("a stored geometry state is not an object")?
        .remove(key);
    Ok(())
}

/// The basis list of the stored state `state`.
fn basis_mut(state: &mut Value) -> TestResult<&mut Vec<Value>> {
    state
        .get_mut("basis")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "a stored geometry state holds no basis list".into())
}

/// Replaces the basis entry at `index` of the stored state `state`.
fn set_basis_entry(state: &mut Value, index: usize, entry: Value) -> TestResult {
    let slot = basis_mut(state)?
        .get_mut(index)
        .ok_or("the basis holds no entry at that index")?;
    *slot = entry;
    Ok(())
}

/// Makes the current object `serial` rest on the object `below` and on its own last basis entry.
fn rest_on(value: &mut Value, serial: u32, below: u32) -> TestResult {
    let state = current_state_mut(value, serial)?;
    let basis = basis_mut(state)?;
    let atom = basis
        .last()
        .cloned()
        .ok_or("the object holds no basis entry")?;
    *basis = vec![object_basis(object(below)?), atom];
    Ok(())
}

/// Removes every `key` at any depth of a stored file.
fn remove_everywhere(value: &mut Value, key: &str) {
    match value {
        Value::Object(map) => {
            map.remove(key);
            for child in map.values_mut() {
                remove_everywhere(child, key);
            }
        }
        Value::Array(values) => {
            for child in values {
                remove_everywhere(child, key);
            }
        }
        _ => {}
    }
}

/// The stored file `value` rewritten as `version`. Versions 37 and earlier forbid stored 3D
/// coordinates, so those keys are removed first; the geometry itself is kept.
fn downgraded(mut value: Value, version: u64) -> Value {
    if version < 38 {
        remove_everywhere(&mut value, "xyz");
        remove_everywhere(&mut value, "coordinates_3d");
    }
    value["format_version"] = json!(version);
    value
}

/// Every object of a stored file whose `kind` is `geometry`: the current objects and each side of
/// each history change.
fn geometry_states(value: &Value) -> Vec<&Value> {
    fn collect<'a>(value: &'a Value, found: &mut Vec<&'a Value>) {
        match value {
            Value::Object(map) => {
                if map.get("kind").and_then(Value::as_str) == Some("geometry") {
                    found.push(value);
                }
                for child in map.values() {
                    collect(child, found);
                }
            }
            Value::Array(values) => {
                for child in values {
                    collect(child, found);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    collect(value, &mut found);
    found
}

/// Checks the stored form of one geometry state: exactly the keys `basis`, `color`, `geometry`,
/// `kind` and `value`; basis entries that are exactly an atom placement or an object; a value that
/// is a number for a point_at_distance or point_at_fraction and null for the other kinds; and a
/// colour that is null or a string.
fn assert_stored_shape(state: &Value) -> TestResult {
    let fields = state
        .as_object()
        .ok_or("a geometry state is not an object")?;
    let mut keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["basis", "color", "geometry", "kind", "value"],
        "a geometry state must store exactly its five keys, got {state}"
    );
    let geometry = fields
        .get("geometry")
        .and_then(Value::as_str)
        .ok_or("a geometry state names no kind")?;
    let basis = fields
        .get("basis")
        .and_then(Value::as_array)
        .ok_or("a geometry state holds no basis list")?;
    for entry in basis {
        let entry_fields = entry.as_object().ok_or("a basis entry is not an object")?;
        let mut entry_keys: Vec<&str> = entry_fields.keys().map(String::as_str).collect();
        entry_keys.sort_unstable();
        assert!(
            entry_keys == ["atom", "instance"] || entry_keys == ["object"],
            "a basis entry must be exactly an atom placement or an object, got {entry}"
        );
    }
    let value = fields
        .get("value")
        .ok_or("a geometry state holds no value key")?;
    if matches!(geometry, "point_at_distance" | "point_at_fraction") {
        assert!(
            value.is_number(),
            "a {geometry} must store its value as a number, got {value}"
        );
    } else {
        assert_eq!(
            value,
            &Value::Null,
            "a {geometry} must store its value as null"
        );
    }
    let color = fields
        .get("color")
        .ok_or("a geometry state holds no color key")?;
    assert!(
        color.is_null() || color.is_string(),
        "a geometry colour must be null or a string, got {color}"
    );
    Ok(())
}

/// Checks that no object of a stored file has a key that would hold a live evaluation.
fn assert_no_evaluation_keys(value: &Value) {
    match value {
        Value::Object(map) => {
            for key in ["d2", "d3", "origin", "direction", "normal"] {
                assert!(
                    !map.contains_key(key),
                    "a stored file must not hold the evaluation key {key:?}"
                );
            }
            for child in map.values() {
                assert_no_evaluation_keys(child);
            }
        }
        Value::Array(values) => {
            for child in values {
                assert_no_evaluation_keys(child);
            }
        }
        _ => {}
    }
}

/// A stored geometry state that version 40 refuses: its name, the edit that makes it from a
/// stored file, and the words its refusal must name.
struct Malformed {
    name: &'static str,
    edit: Edit,
    needles: &'static [&'static str],
}

/// The malformed states that the state case writes over [`geometry_document`].
fn malformed_states() -> Vec<Malformed> {
    vec![
        Malformed {
            name: "a point_at_distance without its value key",
            edit: |value: &mut Value| -> TestResult {
                remove_key(current_state_mut(value, DISTANCE)?, "value")
            },
            needles: &["missing field `value`"],
        },
        Malformed {
            name: "a centroid without its color key",
            edit: |value: &mut Value| -> TestResult {
                remove_key(current_state_mut(value, CENTROID)?, "color")
            },
            needles: &[MISSING_COLOR],
        },
        Malformed {
            name: "a centroid with an unknown key",
            edit: |value: &mut Value| -> TestResult {
                set_key(current_state_mut(value, CENTROID)?, "opacity", json!(1))
            },
            needles: &["unknown field `opacity`"],
        },
        Malformed {
            name: "a centroid with an unknown geometry name",
            edit: |value: &mut Value| -> TestResult {
                set_key(
                    current_state_mut(value, CENTROID)?,
                    "geometry",
                    json!("hexagon"),
                )
            },
            needles: &["unknown variant `hexagon`"],
        },
        Malformed {
            name: "a centroid whose basis entry has an extra key",
            edit: |value: &mut Value| -> TestResult {
                let entry = basis_mut(current_state_mut(value, CENTROID)?)?
                    .first_mut()
                    .ok_or("the centroid holds no basis entry")?;
                set_key(entry, "extra", json!(true))
            },
            needles: &["did not match any variant"],
        },
        Malformed {
            name: "a centroid with an empty basis",
            edit: |value: &mut Value| -> TestResult {
                basis_mut(current_state_mut(value, CENTROID)?)?.clear();
                Ok(())
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a centroid with one basis entry",
            edit: |value: &mut Value| -> TestResult {
                basis_mut(current_state_mut(value, CENTROID)?)?.truncate(1);
                Ok(())
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a centroid on an atom that does not exist",
            edit: |value: &mut Value| -> TestResult {
                let missing = AtomId::from_serial(999).ok_or("a999 is not an atom identifier")?;
                let entry = atom_basis(object(INSTANCE)?, missing);
                set_basis_entry(current_state_mut(value, CENTROID)?, 0, entry)
            },
            needles: &DANGLING,
        },
        Malformed {
            name: "a centroid on an object that does not exist",
            edit: |value: &mut Value| -> TestResult {
                let entry = object_basis(object(999)?);
                set_basis_entry(current_state_mut(value, CENTROID)?, 0, entry)
            },
            needles: &DANGLING,
        },
        Malformed {
            name: "a point_at_fraction on a line",
            edit: |value: &mut Value| -> TestResult {
                let entry = object_basis(object(LINE)?);
                set_basis_entry(current_state_mut(value, FRACTION)?, 0, entry)
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a point_at_fraction above the fraction limit",
            edit: |value: &mut Value| -> TestResult {
                set_key(current_state_mut(value, FRACTION)?, "value", json!(101.0))
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a point_at_distance above the distance limit",
            edit: |value: &mut Value| -> TestResult {
                set_key(current_state_mut(value, DISTANCE)?, "value", json!(10001.0))
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a normal whose second entry is an atom",
            edit: |value: &mut Value| -> TestResult {
                let first = basis_mut(current_state_mut(value, CENTROID)?)?
                    .first()
                    .cloned()
                    .ok_or("the centroid holds no basis entry")?;
                set_basis_entry(current_state_mut(value, NORMAL)?, 1, first)
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a normal whose plane is a centroid",
            edit: |value: &mut Value| -> TestResult {
                let entry = object_basis(object(CENTROID)?);
                set_basis_entry(current_state_mut(value, NORMAL)?, 1, entry)
            },
            needles: &[INVALID],
        },
    ]
}

/// Each chain case rewires the centroids of [`chain_document`] into a chain or a cycle that the
/// format must refuse.
fn chain_up(value: &mut Value) -> TestResult {
    for serial in CHAIN_FIRST + 1..=CHAIN_FIRST + CHAIN_LENGTH - 1 {
        rest_on(value, serial, serial - 1)?;
    }
    Ok(())
}

fn chain_down(value: &mut Value) -> TestResult {
    for serial in CHAIN_FIRST..CHAIN_FIRST + CHAIN_LENGTH - 1 {
        rest_on(value, serial, serial + 1)?;
    }
    Ok(())
}

fn two_cycle(value: &mut Value) -> TestResult {
    rest_on(value, CHAIN_FIRST, CHAIN_FIRST + 1)?;
    rest_on(value, CHAIN_FIRST + 1, CHAIN_FIRST)
}

#[test]
fn v40_round_trips_every_geometry_kind_in_current_state_and_history() -> TestResult {
    let store = Store::new()?;
    let document = geometry_document()?;
    store.save_with_draft(&document)?;
    for kind in KINDS {
        assert_eq!(
            store.read(kind)?["format_version"],
            40,
            "{kind:?}: the written file must be version 40"
        );
    }
    let mut loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the saved document is missing")?;
    assert_eq!(
        loaded, document,
        "a saved geometry document must load with the same current objects and history"
    );
    loaded.undo()?;
    assert_eq!(
        geometry_value(&loaded, DISTANCE)?,
        Some(1.5),
        "undo must restore the value from before the update"
    );
    loaded.redo()?;
    assert_eq!(
        geometry_value(&loaded, DISTANCE)?,
        Some(2.5),
        "redo must reapply the update"
    );
    loaded.redo()?;
    assert_eq!(
        geometry_kind(&loaded, REDONE)?,
        GeometryKind::Centroid,
        "redo must add the undone centroid back"
    );
    assert_eq!(
        store.repo.claim_draft(&store.id)?,
        Some(Ok(draft_of(&document))),
        "the draft claim must restore the same document"
    );
    store.repo.release_draft(&store.id);
    Ok(())
}

#[test]
fn geometry_states_store_exactly_their_keys_and_no_evaluation_values() -> TestResult {
    let store = Store::new()?;
    let document = geometry_document()?;
    store.save_with_draft(&document)?;
    let expected = expected_current_states(&document)?;
    for kind in KINDS {
        let value = store.read(kind)?;
        for (serial, state) in &expected {
            assert_eq!(
                current_state(&value, *serial)?,
                state,
                "{kind:?}: object {serial} must be stored as its exact state"
            );
        }
        let states = geometry_states(&value);
        assert!(
            !states.is_empty(),
            "{kind:?}: the file must hold geometry states"
        );
        for state in states {
            assert_stored_shape(state)?;
        }
        assert_no_evaluation_keys(&value);
    }
    Ok(())
}

#[test]
fn v38_and_earlier_forbid_geometry_in_every_state() -> TestResult {
    let documents = [
        geometry_document()?,
        undo_only_document()?,
        redo_only_document()?,
    ];
    for document in &documents {
        for version in [38, 37, 34] {
            let store = Store::new()?;
            store.save_with_draft(document)?;
            for kind in KINDS {
                let value = downgraded(store.read(kind)?, version);
                store.assert_refused(
                    &format!("{kind:?} as version {version} with geometry"),
                    kind,
                    &value,
                    &[FORBIDDEN],
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn v38_without_geometry_reads_and_is_archived_before_the_first_v40_save() -> TestResult {
    let store = Store::new()?;
    let document = atoms_document("Version 38", 2)?;
    store.repo.save(&document, None)?;
    let original = serde_json::to_vec(&downgraded(store.read(Kind::Document)?, 38))?;
    fs::write(store.path(Kind::Document), &original)?;

    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the version 38 document is missing")?;
    assert_eq!(
        loaded, document,
        "a version 38 file without geometry must read unchanged"
    );
    assert_eq!(
        fs::read(store.path(Kind::Document))?,
        original,
        "reading must not rewrite the version 38 file"
    );

    store.repo.save(&loaded, Some(loaded.revision()))?;
    let archived = store.repo.migrated_path(&store.id, 38);
    assert!(
        archived.is_file(),
        "the version 38 bytes must be archived before the first version 40 write, at {}",
        archived.display()
    );
    assert_eq!(
        fs::read(&archived)?,
        original,
        "the archived copy must equal the original version 38 bytes"
    );
    assert_eq!(
        store.read(Kind::Document)?["format_version"],
        40,
        "the first save after reading must write version 40"
    );

    store.repo.write_draft(&draft_of(&loaded))?;
    store.repo.release_draft(&store.id);
    let draft_original = serde_json::to_vec(&downgraded(store.read(Kind::Draft)?, 38))?;
    fs::write(store.path(Kind::Draft), &draft_original)?;
    assert_eq!(
        store.repo.claim_draft(&store.id)?,
        Some(Ok(draft_of(&loaded))),
        "the version 38 draft must claim unchanged"
    );
    store.repo.prepare_draft_for_recovery(
        &store.id,
        DraftRecoveryTarget::Original {
            base_revision: loaded.revision(),
        },
    )?;
    assert_eq!(
        fs::read(store.repo.migrated_draft_path(&store.id, 38))?,
        draft_original,
        "the version 38 draft bytes must be archived before recovery"
    );
    store.repo.release_draft(&store.id);
    Ok(())
}

#[test]
fn version_41_is_refused_untouched_and_cannot_be_saved_over() -> TestResult {
    let store = Store::new()?;
    let document = geometry_document()?;
    store.save_with_draft(&document)?;
    for kind in KINDS {
        let mut value = store.read(kind)?;
        value["format_version"] = json!(41);
        store.assert_refused(
            &format!("{kind:?} as version 41"),
            kind,
            &value,
            &[VERSION_41],
        )?;
    }
    let refused = fs::read(store.path(Kind::Document))?;
    assert!(
        store.repo.save(&document, None).is_err(),
        "a save without a base revision must not replace a version 41 file"
    );
    assert!(
        store
            .repo
            .save(&document, Some(document.revision()))
            .is_err(),
        "a save over the matching revision must not replace a version 41 file"
    );
    assert_eq!(
        fs::read(store.path(Kind::Document))?,
        refused,
        "a refused save must keep the version 41 bytes"
    );
    Ok(())
}

#[test]
fn malformed_geometry_states_are_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&geometry_document()?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for case in malformed_states() {
            let mut value = stored.clone();
            (case.edit)(&mut value)?;
            store.assert_refused(
                &format!("{kind:?} with {}", case.name),
                kind,
                &value,
                case.needles,
            )?;
        }
    }
    Ok(())
}

#[test]
fn malformed_geometry_chains_are_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&chain_document()?)?;
    let cases: [(&str, Edit); 3] = [
        ("a chain nine deep, bottom object first", chain_up),
        ("a chain nine deep, top object first", chain_down),
        ("two objects that rest on each other", two_cycle),
    ];
    for kind in KINDS {
        let stored = store.read(kind)?;
        for (name, edit) in cases {
            let mut value = stored.clone();
            edit(&mut value)?;
            store.assert_refused(&format!("{kind:?} with {name}"), kind, &value, &[INVALID])?;
        }
    }
    Ok(())
}

#[test]
fn a_chain_eight_deep_loads() -> TestResult {
    let store = Store::new()?;
    let document = eight_chain_document()?;
    store.save_with_draft(&document)?;
    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the eight-deep document is missing")?;
    assert_eq!(
        loaded, document,
        "a chain of eight geometry objects is the deepest the format accepts"
    );
    Ok(())
}

#[test]
fn history_cannot_change_a_geometry_objects_basis_or_kind() -> TestResult {
    let document = geometry_document()?;
    let instance = document.first_instance();
    let [a1, a2, a3, _] = leading_atoms::<4>(&document)?;
    let basis_changed = geometry_state(
        "point_at_distance",
        vec![atom_basis(instance, a1), atom_basis(instance, a3)],
        json!(1.5),
        Value::Null,
    );
    let kind_changed = geometry_state(
        "point_at_fraction",
        vec![atom_basis(instance, a1), atom_basis(instance, a2)],
        json!(1.5),
        Value::Null,
    );
    let store = Store::new()?;
    store.save_with_draft(&document)?;
    for kind in KINDS {
        for (row, tampered) in [("basis", &basis_changed), ("kind", &kind_changed)] {
            let mut value = store.read(kind)?;
            // The add holds the tampered state after, and the update holds it before, so each
            // entry replays from the one before it. Only the kind check can refuse the file.
            set_change_side(
                &mut value,
                "undo",
                ADD_DISTANCE,
                DISTANCE,
                "after",
                tampered.clone(),
            )?;
            set_change_side(
                &mut value,
                "undo",
                UPDATE_DISTANCE,
                DISTANCE,
                "before",
                tampered.clone(),
            )?;
            store.assert_refused(
                &format!("{kind:?} with a changed geometry {row} in history"),
                kind,
                &value,
                &[KIND_CHANGE],
            )?;
        }
    }
    Ok(())
}

#[test]
fn worst_case_geometry_basis_fits_the_persistence_weight() -> TestResult {
    let store = Store::new()?;
    let document = worst_document()?;
    store.repo.save(&document, None)?;
    assert_eq!(
        geometry_kind(&document, WORST_CENTROID)?,
        GeometryKind::Centroid,
        "the worst-case object must be the centroid"
    );
    let stored = store.read(Kind::Document)?;
    let basis = current_state(&stored, WORST_CENTROID)?
        .get("basis")
        .and_then(Value::as_array)
        .map(Vec::len);
    assert_eq!(
        basis,
        Some(WORST_BASIS),
        "the stored centroid must hold the largest basis"
    );
    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the worst-case document is missing")?;
    assert_eq!(
        loaded, document,
        "the largest basis must load with the same history"
    );
    let bytes = fs::read(store.path(Kind::Document))?;
    let reserved = document.persistence_weight();
    assert!(
        bytes.len() <= reserved,
        "{WORST_BASIS} basis entries write {} bytes, over the reservation {reserved}",
        bytes.len()
    );
    Ok(())
}

#[test]
fn draft_recovery_restores_geometry_added_after_the_last_save() -> TestResult {
    let store = Store::new()?;
    let saved = atoms_document("Recovery", 2)?;
    store.repo.save(&saved, None)?;
    let mut edited = saved.clone();
    let instance = edited.first_instance();
    let [a1, a2] = leading_atoms::<2>(&edited)?;
    edited.apply(&[add_geometry(
        GeometryKind::Centroid,
        vec![on_atom(instance, a1), on_atom(instance, a2)],
        None,
        None,
    )])?;
    store.repo.write_draft(&draft_of(&edited))?;
    store.repo.release_draft(&store.id);
    assert_eq!(
        store.repo.claim_draft(&store.id)?,
        Some(Ok(draft_of(&edited))),
        "the recovered draft must restore the geometry added after the last save"
    );
    store.repo.release_draft(&store.id);
    Ok(())
}
