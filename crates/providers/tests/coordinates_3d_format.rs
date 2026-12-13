//! Native version 38 stored 3D atom coordinates. A position may carry `xyz` and an undo or redo
//! change may carry `coordinates_3d`; both are written only when present and read back bit for
//! bit. Malformed or misplaced values are refused and their files keep their bytes. Versions 30
//! to 37 forbid both keys, version 41 is refused, a version 37 file is archived before its first
//! version 40 write, and the persistence weight covers the largest encodings.

use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{
    Atom, AtomId, AtomRef, Command, Coordinate3d, Document, DocumentId, DocumentParts,
    HISTORY_LIMIT, MAX_ATOMS, MAX_INSTANCES, NewAtomPositions, ObjectId, Point, Vector,
};
use chemifree_domain::element::Element;
use chemifree_providers::FileDocumentRepository;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const DOCUMENT_ID: &str = "coordinate-native";
/// The refusal of a version below 38 that stores a 3D coordinate.
const FORBIDDEN: &str = "forbidden in v1–37";
const VERSION_41: &str = "version 41";
const VERSION_LIST_END: &str = "36, 37, 38, 39, and 40";
/// The refusal of a stored coordinate outside the finite bound, from `Coordinate3d::new`.
const COORDINATE_REFUSAL: &str = "stored 3D coordinates must be finite";
/// The refusal of a position whose `xyz` is present but is not an object.
const XYZ_NOT_OBJECT: &str = "Position xyz is required as an object";
/// The refusal of a history change whose before and after are both absent.
const NO_OP_CHANGE: &str = "history contains an empty, repeated, or no-op change";
/// The refusal of an undo change that does not replay against the state it names.
const UNDO_MISMATCH: &str = "undo history does not match the document";
/// The refusal of a redo change that does not replay against the state it names.
const REDO_MISMATCH: &str = "redo history does not match the document";
/// The largest document: `LARGEST_BATCHES` batches of `BATCH_ATOMS` carbons make `MAX_ATOMS`.
const LARGEST_BATCHES: u32 = 4;
const BATCH_ATOMS: u32 = 500;

/// The two stored files that carry coordinates: the document and its recovery draft.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Document,
    Draft,
}

impl Kind {
    fn path(self, root: &Path) -> PathBuf {
        match self {
            Self::Document => document_path(root),
            Self::Draft => draft_path(root),
        }
    }
}

/// How a file below version 38 receives a key it forbids.
#[derive(Clone, Copy, Debug)]
enum Injection {
    Position,
    History,
}

/// One malformed version 38 encoding: its edit, and the words its refusal must name.
struct Malformed {
    name: &'static str,
    edit: fn(&mut Value) -> TestResult,
    needles: &'static [&'static str],
}

fn document_id() -> TestResult<DocumentId> {
    DocumentId::parse(DOCUMENT_ID)
        .ok_or_else(|| format!("{DOCUMENT_ID} is not a document identifier").into())
}

fn document_path(root: &Path) -> PathBuf {
    root.join(format!("documents/{DOCUMENT_ID}.json"))
}

fn draft_path(root: &Path) -> PathBuf {
    root.join(format!("drafts/{DOCUMENT_ID}.json"))
}

fn read_json(path: &Path) -> TestResult<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

/// Writes `value` as the `kind` file and returns the bytes written.
fn write_value(kind: Kind, root: &Path, value: &Value) -> TestResult<Vec<u8>> {
    let bytes = serde_json::to_vec(value)?;
    fs::write(kind.path(root), &bytes)?;
    Ok(bytes)
}

fn draft_of(document: &Document) -> Draft {
    Draft {
        document: document.clone(),
        base_revision: document.revision(),
        saved_at_ms: 42,
    }
}

/// Writes the working copy as the recovery draft, then releases it so a later claim reads the file.
fn write_draft_of(repo: &FileDocumentRepository, document: &Document) -> TestResult {
    repo.write_draft(&draft_of(document))?;
    repo.release_draft(document.id());
    Ok(())
}

/// Saves the document and writes its recovery draft, so both stored files exist.
fn save_and_draft(repo: &FileDocumentRepository, document: &Document) -> TestResult {
    repo.save(document, None)?;
    write_draft_of(repo, document)
}

