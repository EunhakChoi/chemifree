//! Native version 40 measurement objects. Every measurement state of a document or draft, the
//! current objects and both sides of each undo and redo entry, holds exactly the keys `kind`,
//! `measurement`, `basis`, `label_offset` and `color`; each basis entry is an atom placement or an
//! object; and no measured value is stored. Versions 39 and earlier refuse a measurement in every
//! state, including history, and version 41 is refused untouched and cannot be saved over.
//! Damaged measurement records and a history change that alters a measurement's basis are refused
//! untouched. A version 39 file without measurements is archived before its first version 40
//! write, and the longest measurement state fits the 384-byte persistence reservation.

use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{
    Atom, AtomId, AtomRef, Command, Coordinate3d, Document, DocumentId, NewAtomPositions, ObjectId,
    Point,
};
use chemifree_domain::element::Element;
use chemifree_domain::scene::{
    DeleteMode, GeometryBasisRef, GeometryKind, LabelOffset, Measurement, MeasurementKind,
    ObjectRef, SceneObject,
};
use chemifree_providers::FileDocumentRepository;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::path::PathBuf;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
/// An edit that a malformed case applies to a stored file.
type Edit = fn(&mut Value) -> TestResult;

const DOCUMENT_ID: &str = "measurement-format";
/// The serial of the instance that every new document holds.
const INSTANCE: u32 = 1;
/// The serials of the scene objects of [`measurement_document`], in the order they are added.
const CENTROID: u32 = 2;
const LINE: u32 = 3;
const OTHER_LINE: u32 = 4;
/// The centroid that is added and then deleted, so that only the undo history holds it.
const DELETED_CENTROID: u32 = 5;
const DISTANCE: u32 = 6;
const ANGLE: u32 = 7;
const DIHEDRAL: u32 = 8;
/// The serials of the distance and the dihedral of [`atoms_only_document`].
const ONLY_DISTANCE: u32 = 2;
const ONLY_DIHEDRAL: u32 = 3;
/// The undo entries that add and then update the distance of [`measurement_document`]: the add is
/// the eighth transaction and the update is the eleventh.
const ADD_DISTANCE: usize = 7;
const UPDATE_DISTANCE: usize = 10;
/// The refusal of a version 39 or earlier file that holds a measurement in any state.
const FORBIDDEN: &str = "Measurement objects are forbidden in v1–39, including history.";
/// The refusal of a measurement state without its `color` key.
const MISSING_COLOR: &str = "Measurement color is required as null or a string in v40.";
/// The refusal of a measurement whose arity, roles, label offset or colour the domain rejects.
const INVALID: &str = "A measurement needs the basis of its kind";
/// The refusal of a basis entry that names an atom or an object that does not resolve.
const DANGLING: [&str; 2] = ["reference from", "is not valid"];
/// The refusal of a history change that changes an object's kind, which a basis change does too.
const KIND_CHANGE: &str = "changes an object's kind";
/// The refusal of a file in a version that this build cannot read.
const VERSION_41: &str = "version 41";
/// The bytes that the domain reserves for one measurement state (`MEASUREMENT` in the domain's
/// persistence module), which the longest encoding must fit.
const MEASUREMENT_RESERVATION: usize = 384;
/// Added to every identifier serial by [`lengthen_ids`], so that each serial has ten digits: the
/// longest text that the format's identifiers take.
const LONG_SERIAL_OFFSET: u32 = 4_000_000_000;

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

