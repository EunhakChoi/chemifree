//! Native version 36 scientific orbitals. Every orbital state of a document or draft, the current
//! objects and both sides of each undo and redo entry, holds exactly the keys `kind`, `orbital`,
//! `position`, `size`, `angle_deg`, `fill` and `color`, and no history entry changes an orbital's
//! kind. Versions 34 and 35 forbid orbital objects anywhere, including history, and version 38 is
//! refused untouched. A version 35 file reads unchanged, and its original bytes are archived before
//! the first version 37 write. One orbital's persistence reservation covers its longest encoding,
//! and a worst-case file fits its reservation.
use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{Command, Document, DocumentId, DocumentParts, ObjectId, Point};
use chemifree_domain::scene::{
    DeleteMode, Graphic, GraphicDash, GraphicShape, GraphicStyle, Orbital, OrbitalFill,
    OrbitalKind, SceneObject,
};
use chemifree_providers::FileDocumentRepository;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn Error>>;

/// The serial of the lobe that [`orbitals_document`] adds first. Serial 1 is the molecule instance
/// that every new document holds.
const LOBE_SERIAL: u32 = 2;
/// The serial of the dxy that [`orbitals_document`] adds and later deletes.
const DXY_SERIAL: u32 = 3;
/// The serial of the dz2 plus that [`orbitals_document`] adds and then undoes.
const DZ2_PLUS_SERIAL: u32 = 4;
/// The serial of the rectangle that [`graphics_document`] adds first.
const RECTANGLE_SERIAL: u32 = 2;
/// The serial of the ellipse that [`graphics_document`] adds and later deletes.
const ELLIPSE_SERIAL: u32 = 3;
/// Orbital states of [`orbitals_document`]: the current lobe, then six orbital sides in history.
const ORBITAL_STATES: usize = 7;
/// The serial of the worst-case orbital. It has ten digits, so its stored id `s1000000000` is as
/// long as any id a serial can store.
const WORST_SERIAL: u32 = 1_000_000_000;
/// Worst-case orbitals in the file test.
const WORST_ORBITALS: u32 = 100;
/// The stored entry of the worst-case orbital, `{"id":"s1000000000","state":{...}}`: its ten-digit
/// id, a filled hybrid minus with a canonical colour, and the longest stored lexemes. It is 239
/// bytes.
const WORST_ENTRY_BYTES: usize = 239;
/// `persistence_weight` charges 16 bytes for each root id, on top of an object's own reservation.
const ROOT_ID_RESERVE: usize = 16;
/// Coordinates with the longest stored lexemes: 17 significant digits and a three-digit exponent,
/// 24 bytes with the sign.
const WORST_X: &str = "-1.2345678901234567e-100";
const WORST_Y: &str = "-2.2345678901234567e-100";
/// A size just under the 200 pt limit, stored in 18 bytes with no exponent.
const WORST_SIZE: &str = "199.99999999999997";
/// The longest stored angle. An angle is never negative, so this lexeme is 23 bytes.
const WORST_ANGLE: &str = "1.2345678901234567e-100";
/// The refusal of a size, angle, fill or colour that the domain does not store as written.
const ORBITAL_REFUSAL: &str = "An orbital's size must be finite and within 4–200 pt, its angle_deg must be finite and stored in [0, 360) with no negative zero, its fill may be shaded only for s, oval, lobe or p, and its color must be null or canonical opaque #RRGGBB with uppercase hex digits.";
/// The refusal of an orbital state without its `color` key in versions 36 and 37.
const MISSING_COLOR: &str = "Orbital color is required as null or a string in v36–37.";
/// The refusal of an orbital object in versions 1 to 35, including history.
const FORBIDDEN_ORBITAL: &str = "Orbital objects are forbidden in v1–35, including history.";
/// The refusal of a history entry that changes an object's kind, which an orbital kind change does.
const KIND_CHANGE_REFUSAL: &str = "changes an object's kind";

/// Which stored file a case reads or writes: the document file or the recovery draft.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Document,
    Draft,
}

const KINDS: [Kind; 2] = [Kind::Document, Kind::Draft];

/// A stored state that a case edits, by its place in the file. [`orbitals_document`] and
/// [`graphics_document`] share one history layout, so one set of pointers names the same places
/// in both.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// The first current object of the kind.
    Current,
    /// The after side of the add of the second object, which the later delete removes.
    HistoryOnly,
    /// The before side of the update of the first object.
    UndoBefore,
    /// The after side of the update of the first object.
    UndoAfter,
    /// The after side of the redo entry, which is the add of the last object.
    RedoAfter,
}