/// Reads the stored `kind` of `id`: `Ok(())` when it loads, or the refusal message.
fn read_outcome(
    kind: Kind,
    repo: &FileDocumentRepository,
    id: &DocumentId,
) -> TestResult<Result<(), String>> {
    match kind {
        Kind::Document => Ok(match repo.load(id) {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err("the document file is missing".to_owned()),
            Err(error) => Err(error.to_string()),
        }),
        Kind::Draft => {
            let claimed = repo.claim_draft(id);
            repo.release_draft(id);
            match claimed? {
                Some(Ok(_)) => Ok(Ok(())),
                Some(Err(message)) => Ok(Err(message)),
                None => Ok(Err("the draft file is missing".to_owned())),
            }
        }
    }
}

/// Writes `value` as the `kind` file, then checks that reading refuses it with every needle in the
/// refusal, and that the refused file keeps the bytes it was given.
fn assert_refused(
    label: &str,
    kind: Kind,
    repo: &FileDocumentRepository,
    root: &Path,
    value: &Value,
    needles: &[&str],
) -> TestResult {
    let id = document_id()?;
    let bytes = write_value(kind, root, value)?;
    let message = match read_outcome(kind, repo, &id)? {
        Err(message) => message,
        Ok(()) => return Err(format!("{label}: a refused file was read").into()),
    };
    for &needle in needles {
        assert!(
            message.contains(needle),
            "{label}: expected {needle:?} in the refusal {message:?}"
        );
    }
    assert_eq!(
        fs::read(kind.path(root))?,
        bytes,
        "{label}: refusing must not rewrite the file"
    );
    Ok(())
}

/// Removes `key` at every depth of a JSON value, as the image crop test does for its downgrades.
fn remove_key(value: &mut Value, key: &str) {
    match value {
        Value::Object(map) => {
            map.remove(key);
            for child in map.values_mut() {
                remove_key(child, key);
            }
        }
        Value::Array(values) => {
            for child in values {
                remove_key(child, key);
            }
        }
        _ => {}
    }
}

/// Rewrites a version 40 file as `version` (30 to 37): removes every stored 3D coordinate, which
/// those versions forbid, drops the page setup that versions below 32 forbid in the document and
/// in its history, and sets the version.
fn downgrade(value: &mut Value, version: u32) {
    remove_key(value, "xyz");
    remove_key(value, "coordinates_3d");
    if version < 32 {
        remove_key(value, "page_setup");
    }
    value["format_version"] = json!(version);
}

/// The first stored position of a file.
fn first_position_mut(value: &mut Value) -> TestResult<&mut Value> {
    value["document"]["positions"]
        .as_array_mut()
        .ok_or("the stored positions are not a list")?
        .first_mut()
        .ok_or_else(|| "the stored positions are empty".into())
}

/// The first stored position that carries an `xyz`.
fn xyz_position_mut(value: &mut Value) -> TestResult<&mut Value> {
    value["document"]["positions"]
        .as_array_mut()
        .ok_or("the stored positions are not a list")?
        .iter_mut()
        .find(|position| position.get("xyz").is_some())
        .ok_or_else(|| "no stored position carries xyz".into())
}

/// The history entry `index` of `stack`, which is `"undo"` or `"redo"`.
fn history_entry_mut<'a>(
    value: &'a mut Value,
    stack: &str,
    index: usize,
) -> TestResult<&'a mut Value> {
    value["history"][stack]
        .as_array_mut()
        .ok_or("the history stack is not a list")?
        .get_mut(index)
        .ok_or_else(|| format!("the {stack} history has no entry {index}").into())
}

/// The first coordinate change of history entry `index` of `stack`.
fn coordinate_change_mut<'a>(
    value: &'a mut Value,
    stack: &str,
    index: usize,
) -> TestResult<&'a mut Value> {
    history_entry_mut(value, stack, index)?["coordinates_3d"]
        .as_array_mut()
        .ok_or("the history entry has no coordinate changes")?
        .first_mut()
        .ok_or_else(|| "the history entry has no coordinate change".into())
}