fn atom(serial: u32) -> TestResult<AtomId> {
    AtomId::from_serial(serial).ok_or_else(|| format!("{serial} is not an atom identifier").into())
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

/// The command that stores 3D coordinates for the four atoms of the fixtures in `instance`.
fn set_fixture_coordinates(
    instance: ObjectId,
    [a1, a2, a3, a4]: [AtomId; 4],
) -> TestResult<Command> {
    set_coordinates(
        instance,
        &[
            (a1, [0.0, 0.0, 0.0]),
            (a2, [1.5, 0.0, 0.0]),
            (a3, [0.0, 1.25, 0.0]),
            (a4, [0.0, 0.0, 1.5]),
        ],
    )
}

/// A basis entry that names the atom placement of `atom` in `instance`.
fn on_atom(instance: ObjectId, atom: AtomId) -> GeometryBasisRef {
    GeometryBasisRef::Atom {
        instance,
        atom: AtomRef::Id(atom),
    }
}

/// A basis entry that names the scene object `object`.
fn on_object(object: ObjectId) -> GeometryBasisRef {
    GeometryBasisRef::Object(ObjectRef::Id(object))
}

/// A label offset of `dx` and `dy` points.
fn label_offset_of(dx: f64, dy: f64) -> LabelOffset {
    LabelOffset { dx, dy }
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

/// A command that adds a measurement at the end of the page.
fn add_measurement(
    measurement: MeasurementKind,
    basis: Vec<GeometryBasisRef>,
    label_offset: LabelOffset,
    color: Option<&str>,
) -> Command {
    Command::AddMeasurement {
        measurement,
        basis,
        label_offset,
        color: color.map(str::to_owned),
        parent: None,
        index: None,
    }
}

/// The kind of the current geometry object `serial`.
fn geometry_kind(document: &Document, serial: u32) -> TestResult<GeometryKind> {
    match document.object(object(serial)?) {
        Some(SceneObject::Geometry(geometry)) => Ok(geometry.geometry),
        _ => Err(format!("object {serial} is not a current geometry object").into()),
    }
}

/// The current measurement `serial`.
fn measurement_of(document: &Document, serial: u32) -> TestResult<&Measurement> {
    match document.object(object(serial)?) {
        Some(SceneObject::Measurement(measurement)) => Ok(measurement),
        _ => Err(format!("object {serial} is not a current measurement").into()),
    }
}

/// Checks that the serials of [`measurement_document`] name current objects of the kinds that the
/// cases edit, so that a change of serial fails here rather than in a case.
fn assert_fixture(document: &Document) -> TestResult {
    let geometry = [
        (CENTROID, GeometryKind::Centroid),
        (LINE, GeometryKind::Line),
        (OTHER_LINE, GeometryKind::Line),
    ];
    for (serial, kind) in geometry {
        assert_eq!(
            geometry_kind(document, serial)?,
            kind,
            "object {serial} must be a current geometry object of its kind"
        );
    }
    let measurements = [
        (DISTANCE, MeasurementKind::Distance),
        (ANGLE, MeasurementKind::Angle),
        (DIHEDRAL, MeasurementKind::Dihedral),
    ];
    for (serial, kind) in measurements {
        assert_eq!(
            measurement_of(document, serial)?.measurement,
            kind,
            "object {serial} must be a current measurement of its kind"
        );
    }
    assert!(
        document.object(object(DELETED_CENTROID)?).is_none(),
        "object {DELETED_CENTROID} must be deleted, so that only the undo history holds it"
    );
    Ok(())
}

/// Four carbons with stored 3D coordinates, a centroid of the first three, two lines, and a
/// centroid that is then deleted. Then come a distance, an angle on the two lines and a dihedral
/// that uses the first centroid. The distance is updated, and the angle is deleted and undone. The
/// undo list holds eleven changes, the deleted centroid among them, and the redo list holds the
/// deletion of the angle.
fn measurement_document() -> TestResult<Document> {
    let mut document = atoms_document("Measurement", 4)?;
    let instance = document.first_instance();
    let atoms = leading_atoms::<4>(&document)?;
    let [a1, a2, a3, a4] = atoms;
    let commands = vec![
        set_fixture_coordinates(instance, atoms)?,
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
            vec![on_atom(instance, a1), on_atom(instance, a4)],
            None,
            None,
        ),
        add_geometry(
            GeometryKind::Line,
            vec![on_atom(instance, a2), on_atom(instance, a3)],
            None,
            None,
        ),
        add_geometry(
            GeometryKind::Centroid,
            vec![on_atom(instance, a2), on_atom(instance, a4)],
            None,
            None,
        ),
        Command::DeleteObjects {
            objects: vec![object(DELETED_CENTROID)?],
            mode: DeleteMode::Subtree,
        },
        add_measurement(
            MeasurementKind::Distance,
            vec![on_atom(instance, a1), on_object(object(CENTROID)?)],
            label_offset_of(3.5, -2.25),
            Some("#FF0000"),
        ),
        add_measurement(
            MeasurementKind::Angle,
            vec![on_object(object(LINE)?), on_object(object(OTHER_LINE)?)],
            LabelOffset::default(),
            None,
        ),
        add_measurement(
            MeasurementKind::Dihedral,
            vec![
                on_atom(instance, a1),
                on_atom(instance, a2),
                on_object(object(CENTROID)?),
                on_atom(instance, a4),
            ],
            label_offset_of(1.0, 0.5),
            Some("#00FF00"),
        ),
        Command::UpdateMeasurement {
            object: object(DISTANCE)?,
            label_offset: Some(label_offset_of(-4.0, 8.75)),
            color: Some(Some("#0000FF".to_owned())),
        },
        Command::DeleteObjects {
            objects: vec![object(ANGLE)?],
            mode: DeleteMode::Subtree,
        },
    ];
    for command in commands {
        document.apply(&[command])?;
    }
    document.undo()?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (11, 1),
        "eleven transactions are undoable, and the deletion of the angle is redoable"
    );
    assert_eq!(
        document.first_instance(),
        object(INSTANCE)?,
        "the first instance must be serial {INSTANCE}"
    );
    assert_fixture(&document)?;
    Ok(document)
}