const PLACES: [Place; 5] = [
    Place::Current,
    Place::HistoryOnly,
    Place::UndoBefore,
    Place::UndoAfter,
    Place::RedoAfter,
];

/// A stored orbital state that versions 36 and 37 refuse, and the refusal's needle.
struct InvalidOrbital {
    name: &'static str,
    state: Value,
    needle: &'static str,
}

fn document_id() -> Result<DocumentId, Box<dyn Error>> {
    DocumentId::parse("orbital-format")
        .ok_or_else(|| "orbital-format is not a document identifier".into())
}

fn object(serial: u32) -> Result<ObjectId, Box<dyn Error>> {
    ObjectId::from_serial(serial)
        .ok_or_else(|| format!("{serial} is not an object identifier").into())
}

fn point(x: f64, y: f64) -> Result<Point, Box<dyn Error>> {
    Ok(Point::new(x, y)?)
}

/// An orbital of `kind` with its nucleus at (`x`, `y`), a lobe length of `size`, and the given
/// `angle_deg`, `fill` and `color`.
fn orbital(
    kind: OrbitalKind,
    x: f64,
    y: f64,
    size: f64,
    angle_deg: f64,
    fill: OrbitalFill,
    color: Option<&str>,
) -> Result<Orbital, Box<dyn Error>> {
    Ok(Orbital::new(
        kind,
        point(x, y)?,
        size,
        angle_deg,
        fill,
        color.map(str::to_owned),
    )?)
}

/// The command that adds `orbital` at the top level.
fn add_orbital(orbital: Orbital) -> Command {
    Command::AddOrbital {
        orbital,
        parent: None,
        index: None,
    }
}

/// The command that replaces the size, angle, fill and colour of the orbital with `serial`.
fn update_orbital(
    serial: u32,
    size: f64,
    angle_deg: f64,
    fill: OrbitalFill,
    color: Option<&str>,
) -> Result<Command, Box<dyn Error>> {
    Ok(Command::UpdateOrbital {
        object: object(serial)?,
        size,
        angle_deg,
        fill,
        color: color.map(str::to_owned),
    })
}

/// The command that adds a graphic of `shape` between two points, at the top level.
fn add_graphic(
    shape: GraphicShape,
    style: Option<GraphicStyle>,
    [first, second]: [(f64, f64); 2],
) -> Result<Command, Box<dyn Error>> {
    Ok(Command::AddGraphic {
        graphic: Graphic {
            line_width_pt: None,
            arrow: None,
            style,
            shape,
            points: vec![point(first.0, first.1)?, point(second.0, second.1)?],
        },
        parent: None,
        index: None,
    })
}

/// A new document that applies each command in its own transaction.
fn document_with(title: &str, steps: Vec<Command>) -> Result<Document, Box<dyn Error>> {
    let mut document = Document::new(document_id()?, title)?;
    for step in steps {
        document.apply(&[step])?;
    }
    Ok(document)
}

fn empty_document() -> Result<Document, Box<dyn Error>> {
    Ok(Document::new(document_id()?, "Reservation")?)
}

/// Four transactions and one undo. A lobe is added, then a dxy is added and deleted, so the dxy
/// survives only in history. The lobe takes a new size, angle, fill and colour. A dz2 plus is
/// added and then undone, so it is redoable. The current orbital is the lobe.
fn orbitals_document() -> Result<Document, Box<dyn Error>> {
    let mut document = document_with(
        "Orbitals",
        vec![
            add_orbital(orbital(
                OrbitalKind::Lobe,
                0.,
                0.,
                20.,
                30.,
                OrbitalFill::Open,
                Some("#FF0000"),
            )?),
            add_orbital(orbital(
                OrbitalKind::Dxy,
                40.,
                0.,
                20.,
                0.,
                OrbitalFill::Open,
                None,
            )?),
            Command::DeleteObjects {
                objects: vec![object(DXY_SERIAL)?],
                mode: DeleteMode::Subtree,
            },
            update_orbital(LOBE_SERIAL, 40., 45., OrbitalFill::Filled, Some("#0000FF"))?,
            add_orbital(orbital(
                OrbitalKind::Dz2Plus,
                80.,
                0.,
                20.,
                90.,
                OrbitalFill::Open,
                Some("#00FF00"),
            )?),
        ],
    )?;
    document.undo()?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (4, 1),
        "four transactions are undoable, and the last one is redoable"
    );
    Ok(document)
}