/// Adds a key that the version forbids: a coordinate on the first position, or a change on the
/// first undo entry.
fn inject(value: &mut Value, injection: Injection) -> TestResult {
    let coordinate = json!({"x": 1.0, "y": 2.0, "z": 3.0});
    match injection {
        Injection::Position => {
            first_position_mut(value)?["xyz"] = coordinate;
        }
        Injection::History => {
            let position = first_position_mut(value)?;
            let change = json!({
                "instance": position["instance"].clone(),
                "atom": position["atom"].clone(),
                "before": null,
                "after": coordinate,
            });
            history_entry_mut(value, "undo", 0)?["coordinates_3d"] = json!([change]);
        }
    }
    Ok(())
}

fn malformed_cases() -> [Malformed; 7] {
    [
        Malformed {
            name: "a position xyz that is null",
            edit: |value| {
                xyz_position_mut(value)?["xyz"] = Value::Null;
                Ok(())
            },
            needles: &[XYZ_NOT_OBJECT],
        },
        Malformed {
            name: "a position xyz without z",
            edit: |value| {
                xyz_position_mut(value)?["xyz"] = json!({"x": 1.0, "y": 2.0});
                Ok(())
            },
            needles: &["missing field `z`"],
        },
        Malformed {
            name: "a position xyz with an extra key",
            edit: |value| {
                xyz_position_mut(value)?["xyz"] = json!({"x": 1.0, "y": 2.0, "z": 3.0, "w": 4.0});
                Ok(())
            },
            needles: &["unknown field `w`"],
        },
        Malformed {
            name: "a position xyz beyond the bound",
            edit: |value| {
                xyz_position_mut(value)?["xyz"] = json!({"x": 10000.5, "y": 0.0, "z": 0.0});
                Ok(())
            },
            needles: &[COORDINATE_REFUSAL],
        },
        Malformed {
            name: "an undo clear of an absent atom",
            edit: |value| {
                coordinate_change_mut(value, "undo", 3)?["atom"] = json!("a99");
                Ok(())
            },
            needles: &[UNDO_MISMATCH],
        },
        Malformed {
            name: "a redo set of an absent atom",
            edit: |value| {
                coordinate_change_mut(value, "redo", 0)?["atom"] = json!("a99");
                Ok(())
            },
            needles: &[REDO_MISMATCH],
        },
        Malformed {
            name: "an undo change with no before and no after",
            edit: |value| {
                let change = coordinate_change_mut(value, "undo", 2)?;
                change["before"] = Value::Null;
                change["after"] = Value::Null;
                Ok(())
            },
            needles: &[NO_OP_CHANGE],
        },
    ]
}

/// The exact bit patterns of a coordinate: `-0.0` and `0.0` differ, and so do neighbouring values.
fn bits(value: Coordinate3d) -> [u64; 3] {
    [
        value.x().to_bits(),
        value.y().to_bits(),
        value.z().to_bits(),
    ]
}

/// The bit patterns of an `xyz` object read back from JSON.
fn stored_bits(stored: &Value) -> TestResult<[u64; 3]> {
    let axis = |name: &str| -> TestResult<u64> {
        let number = stored[name]
            .as_f64()
            .ok_or_else(|| format!("xyz {name} is not a number"))?;
        Ok(number.to_bits())
    };
    Ok([axis("x")?, axis("y")?, axis("z")?])
}

/// The stored position of `atom` in `instance`, if the file has one.
fn find_position(raw: &Value, instance: ObjectId, atom: AtomId) -> TestResult<Option<&Value>> {
    let (instance, atom) = (instance.to_string(), atom.to_string());
    let positions = raw["document"]["positions"]
        .as_array()
        .ok_or("the stored positions are not a list")?;
    Ok(positions.iter().find(|position| {
        position.get("instance").and_then(Value::as_str) == Some(instance.as_str())
            && position.get("atom").and_then(Value::as_str) == Some(atom.as_str())
    }))
}

/// The stored `xyz` of `atom` in `instance`, or `None` when that position writes none.
fn stored_xyz(raw: &Value, instance: ObjectId, atom: AtomId) -> TestResult<Option<&Value>> {
    let position = find_position(raw, instance, atom)?
        .ok_or_else(|| format!("no stored position for {instance} {atom}"))?;
    Ok(position.get("xyz"))
}