/// Four carbons with stored 3D coordinates, a distance and a dihedral on atoms alone. A document of
/// atoms alone holds no geometry object, which a version 38 or earlier file would refuse first.
fn atoms_only_document() -> TestResult<Document> {
    let mut document = atoms_document("Atoms only", 4)?;
    let instance = document.first_instance();
    let atoms = leading_atoms::<4>(&document)?;
    let [a1, a2, a3, a4] = atoms;
    document.apply(&[set_fixture_coordinates(instance, atoms)?])?;
    document.apply(&[add_measurement(
        MeasurementKind::Distance,
        vec![on_atom(instance, a1), on_atom(instance, a2)],
        LabelOffset::default(),
        None,
    )])?;
    document.apply(&[add_measurement(
        MeasurementKind::Dihedral,
        vec![
            on_atom(instance, a1),
            on_atom(instance, a2),
            on_atom(instance, a3),
            on_atom(instance, a4),
        ],
        LabelOffset::default(),
        None,
    )])?;
    Ok(document)
}

/// The documents of [`atoms_only_document`] whose measurements sit in different places: both are
/// current, both are only in undo history after their deletion, or the dihedral is only in redo.
fn measurement_only_documents() -> TestResult<Vec<(&'static str, Document)>> {
    let current = atoms_only_document()?;
    let mut history_only = atoms_only_document()?;
    for serial in [ONLY_DISTANCE, ONLY_DIHEDRAL] {
        history_only.apply(&[Command::DeleteObjects {
            objects: vec![object(serial)?],
            mode: DeleteMode::Subtree,
        }])?;
    }
    let mut redo_only = atoms_only_document()?;
    redo_only.undo()?;
    Ok(vec![
        ("current", current),
        ("history only", history_only),
        ("redo only", redo_only),
    ])
}

/// Four carbons with stored 3D coordinates and a dihedral on them. Its label offset has two
/// 24-byte lexemes and its colour is written in full, so it is the longest measurement state.
fn longest_document() -> TestResult<Document> {
    let mut document = atoms_document("Longest measurement", 4)?;
    let instance = document.first_instance();
    let atoms = leading_atoms::<4>(&document)?;
    let [a1, a2, a3, a4] = atoms;
    document.apply(&[set_fixture_coordinates(instance, atoms)?])?;
    // The shortest round-trip text of this double is 24 bytes long.
    let smallest = -f64::MIN_POSITIVE;
    document.apply(&[add_measurement(
        MeasurementKind::Dihedral,
        vec![
            on_atom(instance, a1),
            on_atom(instance, a2),
            on_atom(instance, a3),
            on_atom(instance, a4),
        ],
        label_offset_of(smallest, smallest),
        Some("#FFFFFF"),
    )])?;
    Ok(document)
}