/// The same history shape as [`orbitals_document`], with graphics: a rectangle is added, an ellipse
/// is added and deleted, the rectangle takes a new style, and a line is added and undone. The
/// current object is the rectangle. Versions 34 and 35 keep graphics, so this file is a valid
/// version 34 or 35 file, and both forbid orbitals, so a case that holds an orbital at one place of
/// this file is refused for that orbital alone.
fn graphics_document() -> Result<Document, Box<dyn Error>> {
    let mut document = document_with(
        "Graphics",
        vec![
            add_graphic(
                GraphicShape::Rectangle,
                Some(rectangle_style()),
                [(0., 0.), (40., 20.)],
            )?,
            add_graphic(
                GraphicShape::Ellipse,
                Some(ellipse_style()),
                [(60., 0.), (100., 30.)],
            )?,
            Command::DeleteObjects {
                objects: vec![object(ELLIPSE_SERIAL)?],
                mode: DeleteMode::Subtree,
            },
            Command::SetGraphicStyle {
                object: object(RECTANGLE_SERIAL)?,
                style: Some(restyled_rectangle_style()),
            },
            add_graphic(GraphicShape::Line, None, [(0., 100.), (40., 100.)])?,
        ],
    )?;
    document.undo()?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (4, 1),
        "four transactions are undoable, and the last one is redoable"
    );
    Ok(document)
}

fn rectangle_style() -> GraphicStyle {
    GraphicStyle {
        color: Some("#FF0000".to_owned()),
        dash: GraphicDash::Dashed,
        fill: Some("#00FF00".to_owned()),
    }
}

fn restyled_rectangle_style() -> GraphicStyle {
    GraphicStyle {
        color: Some("#00FF00".to_owned()),
        dash: GraphicDash::Solid,
        fill: None,
    }
}

fn ellipse_style() -> GraphicStyle {
    GraphicStyle {
        color: None,
        dash: GraphicDash::Dotted,
        fill: Some("#0000FF".to_owned()),
    }
}

/// The lobe of [`orbitals_document`] before its update, in its stored form.
fn lobe_red_stored() -> Value {
    json!({"kind": "orbital", "orbital": "lobe", "position": {"x": 0.0, "y": 0.0}, "size": 20.0, "angle_deg": 30.0, "fill": "open", "color": "#FF0000"})
}

/// The lobe after its update, in its stored form.
fn lobe_blue_stored() -> Value {
    json!({"kind": "orbital", "orbital": "lobe", "position": {"x": 0.0, "y": 0.0}, "size": 40.0, "angle_deg": 45.0, "fill": "filled", "color": "#0000FF"})
}

/// The dxy of [`orbitals_document`], in its stored form.
fn dxy_stored() -> Value {
    json!({"kind": "orbital", "orbital": "dxy", "position": {"x": 40.0, "y": 0.0}, "size": 20.0, "angle_deg": 0.0, "fill": "open", "color": null})
}

/// The dz2 plus of [`orbitals_document`], in its stored form.
fn dz2_plus_stored() -> Value {
    json!({"kind": "orbital", "orbital": "dz2_plus", "position": {"x": 80.0, "y": 0.0}, "size": 20.0, "angle_deg": 90.0, "fill": "open", "color": "#00FF00"})
}

/// The stored form of the orbital state that `place` names in [`orbitals_document`].
fn expected_at(place: Place) -> Value {
    match place {
        Place::Current | Place::UndoAfter => lobe_blue_stored(),
        Place::HistoryOnly => dxy_stored(),
        Place::UndoBefore => lobe_red_stored(),
        Place::RedoAfter => dz2_plus_stored(),
    }
}

/// The orbital with the longest stored encoding: a filled hybrid minus with a canonical colour,
/// the longest lexemes for its nucleus and size, and the longest angle.
fn worst_orbital() -> Result<Orbital, Box<dyn Error>> {
    orbital(
        OrbitalKind::HybridMinus,
        WORST_X.parse()?,
        WORST_Y.parse()?,
        WORST_SIZE.parse()?,
        WORST_ANGLE.parse()?,
        OrbitalFill::Filled,
        Some("#ABCDEF"),
    )
}