/// The number of coordinate changes in each entry of `stack`; an entry without the key counts zero.
fn coordinate_change_counts(raw: &Value, stack: &str) -> TestResult<Vec<usize>> {
    let entries = raw["history"][stack]
        .as_array()
        .ok_or("the history stack is not a list")?;
    Ok(entries
        .iter()
        .map(|entry| {
            entry
                .get("coordinates_3d")
                .and_then(Value::as_array)
                .map_or(0, Vec::len)
        })
        .collect())
}

/// The stored coordinates as text. Debug prints the shortest text that reads back as the same f64,
/// so the text changes with any bit, `-0.0` included.
fn coordinate_text(parts: &DocumentParts) -> String {
    let history: Vec<_> = parts
        .undo
        .iter()
        .chain(&parts.redo)
        .map(|set| &set.coordinates_3d)
        .collect();
    format!("{:?} {history:?}", parts.coordinates_3d)
}

fn xyz(x: f64, y: f64, z: f64) -> TestResult<Coordinate3d> {
    Ok(Coordinate3d::new(x, y, z)?)
}

/// The coordinate `a1` first stores. `0.1 + 0.2` is not exact in binary, so its bits must survive.
fn set_value() -> TestResult<Coordinate3d> {
    xyz(0.1 + 0.2, -10000.0, 10000.0)
}

/// The coordinate `a2` stores and then clears. `5e-324` is the smallest subnormal, and `-0.0`
/// keeps its sign.
fn second_value() -> TestResult<Coordinate3d> {
    xyz(5e-324, -0.0, 1.5)
}

/// The coordinate that overwrites `a1`.
fn overwrite_value() -> TestResult<Coordinate3d> {
    xyz(-0.0, 10000.0, -10000.0)
}

/// The coordinate that sets `a2` again after its clear, and is then undone into the redo list.
fn redo_value() -> TestResult<Coordinate3d> {
    xyz(-10000.0, 0.1 + 0.2, -0.0)
}

/// Two coordinates whose values print to about 24 bytes each: tiny magnitudes in exponent form.
/// `flipped` swaps which axis holds which value, so consecutive values always differ.
fn long_xyz(flipped: bool) -> TestResult<Coordinate3d> {
    let tiny = f64::MIN_POSITIVE;
    let tiny_and_a_half = tiny * 1.5;
    if flipped {
        xyz(-tiny_and_a_half, tiny, -tiny)
    } else {
        xyz(-tiny, -tiny_and_a_half, tiny)
    }
}

/// A command that sets the 3D coordinates of `entries` in `instance`; `None` clears an atom's.
fn set_3d(
    instance: ObjectId,
    entries: impl IntoIterator<Item = (AtomId, Option<Coordinate3d>)>,
) -> Command {
    Command::SetAtomCoordinates3d {
        instance,
        atoms: entries
            .into_iter()
            .map(|(atom, value)| (AtomRef::Id(atom), value))
            .collect(),
    }
}

fn carbon() -> TestResult<Atom> {
    let element = Element::from_symbol("C").ok_or("C is not an element symbol")?;
    Ok(Atom::from(element))
}

/// Adds `count` carbons in one transaction, at distinct places, to the one instance of `document`.
fn add_carbons(document: &mut Document, first: u32, count: u32) -> TestResult {
    let mut commands = Vec::new();
    for index in first..first + count {
        commands.push(Command::AddAtom {
            atom: carbon()?,
            positions: NewAtomPositions::Single(Point::new(f64::from(index) * 30.0, 0.0)?),
            bond_to: None,
        });
    }
    document.apply(&commands)?;
    Ok(())
}

fn carbon_document(title: &str, count: u32) -> TestResult<Document> {
    let mut document = Document::new(document_id()?, title)?;
    add_carbons(&mut document, 0, count)?;
    Ok(document)
}

fn atom_ids(document: &Document) -> Vec<AtomId> {
    document.atoms().map(|(atom, _)| atom).collect()
}