/// Four carbons with stored 3D coordinates and a centroid of the first three. A version 39 file
/// holds geometry, but no measurement.
fn v39_document() -> TestResult<Document> {
    let mut document = atoms_document("Version 39", 4)?;
    let instance = document.first_instance();
    let atoms = leading_atoms::<4>(&document)?;
    let [a1, a2, a3, _] = atoms;
    document.apply(&[set_fixture_coordinates(instance, atoms)?])?;
    document.apply(&[add_geometry(
        GeometryKind::Centroid,
        vec![
            on_atom(instance, a1),
            on_atom(instance, a2),
            on_atom(instance, a3),
        ],
        None,
        None,
    )])?;
    Ok(document)
}

/// The stored form of a basis entry that names the atom `atom` in `instance`.
fn atom_basis(instance: ObjectId, atom: AtomId) -> Value {
    json!({"instance": instance.to_string(), "atom": atom.to_string()})
}

/// The stored form of a basis entry that names the object `object`.
fn object_basis(object: ObjectId) -> Value {
    json!({"object": object.to_string()})
}

/// The stored form of a measurement state.
fn measurement_state(
    measurement: &str,
    basis: Vec<Value>,
    label_offset: Value,
    color: Value,
) -> Value {
    json!({
        "kind": "measurement",
        "measurement": measurement,
        "basis": basis,
        "label_offset": label_offset,
        "color": color,
    })
}