/// `base` with each orbital added as a root under its serial. The object counter moves past the
/// largest serial, so the restored document owns every identifier that it names.
fn with_orbitals(base: &Document, orbitals: &[(u32, Orbital)]) -> Result<Document, Box<dyn Error>> {
    let mut parts: DocumentParts = base.to_parts();
    for (serial, orbital) in orbitals {
        let id = object(*serial)?;
        parts
            .objects
            .push((id, SceneObject::Orbital(orbital.clone())));
        parts.roots.push(id);
    }
    if let Some(largest) = orbitals.iter().map(|(serial, _)| *serial).max() {
        parts.next_object = parts.next_object.max(largest + 1);
    }
    Ok(Document::restore(parts)?)
}

fn draft_of(document: &Document) -> Draft {
    Draft {
        document: document.clone(),
        base_revision: document.revision(),
        saved_at_ms: 42,
    }
}

/// The copy of `state` with `key` set to `value`.
fn with_field(mut state: Value, key: &str, value: Value) -> Value {
    if let Some(fields) = state.as_object_mut() {
        fields.insert(key.to_owned(), value);
    }
    state
}

/// The copy of `state` without `key`.
fn without_field(mut state: Value, key: &str) -> Value {
    if let Some(fields) = state.as_object_mut() {
        fields.remove(key);
    }
    state
}

fn invalid_orbitals() -> Vec<InvalidOrbital> {
    vec![
        InvalidOrbital {
            name: "size 3",
            state: with_field(lobe_red_stored(), "size", json!(3.0)),
            needle: ORBITAL_REFUSAL,
        },
        InvalidOrbital {
            name: "size 201",
            state: with_field(lobe_red_stored(), "size", json!(201.0)),
            needle: ORBITAL_REFUSAL,
        },
        InvalidOrbital {
            name: "angle 360",
            state: with_field(lobe_red_stored(), "angle_deg", json!(360.0)),
            needle: ORBITAL_REFUSAL,
        },
        InvalidOrbital {
            name: "negative zero angle",
            state: with_field(lobe_red_stored(), "angle_deg", json!(-0.0)),
            needle: ORBITAL_REFUSAL,
        },
        InvalidOrbital {
            name: "shaded dxy",
            state: with_field(
                with_field(lobe_red_stored(), "orbital", json!("dxy")),
                "fill",
                json!("shaded"),
            ),
            needle: ORBITAL_REFUSAL,
        },
        InvalidOrbital {
            name: "lowercase colour",
            state: with_field(lobe_red_stored(), "color", json!("#ff0000")),
            needle: ORBITAL_REFUSAL,
        },
        InvalidOrbital {
            name: "missing colour",
            state: without_field(lobe_red_stored(), "color"),
            needle: MISSING_COLOR,
        },
        InvalidOrbital {
            name: "extra field",
            state: with_field(lobe_red_stored(), "opacity", json!(1)),
            needle: "unknown field `opacity`",
        },
        InvalidOrbital {
            name: "unknown orbital",
            state: with_field(lobe_red_stored(), "orbital", json!("hexagon")),
            needle: "unknown variant `hexagon`",
        },
        InvalidOrbital {
            name: "unknown fill",
            state: with_field(lobe_red_stored(), "fill", json!("dashed")),
            needle: "unknown variant `dashed`",
        },
    ]
}

/// The JSON pointer of every object of `kind` in a stored file, at any depth: the current objects
/// and both sides of every history entry.
fn kind_pointers(value: &Value, kind: &str) -> Vec<String> {
    fn collect(value: &Value, kind: &str, pointer: &str, found: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                if map.get("kind").and_then(Value::as_str) == Some(kind) {
                    found.push(pointer.to_owned());
                }
                for (key, child) in map {
                    collect(child, kind, &format!("{pointer}/{key}"), found);
                }
            }
            Value::Array(values) => {
                for (index, child) in values.iter().enumerate() {
                    collect(child, kind, &format!("{pointer}/{index}"), found);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    collect(value, kind, "", &mut found);
    found
}

/// The JSON pointer of the state that `place` names in a stored file. The current place is the
/// first object of `kind` among the current objects.
fn pointer_of(value: &Value, place: Place, kind: &str) -> Result<String, Box<dyn Error>> {
    let pointer = match place {
        Place::Current => kind_pointers(value, kind)
            .into_iter()
            .find(|pointer| pointer.starts_with("/document/"))
            .ok_or_else(|| format!("the document has no current {kind} object"))?,
        Place::HistoryOnly => "/history/undo/1/objects/0/after".to_owned(),
        Place::UndoBefore => "/history/undo/3/objects/0/before".to_owned(),
        Place::UndoAfter => "/history/undo/3/objects/0/after".to_owned(),
        Place::RedoAfter => "/history/redo/0/objects/0/after".to_owned(),
    };
    Ok(pointer)
}

/// The stored state at `pointer`, which must exist.
fn state_at<'a>(value: &'a Value, pointer: &str) -> Result<&'a Value, String> {
    value
        .pointer(pointer)
        .ok_or_else(|| format!("no stored state at {pointer}"))
}