fn three_atoms(document: &Document) -> TestResult<[AtomId; 3]> {
    Ok(<[AtomId; 3]>::try_from(atom_ids(document).as_slice())?)
}

/// Three carbons in the first instance, and this history: undo holds the atom addition, the set of
/// `a1` and `a2`, the overwrite of `a1`, and the clear of `a2`; redo holds the set of `a2` that was
/// undone. So `a1` keeps its overwrite, and `a2` is clear.
fn coordinate_document() -> TestResult<Document> {
    let mut document = carbon_document("Coordinates", 3)?;
    let instance = document.first_instance();
    let [a1, a2, _] = three_atoms(&document)?;
    document.apply(&[set_3d(
        instance,
        [(a1, Some(set_value()?)), (a2, Some(second_value()?))],
    )])?;
    document.apply(&[set_3d(instance, [(a1, Some(overwrite_value()?))])])?;
    document.apply(&[set_3d(instance, [(a2, None)])])?;
    document.apply(&[set_3d(instance, [(a2, Some(redo_value()?))])])?;
    document.undo()?;
    Ok(document)
}

/// The largest document the limits allow: `MAX_ATOMS` carbons in each of `MAX_INSTANCES`
/// placements, every placement with long coordinates, and an undo entry that overwrites the
/// coordinates of the first placement.
fn largest_document() -> TestResult<Document> {
    let mut document = Document::new(document_id()?, "Largest")?;
    for batch in 0..LARGEST_BATCHES {
        add_carbons(&mut document, batch * BATCH_ATOMS, BATCH_ATOMS)?;
    }
    for _ in 1..MAX_INSTANCES {
        document.apply(&[Command::AddInstance {
            source: None,
            offset: Vector { dx: 0.0, dy: 40.0 },
        }])?;
    }
    let atoms = atom_ids(&document);
    let instances: Vec<ObjectId> = document.instances().collect();
    assert_eq!(
        atoms.len(),
        MAX_ATOMS,
        "the largest document holds MAX_ATOMS atoms"
    );
    assert_eq!(
        instances.len(),
        MAX_INSTANCES,
        "the largest document holds MAX_INSTANCES placements"
    );
    // One transaction per placement keeps each history entry under the admission limit.
    let long = long_xyz(false)?;
    for &instance in &instances {
        document.apply(&[set_3d(
            instance,
            atoms.iter().map(|&atom| (atom, Some(long))),
        )])?;
    }
    let first = instances
        .first()
        .copied()
        .ok_or("the largest document has no placement")?;
    let other = long_xyz(true)?;
    document.apply(&[set_3d(first, atoms.iter().map(|&atom| (atom, Some(other))))])?;
    Ok(document)
}

/// One molecule of 100 carbons whose undo list is full: the first entry sets every coordinate, and
/// each later one overwrites them all, so each later change stores a before and an after value.
fn dense_history_document() -> TestResult<Document> {
    let mut document = carbon_document("Dense history", 100)?;
    let instance = document.first_instance();
    let atoms = atom_ids(&document);
    let low = long_xyz(false)?;
    let high = long_xyz(true)?;
    for step in 0..HISTORY_LIMIT - 1 {
        let value = if step % 2 == 0 { low } else { high };
        document.apply(&[set_3d(
            instance,
            atoms.iter().map(|&atom| (atom, Some(value))),
        )])?;
    }
    assert_eq!(
        document.undo_depth(),
        HISTORY_LIMIT,
        "the dense history fills the undo list"
    );
    Ok(document)
}