/// The stored states of the three current measurements of [`measurement_document`], as they must
/// be written.
fn expected_current_states(document: &Document) -> TestResult<Vec<(u32, Value)>> {
    let instance = document.first_instance();
    let [a1, a2, _, a4] = leading_atoms::<4>(document)?;
    let centroid = object(CENTROID)?;
    Ok(vec![
        (
            DISTANCE,
            measurement_state(
                "distance",
                vec![atom_basis(instance, a1), object_basis(centroid)],
                json!({"dx": -4.0, "dy": 8.75}),
                json!("#0000FF"),
            ),
        ),
        (
            ANGLE,
            measurement_state(
                "angle",
                vec![
                    object_basis(object(LINE)?),
                    object_basis(object(OTHER_LINE)?),
                ],
                json!({"dx": 0.0, "dy": 0.0}),
                Value::Null,
            ),
        ),
        (
            DIHEDRAL,
            measurement_state(
                "dihedral",
                vec![
                    atom_basis(instance, a1),
                    atom_basis(instance, a2),
                    object_basis(centroid),
                    atom_basis(instance, a4),
                ],
                json!({"dx": 1.0, "dy": 0.5}),
                json!("#00FF00"),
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
        .ok_or("a stored measurement state is not an object")?
        .insert(key.to_owned(), field);
    Ok(())
}

/// Removes `key` from the stored state `state`, which must be an object.
fn remove_key(state: &mut Value, key: &str) -> TestResult {
    state
        .as_object_mut()
        .ok_or("a stored measurement state is not an object")?
        .remove(key);
    Ok(())
}

/// The label offset of the stored state `state`.
fn label_offset_mut(state: &mut Value) -> TestResult<&mut Value> {
    state
        .get_mut("label_offset")
        .ok_or_else(|| "a stored measurement holds no label_offset".into())
}

/// The basis list of the stored state `state`.
fn basis_mut(state: &mut Value) -> TestResult<&mut Vec<Value>> {
    state
        .get_mut("basis")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "a stored measurement state holds no basis list".into())
}

/// Replaces the basis entry at `index` of the stored state `state`.
fn set_basis_entry(state: &mut Value, index: usize, entry: Value) -> TestResult {
    let slot = basis_mut(state)?
        .get_mut(index)
        .ok_or("the basis holds no entry at that index")?;
    *slot = entry;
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
/// coordinates, so those keys are removed first; the measurements themselves are kept.
fn downgraded(mut value: Value, version: u64) -> Value {
    if version < 38 {
        remove_everywhere(&mut value, "xyz");
        remove_everywhere(&mut value, "coordinates_3d");
    }
    value["format_version"] = json!(version);
    value
}

/// Every object of a stored file whose `kind` is `measurement`: the current objects and each side
/// of each history change.
fn measurement_states(value: &Value) -> Vec<&Value> {
    fn collect<'a>(value: &'a Value, found: &mut Vec<&'a Value>) {
        match value {
            Value::Object(map) => {
                if map.get("kind").and_then(Value::as_str) == Some("measurement") {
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

/// Checks the stored form of one measurement state: exactly the keys `basis`, `color`, `kind`,
/// `label_offset` and `measurement`; a kind that is one of the three; basis entries that are
/// exactly an atom placement or an object; a label offset with exactly the numbers `dx` and `dy`;
/// and a colour that is null or a string.
fn assert_stored_measurement_shape(state: &Value) -> TestResult {
    let fields = state
        .as_object()
        .ok_or("a measurement state is not an object")?;
    let mut keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["basis", "color", "kind", "label_offset", "measurement"],
        "a measurement state must store exactly its five keys, got {state}"
    );
    let kind = fields
        .get("measurement")
        .and_then(Value::as_str)
        .ok_or("a measurement state names no kind")?;
    assert!(
        matches!(kind, "distance" | "angle" | "dihedral"),
        "a measurement must store one of its three kinds, got {kind:?}"
    );
    let basis = fields
        .get("basis")
        .and_then(Value::as_array)
        .ok_or("a measurement state holds no basis list")?;
    for entry in basis {
        let entry_fields = entry.as_object().ok_or("a basis entry is not an object")?;
        let mut entry_keys: Vec<&str> = entry_fields.keys().map(String::as_str).collect();
        entry_keys.sort_unstable();
        assert!(
            entry_keys == ["atom", "instance"] || entry_keys == ["object"],
            "a basis entry must be exactly an atom placement or an object, got {entry}"
        );
    }
    let stored_offset = fields
        .get("label_offset")
        .and_then(Value::as_object)
        .ok_or("a measurement state holds no label_offset object")?;
    let mut offset_keys: Vec<&str> = stored_offset.keys().map(String::as_str).collect();
    offset_keys.sort_unstable();
    assert_eq!(
        offset_keys,
        ["dx", "dy"],
        "a label_offset must store exactly dx and dy, got {state}"
    );
    assert!(
        stored_offset.values().all(Value::is_number),
        "a label_offset must store numbers, got {state}"
    );
    let color = fields
        .get("color")
        .ok_or("a measurement state holds no color key")?;
    assert!(
        color.is_null() || color.is_string(),
        "a measurement colour must be null or a string, got {color}"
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

/// A stored measurement record that version 40 refuses: its name, the edit that makes it from a
/// stored file, and the words its refusal must name.
struct Malformed {
    name: &'static str,
    edit: Edit,
    needles: &'static [&'static str],
}

/// The damaged records that the record case writes over the current measurements of
/// [`measurement_document`]: missing or extra keys, bad values, and bases that do not resolve or
/// do not fit the kind.
fn malformed_records() -> Vec<Malformed> {
    vec![
        Malformed {
            name: "a distance without its color key",
            edit: |value: &mut Value| -> TestResult {
                remove_key(current_state_mut(value, DISTANCE)?, "color")
            },
            needles: &[MISSING_COLOR],
        },
        Malformed {
            name: "a distance without its label_offset key",
            edit: |value: &mut Value| -> TestResult {
                remove_key(current_state_mut(value, DISTANCE)?, "label_offset")
            },
            needles: &["missing field `label_offset`"],
        },
        Malformed {
            name: "a distance with a measured value, which is never stored",
            edit: |value: &mut Value| -> TestResult {
                set_key(current_state_mut(value, DISTANCE)?, "value", json!(1.5))
            },
            needles: &["unknown field `value`"],
        },
        Malformed {
            name: "a distance with an unknown kind",
            edit: |value: &mut Value| -> TestResult {
                set_key(
                    current_state_mut(value, DISTANCE)?,
                    "measurement",
                    json!("torsion"),
                )
            },
            needles: &["unknown variant `torsion`"],
        },
        Malformed {
            name: "a label_offset with an extra key",
            edit: |value: &mut Value| -> TestResult {
                let offset = label_offset_mut(current_state_mut(value, DISTANCE)?)?;
                set_key(offset, "dz", json!(1.0))
            },
            needles: &["unknown field `dz`"],
        },
        Malformed {
            name: "a label_offset whose dy is null",
            edit: |value: &mut Value| -> TestResult {
                let offset = label_offset_mut(current_state_mut(value, DISTANCE)?)?;
                set_key(offset, "dy", Value::Null)
            },
            needles: &["invalid type: null"],
        },
        Malformed {
            name: "a label_offset dx above the limit",
            edit: |value: &mut Value| -> TestResult {
                let offset = label_offset_mut(current_state_mut(value, DISTANCE)?)?;
                set_key(offset, "dx", json!(1000.5))
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a colour that is not canonical",
            edit: |value: &mut Value| -> TestResult {
                set_key(
                    current_state_mut(value, DISTANCE)?,
                    "color",
                    json!("#ff0000"),
                )
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a distance with three entries",
            edit: |value: &mut Value| -> TestResult {
                let entry = atom_basis(object(INSTANCE)?, atom(3)?);
                basis_mut(current_state_mut(value, DISTANCE)?)?.push(entry);
                Ok(())
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a distance with one entry repeated",
            edit: |value: &mut Value| -> TestResult {
                let first = basis_mut(current_state_mut(value, DISTANCE)?)?
                    .first()
                    .cloned()
                    .ok_or("the distance holds no basis entry")?;
                set_basis_entry(current_state_mut(value, DISTANCE)?, 1, first)
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a distance that names a line before a point",
            edit: |value: &mut Value| -> TestResult {
                let line = object_basis(object(LINE)?);
                let point = atom_basis(object(INSTANCE)?, atom(1)?);
                *basis_mut(current_state_mut(value, DISTANCE)?)? = vec![line, point];
                Ok(())
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a distance with an empty basis",
            edit: |value: &mut Value| -> TestResult {
                basis_mut(current_state_mut(value, DISTANCE)?)?.clear();
                Ok(())
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a dihedral with three entries",
            edit: |value: &mut Value| -> TestResult {
                basis_mut(current_state_mut(value, DIHEDRAL)?)?.truncate(3);
                Ok(())
            },
            needles: &[INVALID],
        },
        Malformed {
            name: "a distance on an atom that does not exist",
            edit: |value: &mut Value| -> TestResult {
                let entry = atom_basis(object(INSTANCE)?, atom(999)?);
                set_basis_entry(current_state_mut(value, DISTANCE)?, 0, entry)
            },
            needles: &DANGLING,
        },
        Malformed {
            name: "a distance on an instance that does not exist",
            edit: |value: &mut Value| -> TestResult {
                let entry = atom_basis(object(999)?, atom(1)?);
                set_basis_entry(current_state_mut(value, DISTANCE)?, 0, entry)
            },
            needles: &DANGLING,
        },
        Malformed {
            name: "a distance on an object that does not exist",
            edit: |value: &mut Value| -> TestResult {
                let entry = object_basis(object(999)?);
                set_basis_entry(current_state_mut(value, DISTANCE)?, 1, entry)
            },
            needles: &DANGLING,
        },
        Malformed {
            name: "a distance on a deleted geometry object",
            edit: |value: &mut Value| -> TestResult {
                let entry = object_basis(object(DELETED_CENTROID)?);
                set_basis_entry(current_state_mut(value, DISTANCE)?, 1, entry)
            },
            needles: &DANGLING,
        },
        Malformed {
            name: "a distance on a measurement",
            edit: |value: &mut Value| -> TestResult {
                let entry = object_basis(object(ANGLE)?);
                set_basis_entry(current_state_mut(value, DISTANCE)?, 1, entry)
            },
            needles: &DANGLING,
        },
    ]
}

/// Moves every atom and object identifier of a stored file to a serial with ten digits.
fn lengthen_ids(value: &mut Value) {
    match value {
        Value::String(text) => {
            let longer = lengthen(text.as_str());
            if let Some(longer) = longer {
                *text = longer;
            }
        }
        Value::Array(values) => {
            for child in values {
                lengthen_ids(child);
            }
        }
        Value::Object(map) => {
            for child in map.values_mut() {
                lengthen_ids(child);
            }
        }
        _ => {}
    }
}

/// The identifier that `text` becomes under [`lengthen_ids`], or `None` when `text` is not an atom
/// or object identifier.
fn lengthen(text: &str) -> Option<String> {
    if let Some(atom) = AtomId::parse(text) {
        let serial = atom.serial().checked_add(LONG_SERIAL_OFFSET)?;
        return AtomId::from_serial(serial).map(|longer| longer.to_string());
    }
    let found = ObjectId::parse(text)?;
    let serial = found.serial().checked_add(LONG_SERIAL_OFFSET)?;
    ObjectId::from_serial(serial).map(|longer| longer.to_string())
}

/// The stored object entry of the measurement in a stored file.
fn measurement_entry(value: &Value) -> TestResult<&Value> {
    let objects = value
        .pointer("/document/objects")
        .and_then(Value::as_array)
        .ok_or("the stored file holds no object list")?;
    objects
        .iter()
        .find(|entry| entry.pointer("/state/kind").and_then(Value::as_str) == Some("measurement"))
        .ok_or_else(|| "the stored file holds no measurement object".into())
}

#[test]
fn v40_round_trips_every_measurement_kind_in_current_state_and_history() -> TestResult {
    let store = Store::new()?;
    let document = measurement_document()?;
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
        "a saved measurement document must load with the same current objects and history"
    );
    loaded.undo()?;
    assert_eq!(
        measurement_of(&loaded, DISTANCE)?.label_offset,
        label_offset_of(3.5, -2.25),
        "undo must restore the label offset from before the update"
    );
    loaded.redo()?;
    assert_eq!(
        measurement_of(&loaded, DISTANCE)?.label_offset,
        label_offset_of(-4.0, 8.75),
        "redo must reapply the update"
    );
    loaded.redo()?;
    assert!(
        loaded.object(object(ANGLE)?).is_none(),
        "redo must delete the angle again"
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
fn measurement_states_store_exactly_their_keys_and_no_evaluation_values() -> TestResult {
    let store = Store::new()?;
    let document = measurement_document()?;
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
        let states = measurement_states(&value);
        assert_eq!(
            states.len(),
            9,
            "{kind:?}: the file must hold nine measurement states: three current, five in undo \
             and one in redo"
        );
        for state in states {
            assert_stored_measurement_shape(state)?;
        }
        assert_no_evaluation_keys(&value);
    }
    Ok(())
}

#[test]
fn v39_and_earlier_forbid_measurements_in_every_state() -> TestResult {
    for (place, document) in measurement_only_documents()? {
        for version in [39, 38, 34] {
            let store = Store::new()?;
            store.save_with_draft(&document)?;
            for kind in KINDS {
                let value = downgraded(store.read(kind)?, version);
                store.assert_refused(
                    &format!("{kind:?} as version {version} with a {place} measurement"),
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
fn v39_without_measurements_reads_and_is_archived_before_the_first_v40_save() -> TestResult {
    let store = Store::new()?;
    let document = v39_document()?;
    store.repo.save(&document, None)?;
    let original = serde_json::to_vec(&downgraded(store.read(Kind::Document)?, 39))?;
    fs::write(store.path(Kind::Document), &original)?;

    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the version 39 document is missing")?;
    assert_eq!(
        loaded, document,
        "a version 39 file without measurements must read unchanged"
    );
    assert_eq!(
        fs::read(store.path(Kind::Document))?,
        original,
        "reading must not rewrite the version 39 file"
    );

    store.repo.save(&loaded, Some(loaded.revision()))?;
    let archived = store.repo.migrated_path(&store.id, 39);
    assert!(
        archived.is_file(),
        "the version 39 bytes must be archived before the first version 40 write, at {}",
        archived.display()
    );
    assert_eq!(
        fs::read(&archived)?,
        original,
        "the archived copy must equal the original version 39 bytes"
    );
    assert_eq!(
        store.read(Kind::Document)?["format_version"],
        40,
        "the first save after reading must write version 40"
    );

    store.repo.write_draft(&draft_of(&loaded))?;
    store.repo.release_draft(&store.id);
    let draft_original = serde_json::to_vec(&downgraded(store.read(Kind::Draft)?, 39))?;
    fs::write(store.path(Kind::Draft), &draft_original)?;
    assert_eq!(
        store.repo.claim_draft(&store.id)?,
        Some(Ok(draft_of(&loaded))),
        "the version 39 draft must claim unchanged"
    );
    store.repo.prepare_draft_for_recovery(
        &store.id,
        DraftRecoveryTarget::Original {
            base_revision: loaded.revision(),
        },
    )?;
    assert_eq!(
        fs::read(store.repo.migrated_draft_path(&store.id, 39))?,
        draft_original,
        "the version 39 draft bytes must be archived before recovery"
    );
    store.repo.release_draft(&store.id);
    Ok(())
}

#[test]
fn version_41_is_refused_untouched_and_cannot_be_saved_over() -> TestResult {
    let store = Store::new()?;
    let document = measurement_document()?;
    store.save_with_draft(&document)?;
    for kind in KINDS {
        let mut value = store.read(kind)?;
        value["format_version"] = json!(41);
        store.assert_refused(
            &format!("{kind:?} as version 41"),
            kind,
            &value,
            &[VERSION_41, "38, 39, and 40"],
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
fn malformed_measurement_records_are_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&measurement_document()?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for case in malformed_records() {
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
fn history_cannot_change_a_measurements_basis() -> TestResult {
    let document = measurement_document()?;
    let instance = document.first_instance();
    let [a1, _, a3, _] = leading_atoms::<4>(&document)?;
    let basis_changed = measurement_state(
        "distance",
        vec![atom_basis(instance, a1), atom_basis(instance, a3)],
        json!({"dx": 3.5, "dy": -2.25}),
        json!("#FF0000"),
    );
    let store = Store::new()?;
    store.save_with_draft(&document)?;
    for kind in KINDS {
        let mut value = store.read(kind)?;
        // The add holds the changed state after, and the update holds it before, so each entry
        // replays from the one before it. Only the kind check can refuse the file.
        set_change_side(
            &mut value,
            "undo",
            ADD_DISTANCE,
            DISTANCE,
            "after",
            basis_changed.clone(),
        )?;
        set_change_side(
            &mut value,
            "undo",
            UPDATE_DISTANCE,
            DISTANCE,
            "before",
            basis_changed.clone(),
        )?;
        store.assert_refused(
            &format!("{kind:?} with a changed measurement basis in history"),
            kind,
            &value,
            &[KIND_CHANGE],
        )?;
    }
    Ok(())
}

#[test]
fn the_longest_measurement_state_fits_the_persistence_reservation() -> TestResult {
    let store = Store::new()?;
    store.repo.save(&longest_document()?, None)?;
    // Every identifier moves to a ten-digit serial, and both counters move past them, so the
    // stored file holds the longest identifiers that the format accepts.
    let mut stored = store.read(Kind::Document)?;
    lengthen_ids(&mut stored);
    stored["document"]["next_atom"] = json!(u32::MAX);
    stored["document"]["next_object"] = json!(u32::MAX);
    fs::write(store.path(Kind::Document), serde_json::to_vec(&stored)?)?;
    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the lengthened document is missing")?;
    store.repo.save(&loaded, Some(loaded.revision()))?;

    let written = store.read(Kind::Document)?;
    let entry = measurement_entry(&written)?;
    let id = entry
        .get("id")
        .and_then(Value::as_str)
        .ok_or("the measurement entry holds no id")?;
    let state = entry
        .get("state")
        .ok_or("the measurement entry holds no state")?;
    let atom_text = state["basis"][0]["atom"]
        .as_str()
        .ok_or("the first basis entry holds no atom")?;
    let dx_text = serde_json::to_string(&state["label_offset"]["dx"])?;
    assert_eq!(
        (id.len(), atom_text.len(), dx_text.len()),
        (11, 11, 24),
        "the entry must hold the longest identifiers and lexemes: id {id}, atom {atom_text}, dx \
         {dx_text}"
    );
    let encoded = serde_json::to_vec(entry)?.len();
    assert!(
        encoded <= MEASUREMENT_RESERVATION,
        "the longest measurement state writes {encoded} bytes, over the \
         {MEASUREMENT_RESERVATION}-byte reservation"
    );
    Ok(())
}