/// Replaces the stored state at `pointer`, which must exist, with `state`.
fn replace_state(value: &mut Value, pointer: &str, state: Value) -> Result<(), String> {
    let slot = value
        .pointer_mut(pointer)
        .ok_or_else(|| format!("no stored state at {pointer}"))?;
    *slot = state;
    Ok(())
}

/// Changes the kind of the orbital state at `pointer`, which must be an orbital, to `orbital`.
fn set_orbital_kind(value: &mut Value, pointer: &str, orbital: &str) -> Result<(), String> {
    let state = value
        .pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .filter(|state| state.get("kind").and_then(Value::as_str) == Some("orbital"))
        .ok_or_else(|| format!("no orbital state at {pointer}"))?;
    state.insert("orbital".to_owned(), json!(orbital));
    Ok(())
}

/// Panics when a file of version 34 or 35 holds an orbital, because the downgrade helper cannot
/// remove one.
fn assert_no_orbitals(value: &Value) {
    match value {
        Value::Object(map) => {
            assert!(
                map.get("kind").and_then(Value::as_str) != Some("orbital"),
                "a v1–35 file cannot hold an orbital; this helper does not strip one"
            );
            for child in map.values() {
                assert_no_orbitals(child);
            }
        }
        Value::Array(values) => {
            for child in values {
                assert_no_orbitals(child);
            }
        }
        _ => {}
    }
}

/// Rewrites a graphics file of [`graphics_document`] as `version`, which must be 34 or 35: both
/// keep each graphic's style, so only the version number changes.
fn downgraded(mut value: Value, version: u64) -> Value {
    assert_no_orbitals(&value);
    value["format_version"] = json!(version);
    value
}

/// The entry of the object with id `id` in a stored file: an object that holds that `id` and a
/// `state`.
fn object_entry<'a>(value: &'a Value, id: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => {
            if map.get("id").and_then(Value::as_str) == Some(id) && map.contains_key("state") {
                return Some(value);
            }
            map.values().find_map(|child| object_entry(child, id))
        }
        Value::Array(values) => values.iter().find_map(|child| object_entry(child, id)),
        _ => None,
    }
}

/// Every orbital state of a stored version 37 file holds its exact stored form at its place, and
/// the file has [`ORBITAL_STATES`] of them, current and history.
fn assert_orbital_states(label: &str, value: &Value) -> TestResult {
    assert_eq!(
        value["format_version"], 37,
        "{label}: the file must be version 37"
    );
    let pointers = kind_pointers(value, "orbital");
    assert_eq!(
        pointers.len(),
        ORBITAL_STATES,
        "{label}: the orbital states, current and history"
    );
    for place in PLACES {
        let pointer = pointer_of(value, place, "orbital")?;
        assert_eq!(
            state_at(value, &pointer)?,
            &expected_at(place),
            "{label}: {place:?} at {pointer} must hold its orbital state"
        );
    }
    Ok(())
}

/// A temporary repository holding the document under test.
struct Store {
    root: tempfile::TempDir,
    repo: FileDocumentRepository,
    id: DocumentId,
}

impl Store {
    fn new() -> Result<Self, Box<dyn Error>> {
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
            Kind::Document => self.root.path().join("documents/orbital-format.json"),
            Kind::Draft => self.root.path().join("drafts/orbital-format.json"),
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
    fn read(&self, kind: Kind) -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::from_slice(&fs::read(self.path(kind))?)?)
    }

    /// Writes `value` as the stored file of `kind`, then checks that reading refuses it with
    /// `needle` in the message, and that the refused file keeps the bytes it was given.
    fn assert_refused(&self, name: &str, kind: Kind, value: &Value, needle: &str) -> TestResult {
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
        assert!(
            message.contains(needle),
            "{name}: expected {needle:?} in the refusal {message:?}"
        );
        assert_eq!(
            fs::read(path)?,
            bytes,
            "{name}: refusing must not rewrite the stored file"
        );
        Ok(())
    }
}