#[test]
fn writes_every_state_and_round_trips() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = coordinate_document()?;
    let instance = document.first_instance();
    let [a1, a2, a3] = three_atoms(&document)?;
    save_and_draft(&repo, &document)?;
    let expected = document.to_parts();

    for kind in [Kind::Document, Kind::Draft] {
        let raw = read_json(&kind.path(root.path()))?;
        assert_eq!(
            raw["format_version"], 40,
            "{kind:?}: the current write is version 40"
        );
        assert_eq!(
            stored_xyz(&raw, instance, a1)?
                .map(stored_bits)
                .transpose()?,
            Some(bits(overwrite_value()?)),
            "{kind:?}: a1 stores its overwritten coordinate, bit for bit"
        );
        assert!(
            stored_xyz(&raw, instance, a2)?.is_none(),
            "{kind:?}: a2 is clear, so its position writes no xyz"
        );
        assert!(
            stored_xyz(&raw, instance, a3)?.is_none(),
            "{kind:?}: a3 never had a coordinate"
        );
        assert_eq!(
            coordinate_change_counts(&raw, "undo")?,
            [0, 2, 1, 1],
            "{kind:?}: each undo entry carries its coordinate changes"
        );
        assert_eq!(
            coordinate_change_counts(&raw, "redo")?,
            [1],
            "{kind:?}: the redo entry carries its coordinate change"
        );
    }

    let loaded = repo
        .load(document.id())?
        .ok_or("the saved document is missing")?;
    assert_eq!(
        loaded.to_parts(),
        expected,
        "the saved document reads back equal"
    );
    assert_eq!(
        coordinate_text(&loaded.to_parts()),
        coordinate_text(&expected),
        "the saved coordinates read back with the same bits"
    );
    assert_eq!(
        loaded.coordinate_3d(instance, a1).map(bits),
        Some(bits(overwrite_value()?)),
        "the reloaded a1 keeps its bits"
    );

    let draft = match repo.claim_draft(document.id())? {
        Some(Ok(draft)) => draft,
        other => return Err(format!("the draft did not claim: {other:?}").into()),
    };
    repo.release_draft(document.id());
    assert_eq!(
        draft.document.to_parts(),
        expected,
        "the draft reads back equal"
    );
    assert_eq!(
        coordinate_text(&draft.document.to_parts()),
        coordinate_text(&expected),
        "the draft's coordinates read back with the same bits"
    );
    Ok(())
}

#[test]
fn no_xyz_writes_no_key() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = carbon_document("Plain", 2)?;
    save_and_draft(&repo, &document)?;
    for kind in [Kind::Document, Kind::Draft] {
        let text = fs::read_to_string(kind.path(root.path()))?;
        assert!(
            !text.contains("\"xyz\""),
            "{kind:?}: a document without 3D coordinates writes no xyz key: {text}"
        );
        assert!(
            !text.contains("coordinates_3d"),
            "{kind:?}: a document without 3D coordinates writes no coordinates_3d key: {text}"
        );
    }
    Ok(())
}

#[test]
fn malformed_v38_is_refused_untouched() -> TestResult {
    for kind in [Kind::Document, Kind::Draft] {
        for case in malformed_cases() {
            let root = tempfile::tempdir()?;
            let repo = FileDocumentRepository::new(root.path());
            save_and_draft(&repo, &coordinate_document()?)?;
            let mut value = read_json(&kind.path(root.path()))?;
            (case.edit)(&mut value)?;
            let label = format!("{kind:?} with {}", case.name);
            assert_refused(&label, kind, &repo, root.path(), &value, case.needles)?;
        }
    }
    Ok(())
}

#[test]
fn v30_to_v37_forbid_the_keys() -> TestResult {
    for version in 30..=37 {
        for kind in [Kind::Document, Kind::Draft] {
            for injection in [Injection::Position, Injection::History] {
                let label = format!("version {version} {kind:?} with {injection:?}");
                let root = tempfile::tempdir()?;
                let repo = FileDocumentRepository::new(root.path());
                let mut document = carbon_document("Coordinates", 3)?;
                let instance = document.first_instance();
                let [a1, _, _] = three_atoms(&document)?;
                // The coordinate shares its history entry with a title change, so the entry is
                // not empty once the coordinate is removed, and the history stays consistent.
                document.apply(&[
                    Command::Rename {
                        title: "Coordinates with 3D".to_owned(),
                    },
                    set_3d(instance, [(a1, Some(set_value()?))]),
                ])?;
                save_and_draft(&repo, &document)?;
                let mut value = read_json(&kind.path(root.path()))?;
                assert_eq!(
                    read_outcome(kind, &repo, document.id())?,
                    Ok(()),
                    "{label}: the version 40 file with a stored coordinate must read"
                );
                downgrade(&mut value, version);
                write_value(kind, root.path(), &value)?;
                assert_eq!(
                    read_outcome(kind, &repo, document.id())?,
                    Ok(()),
                    "{label}: the downgraded file without 3D coordinates must read"
                );
                inject(&mut value, injection)?;
                assert_refused(&label, kind, &repo, root.path(), &value, &[FORBIDDEN])?;
            }
        }
    }
    Ok(())
}