/// The current orbital `serial`, or `None` when no current object has that serial.
fn orbital_of(document: &Document, serial: u32) -> Result<Option<Orbital>, Box<dyn Error>> {
    match document.object(object(serial)?) {
        Some(SceneObject::Orbital(orbital)) => Ok(Some(orbital.clone())),
        None => Ok(None),
        Some(_) => Err(format!("object {serial} is not a current orbital").into()),
    }
}

#[test]
fn v36_round_trips_orbitals_in_current_state_and_history() -> TestResult {
    let store = Store::new()?;
    let document = orbitals_document()?;
    store.save_with_draft(&document)?;
    for kind in KINDS {
        assert_orbital_states(&format!("{kind:?}"), &store.read(kind)?)?;
    }

    let mut loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the saved document is missing")?;
    assert_eq!(
        loaded, document,
        "saved orbitals must load with the same history"
    );
    let dz2_plus = orbital(
        OrbitalKind::Dz2Plus,
        80.,
        0.,
        20.,
        90.,
        OrbitalFill::Open,
        Some("#00FF00"),
    )?;
    let lobe_red = orbital(
        OrbitalKind::Lobe,
        0.,
        0.,
        20.,
        30.,
        OrbitalFill::Open,
        Some("#FF0000"),
    )?;
    let lobe_blue = orbital(
        OrbitalKind::Lobe,
        0.,
        0.,
        40.,
        45.,
        OrbitalFill::Filled,
        Some("#0000FF"),
    )?;
    loaded.redo()?;
    assert_eq!(
        orbital_of(&loaded, DZ2_PLUS_SERIAL)?,
        Some(dz2_plus),
        "redo must add the dz2 plus back"
    );
    loaded.undo()?;
    assert_eq!(
        orbital_of(&loaded, DZ2_PLUS_SERIAL)?,
        None,
        "undo must remove the dz2 plus again"
    );
    loaded.undo()?;
    assert_eq!(
        orbital_of(&loaded, LOBE_SERIAL)?,
        Some(lobe_red),
        "undo must restore the lobe's size, angle, fill and colour from before its change"
    );
    loaded.redo()?;
    assert_eq!(
        orbital_of(&loaded, LOBE_SERIAL)?,
        Some(lobe_blue),
        "redo must reapply the lobe's change"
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
fn v36_refuses_invalid_stored_orbitals_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&orbitals_document()?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for invalid in invalid_orbitals() {
            for place in PLACES {
                let pointer = pointer_of(&stored, place, "orbital")?;
                let mut value = stored.clone();
                replace_state(&mut value, &pointer, invalid.state.clone())?;
                store.assert_refused(
                    &format!("{kind:?} {} at {pointer}", invalid.name),
                    kind,
                    &value,
                    invalid.needle,
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn earlier_versions_forbid_orbitals_anywhere() -> TestResult {
    for version in [35, 34] {
        let store = Store::new()?;
        store.save_with_draft(&graphics_document()?)?;
        for kind in KINDS {
            let base = downgraded(store.read(kind)?, version);
            for place in PLACES {
                let pointer = pointer_of(&base, place, "graphic")?;
                let mut value = base.clone();
                replace_state(&mut value, &pointer, lobe_red_stored())?;
                store.assert_refused(
                    &format!("version {version} {kind:?} with an orbital at {pointer}"),
                    kind,
                    &value,
                    FORBIDDEN_ORBITAL,
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn v35_reads_and_is_archived_before_the_first_v37_save() -> TestResult {
    let store = Store::new()?;
    let document = graphics_document()?;
    store.repo.save(&document, None)?;
    let original = serde_json::to_vec(&downgraded(store.read(Kind::Document)?, 35))?;
    fs::write(store.path(Kind::Document), &original)?;

    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the version 35 document is missing")?;
    assert_eq!(loaded, document, "a version 35 file must read unchanged");
    assert_eq!(
        fs::read(store.path(Kind::Document))?,
        original,
        "reading must not rewrite the version 35 file"
    );

    store.repo.save(&loaded, Some(loaded.revision()))?;
    let archived = store.repo.migrated_path(&store.id, 35);
    assert!(
        archived.is_file(),
        "the version 35 bytes must be archived before the first version 37 write, at {}",
        archived.display()
    );
    assert_eq!(
        fs::read(archived)?,
        original,
        "the archived copy must equal the original version 35 bytes"
    );
    assert_eq!(
        store.read(Kind::Document)?["format_version"],
        37,
        "the first save after reading must write version 37"
    );

    store.repo.write_draft(&draft_of(&loaded))?;
    store.repo.release_draft(&store.id);
    let draft_original = serde_json::to_vec(&downgraded(store.read(Kind::Draft)?, 35))?;
    fs::write(store.path(Kind::Draft), &draft_original)?;
    assert_eq!(
        store.repo.claim_draft(&store.id)?,
        Some(Ok(draft_of(&loaded))),
        "the version 35 draft must claim unchanged"
    );
    store.repo.prepare_draft_for_recovery(
        &store.id,
        DraftRecoveryTarget::Original {
            base_revision: loaded.revision(),
        },
    )?;
    assert_eq!(
        fs::read(store.repo.migrated_draft_path(&store.id, 35))?,
        draft_original,
        "the version 35 draft bytes must be archived before recovery"
    );
    store.repo.release_draft(&store.id);
    Ok(())
}

#[test]
fn version_38_is_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&orbitals_document()?)?;
    for kind in KINDS {
        let mut value = store.read(kind)?;
        value["format_version"] = json!(38);
        store.assert_refused(
            &format!("{kind:?} as version 38"),
            kind,
            &value,
            "version 38",
        )?;
    }
    Ok(())
}

#[test]
fn history_cannot_change_an_orbitals_kind() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&orbitals_document()?)?;
    for kind in KINDS {
        let mut value = store.read(kind)?;
        // The lobe is added as a dxy and the update changes it back to a lobe, so each state
        // replays from the one before it. Only the update changes the orbital kind.
        set_orbital_kind(&mut value, "/history/undo/0/objects/0/after", "dxy")?;
        set_orbital_kind(&mut value, "/history/undo/3/objects/0/before", "dxy")?;
        store.assert_refused(
            &format!("{kind:?} with a kind change in history"),
            kind,
            &value,
            KIND_CHANGE_REFUSAL,
        )?;
    }
    Ok(())
}

#[test]
fn orbital_reservation_covers_the_encoding() -> TestResult {
    let empty = empty_document()?;
    let worst = with_orbitals(&empty, &[(WORST_SERIAL, worst_orbital()?)])?;
    let store = Store::new()?;
    store.repo.save(&worst, None)?;
    let stored = store.read(Kind::Document)?;
    let id = object(WORST_SERIAL)?.to_string();
    let entry = object_entry(&stored, &id).ok_or("the worst-case orbital is not stored")?;
    let measured = serde_json::to_vec(entry)?.len();
    assert_eq!(
        measured, WORST_ENTRY_BYTES,
        "the worst-case orbital entry must be its longest encoding"
    );
    // One orbital root adds its own reservation and one root id to the weight.
    let reserved = worst
        .persistence_weight()
        .saturating_sub(empty.persistence_weight())
        .saturating_sub(ROOT_ID_RESERVE);
    assert!(
        reserved >= measured,
        "an orbital reserves {reserved} bytes, under its {measured}-byte encoding"
    );
    assert_eq!(
        reserved % 32,
        0,
        "the orbital reservation must be a multiple of 32 bytes, got {reserved}"
    );
    Ok(())
}

#[test]
fn worst_case_orbital_file_fits_the_persistence_weight() -> TestResult {
    let mut orbitals = Vec::new();
    for offset in 0..WORST_ORBITALS {
        orbitals.push((WORST_SERIAL + offset, worst_orbital()?));
    }
    let document = with_orbitals(&empty_document()?, &orbitals)?;
    let store = Store::new()?;
    store.repo.save(&document, None)?;
    let bytes = fs::read(store.path(Kind::Document))?;
    let reserved = document.persistence_weight();
    assert!(
        bytes.len() <= reserved,
        "{WORST_ORBITALS} worst-case orbitals write {} bytes, over the reservation {reserved}",
        bytes.len()
    );
    Ok(())
}