#[test]
fn v41_is_refused_untouched() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = coordinate_document()?;
    save_and_draft(&repo, &document)?;
    for kind in [Kind::Document, Kind::Draft] {
        let mut value = read_json(&kind.path(root.path()))?;
        value["format_version"] = json!(41);
        assert_refused(
            &format!("{kind:?} as version 41"),
            kind,
            &repo,
            root.path(),
            &value,
            &[VERSION_41, VERSION_LIST_END],
        )?;
    }
    let future = fs::read(document_path(root.path()))?;
    assert!(
        repo.save(&document, Some(document.revision())).is_err(),
        "a version 41 document must not be saved over"
    );
    assert_eq!(
        fs::read(document_path(root.path()))?,
        future,
        "a refused save must not rewrite the version 41 file"
    );
    Ok(())
}

#[test]
fn v37_reads_with_none_and_is_archived() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = carbon_document("Plain", 2)?;
    save_and_draft(&repo, &document)?;

    let mut value = read_json(&document_path(root.path()))?;
    value["format_version"] = json!(37);
    let original = serde_json::to_vec_pretty(&value)?;
    fs::write(document_path(root.path()), &original)?;
    let loaded = repo
        .load(document.id())?
        .ok_or("the version 37 document is missing")?;
    assert_eq!(
        loaded, document,
        "a version 37 document without 3D coordinates reads with none"
    );
    assert_eq!(
        fs::read(document_path(root.path()))?,
        original,
        "reading must not rewrite the version 37 file"
    );

    repo.save(&loaded, Some(loaded.revision()))?;
    let archive = repo.migrated_path(document.id(), 37);
    assert!(
        archive.exists(),
        "the first version 40 write must archive the version 37 file"
    );
    assert_eq!(
        fs::read(archive)?,
        original,
        "the archived bytes must be the exact version 37 file"
    );
    assert_eq!(
        read_json(&document_path(root.path()))?["format_version"],
        40,
        "the saved document is version 40"
    );

    // `save_and_draft` left its draft on disk, so the draft is rewritten in place, not written again.
    let mut draft_value = read_json(&draft_path(root.path()))?;
    draft_value["format_version"] = json!(37);
    let draft_original = serde_json::to_vec_pretty(&draft_value)?;
    fs::write(draft_path(root.path()), &draft_original)?;
    assert_eq!(
        repo.claim_draft(loaded.id())?,
        Some(Ok(draft_of(&loaded))),
        "the version 37 draft reads with none"
    );
    repo.prepare_draft_for_recovery(
        loaded.id(),
        DraftRecoveryTarget::Original {
            base_revision: loaded.revision(),
        },
    )?;
    let draft_archive = repo.migrated_draft_path(loaded.id(), 37);
    assert!(
        draft_archive.exists(),
        "the version 37 draft must be archived before recovery"
    );
    assert_eq!(
        fs::read(draft_archive)?,
        draft_original,
        "the archived draft bytes must be the exact version 37 file"
    );
    repo.release_draft(loaded.id());
    Ok(())
}

#[test]
fn worst_case_fits_the_persistence_weight() -> TestResult {
    let documents = [
        ("the largest document", largest_document()?),
        ("the dense history", dense_history_document()?),
    ];
    for (label, document) in documents {
        let root = tempfile::tempdir()?;
        let repo = FileDocumentRepository::new(root.path());
        save_and_draft(&repo, &document)?;
        let weight = document.persistence_weight();
        for kind in [Kind::Document, Kind::Draft] {
            let written = fs::metadata(kind.path(root.path()))?.len();
            assert!(
                written <= u64::try_from(weight)?,
                "{label}: the {kind:?} file is {written} bytes, above its persistence weight {weight}"
            );
        }
        assert_eq!(
            repo.load(document.id())?,
            Some(document),
            "{label} reads back equal"
        );
    }
    Ok(())
}
