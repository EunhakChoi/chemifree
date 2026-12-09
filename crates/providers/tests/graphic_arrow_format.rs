//! Native version 33 graphic arrows. Every graphic state of a document or draft, the current
//! objects and both sides of each undo and redo entry, holds the `arrow` key as `null` or an
//! object. Versions 1 to 32 forbid the key, even as `null` and even in history. A version 32 file
//! loads with no arrows, and its original bytes are archived before the first current write.
//! Version 37 is refused untouched, and so is every stored arrow that the file format or the
//! domain refuses.
use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{Command, Document, DocumentId, ObjectId, Point};
use chemifree_domain::scene::arrow::{Head, Variant};
use chemifree_domain::scene::{ArrowStyle, DeleteMode, Graphic, GraphicShape, SceneObject};
use chemifree_providers::FileDocumentRepository;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn Error>>;

const PAGE_SETUP: &str = "page_setup";
/// Graphic states of [`arrow_document`]: three current graphics, then the graphic sides of its
/// history, seven in undo and two in redo.
const ARROW_STATES: usize = 12;
/// Graphic states of [`history_document`]: two current graphics, then four graphic sides of its
/// history, which are the adds of the arrow graphic, the spline and the line, and the spline
/// before its delete.
const HISTORY_STATES: usize = 6;
/// The refusal of a graphic state without the `arrow` key in version 33.
const MISSING_ARROW: &str = "Graphic arrow is required";
/// The refusal of the key in versions 1 to 32.
const FORBIDDEN_ARROW: &str = "forbidden in v1–32";
/// The domain refusal of an arrow on a shape that may not hold one, or of a fixed variant with a
/// head.
const ARROW_REFUSAL: &str = "An arrow appearance belongs only to an arrow or spline graphic";
/// The serial of the arrow graphic. Serial 1 is the molecule instance that every new document
/// holds, so the first graphic that a document adds is serial 2.
const ARROW: u32 = 2;
/// The serial of the spline graphic, the second graphic that the document adds.
const SPLINE: u32 = 3;
/// The arrow graphic as it is added.
const FULL_END: ArrowStyle = ArrowStyle {
    start: Head::None,
    end: Head::Full,
    variant: Variant::Single,
};
/// The arrow graphic after its change.
const RESONANCE: ArrowStyle = ArrowStyle {
    start: Head::None,
    end: Head::None,
    variant: Variant::Resonance,
};
/// The spline after its heads are set.
const OPEN_HALF: ArrowStyle = ArrowStyle {
    start: Head::Open,
    end: Head::HalfLeft,
    variant: Variant::Single,
};

/// Which stored file a case reads or writes: the document file or the recovery draft.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Document,
    Draft,
}

const KINDS: [Kind; 2] = [Kind::Document, Kind::Draft];

/// A graphic state that a case edits, by its place in the stored file.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// The first current object that is a graphic.
    Current,
    /// The before side of the change that set the arrow graphic's arrow to the resonance arrow.
    UndoBefore,
    /// The after side of the change that added the arrow graphic.
    UndoAfter,
    /// The after side of the redo entry, which clears the spline's arrow.
    RedoAfter,
    /// The after side of the change that added the spline in [`history_document`], which the
    /// later delete removed from the document.
    HistoryOnly,
}

const PLACES: [Place; 4] = [
    Place::Current,
    Place::UndoBefore,
    Place::UndoAfter,
    Place::RedoAfter,
];

/// A stored arrow that version 33 refuses, written onto the current graphic of `shape`.
struct InvalidArrow {
    name: &'static str,
    shape: &'static str,
    arrow: Value,
    needle: &'static str,
}

fn document_id() -> Result<DocumentId, Box<dyn Error>> {
    DocumentId::parse("graphic-arrow")
        .ok_or_else(|| "graphic-arrow is not a document identifier".into())
}

fn object(serial: u32) -> Result<ObjectId, Box<dyn Error>> {
    ObjectId::from_serial(serial)
        .ok_or_else(|| format!("{serial} is not an object identifier").into())
}

fn point(x: f64, y: f64) -> Result<Point, Box<dyn Error>> {
    Ok(Point::new(x, y)?)
}

/// The command that adds the arrow graphic, a two-point arrow with a full end head.
fn add_arrow() -> Result<Command, Box<dyn Error>> {
    Ok(Command::AddGraphic {
        graphic: Graphic {
            line_width_pt: None,
            arrow: Some(FULL_END),
            style: None,
            shape: GraphicShape::Arrow,
            points: vec![point(0., 0.)?, point(40., 0.)?],
        },
        parent: None,
        index: None,
    })
}

/// The command that adds the spline, with `arrow` as its appearance.
fn add_spline(arrow: Option<ArrowStyle>) -> Result<Command, Box<dyn Error>> {
    Ok(Command::AddSpline {
        points: [
            point(0., 60.)?,
            point(10., 80.)?,
            point(30., 80.)?,
            point(40., 60.)?,
        ],
        line_width_pt: None,
        arrow,
        style: None,
        parent: None,
        index: None,
    })
}

/// The command that adds a plain line, which holds no arrow.
fn add_line() -> Result<Command, Box<dyn Error>> {
    Ok(Command::AddGraphic {
        graphic: Graphic {
            line_width_pt: None,
            arrow: None,
            style: None,
            shape: GraphicShape::Line,
            points: vec![point(0., 100.)?, point(40., 100.)?],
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

/// Five transactions and one undo. The arrow graphic is added with a full end head, then changed
/// to the resonance arrow. The spline is added with no arrow, given the open and half-left heads,
/// then cleared. A plain line follows. The clear is undone, so the current arrows are the
/// resonance arrow, the spline's heads and none, and the redo entry clears the spline again.
fn arrow_document() -> Result<Document, Box<dyn Error>> {
    let mut document = document_with(
        "Arrows",
        vec![
            add_arrow()?,
            add_spline(None)?,
            add_line()?,
            Command::SetGraphicArrow {
                object: object(ARROW)?,
                arrow: Some(RESONANCE),
            },
            Command::SetGraphicArrow {
                object: object(SPLINE)?,
                arrow: Some(OPEN_HALF),
            },
            Command::SetGraphicArrow {
                object: object(SPLINE)?,
                arrow: None,
            },
        ],
    )?;
    document.undo()?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (5, 1),
        "five transactions are undoable, and the last one is redoable"
    );
    Ok(document)
}

/// Four transactions and no arrow edit: the arrow graphic is added, then the spline with its
/// heads, then a plain line, then the spline is deleted. An arrow edit would be a no-op change
/// once a version 32 file drops the arrow keys, and the domain refuses no-op history, so the
/// version 32 and version 31 cases need a history without one.
fn history_document() -> Result<Document, Box<dyn Error>> {
    let document = document_with(
        "History",
        vec![
            add_arrow()?,
            add_spline(Some(OPEN_HALF))?,
            add_line()?,
            Command::DeleteObjects {
                objects: vec![object(SPLINE)?],
                mode: DeleteMode::Subtree,
            },
        ],
    )?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (4, 0),
        "four transactions are undoable"
    );
    Ok(document)
}

fn draft_of(document: &Document) -> Draft {
    Draft {
        document: document.clone(),
        base_revision: document.revision(),
        saved_at_ms: 42,
    }
}

/// [`FULL_END`] in its stored form.
fn stored_full_end() -> Value {
    json!({"start": "none", "end": "full", "variant": "single"})
}

/// [`RESONANCE`] in its stored form.
fn stored_resonance() -> Value {
    json!({"start": "none", "end": "none", "variant": "resonance"})
}

/// [`OPEN_HALF`] in its stored form.
fn stored_open_half() -> Value {
    json!({"start": "open", "end": "half_left", "variant": "single"})
}

/// The stored arrow invalid for each graphic shape, each refused by version 33 on its own.
fn invalid_arrows() -> Vec<InvalidArrow> {
    vec![
        InvalidArrow {
            name: "line with no heads",
            shape: "line",
            arrow: json!({"start": "none", "end": "none", "variant": "single"}),
            needle: ARROW_REFUSAL,
        },
        InvalidArrow {
            name: "line with an end head",
            shape: "line",
            arrow: json!({"start": "none", "end": "full", "variant": "single"}),
            needle: ARROW_REFUSAL,
        },
        InvalidArrow {
            name: "line with a start head",
            shape: "line",
            arrow: json!({"start": "full", "end": "none", "variant": "single"}),
            needle: ARROW_REFUSAL,
        },
        InvalidArrow {
            name: "line with two full heads",
            shape: "line",
            arrow: json!({"start": "full", "end": "full", "variant": "single"}),
            needle: ARROW_REFUSAL,
        },
        InvalidArrow {
            name: "spline equilibrium",
            shape: "spline",
            arrow: json!({"start": "none", "end": "none", "variant": "equilibrium"}),
            needle: ARROW_REFUSAL,
        },
        InvalidArrow {
            name: "equilibrium with a start head",
            shape: "arrow",
            arrow: json!({"start": "full", "end": "none", "variant": "equilibrium"}),
            needle: ARROW_REFUSAL,
        },
        InvalidArrow {
            name: "unknown head",
            shape: "arrow",
            arrow: json!({"start": "double", "end": "none", "variant": "single"}),
            needle: "unknown variant `double`",
        },
        InvalidArrow {
            name: "extra role field",
            shape: "arrow",
            arrow: json!({"start": "none", "end": "full", "variant": "single", "role": "reaction"}),
            needle: "unknown field `role`",
        },
    ]
}

/// The arrow of the current graphic object `serial`.
fn arrow_of(document: &Document, serial: u32) -> Result<Option<ArrowStyle>, Box<dyn Error>> {
    match document.object(object(serial)?) {
        Some(SceneObject::Graphic(graphic)) => Ok(graphic.arrow),
        _ => Err(format!("object {serial} is not a current graphic").into()),
    }
}

/// The arrows of the arrow graphic and the spline in the current state.
fn arrows(document: &Document) -> Result<(Option<ArrowStyle>, Option<ArrowStyle>), Box<dyn Error>> {
    Ok((arrow_of(document, ARROW)?, arrow_of(document, SPLINE)?))
}

/// The JSON pointer of every graphic state in a stored file, at any depth: the current objects
/// and both sides of every history entry.
fn graphic_pointers(value: &Value) -> Vec<String> {
    fn collect(value: &Value, pointer: &str, found: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                if map.get("kind").and_then(Value::as_str) == Some("graphic") {
                    found.push(pointer.to_owned());
                }
                for (key, child) in map {
                    collect(child, &format!("{pointer}/{key}"), found);
                }
            }
            Value::Array(values) => {
                for (index, child) in values.iter().enumerate() {
                    collect(child, &format!("{pointer}/{index}"), found);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    collect(value, "", &mut found);
    found
}

/// The stored state at `pointer`, which must exist.
fn state_at<'a>(value: &'a Value, pointer: &str) -> Result<&'a Value, String> {
    value
        .pointer(pointer)
        .ok_or_else(|| format!("no stored state at {pointer}"))
}

/// The graphic state at `pointer`, for editing. The pointer must name a graphic.
fn graphic_mut<'a>(
    value: &'a mut Value,
    pointer: &str,
) -> Result<&'a mut Map<String, Value>, String> {
    value
        .pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .filter(|state| state.get("kind").and_then(Value::as_str) == Some("graphic"))
        .ok_or_else(|| format!("no graphic state at {pointer}"))
}

/// The JSON pointer of the graphic state that `place` names in a stored file.
fn pointer_of(value: &Value, place: Place) -> Result<String, Box<dyn Error>> {
    let pointer = match place {
        Place::Current => graphic_pointers(value)
            .into_iter()
            .find(|pointer| pointer.starts_with("/document/"))
            .ok_or("the document has no current graphic")?,
        Place::UndoBefore => "/history/undo/3/objects/0/before".to_owned(),
        Place::UndoAfter => "/history/undo/0/objects/0/after".to_owned(),
        Place::RedoAfter => "/history/redo/0/objects/0/after".to_owned(),
        Place::HistoryOnly => "/history/undo/1/objects/0/after".to_owned(),
    };
    Ok(pointer)
}

/// The JSON pointer of the current graphic whose stored shape is `shape`.
fn current_graphic(value: &Value, shape: &str) -> Result<String, Box<dyn Error>> {
    graphic_pointers(value)
        .into_iter()
        .filter(|pointer| pointer.starts_with("/document/"))
        .find(|pointer| state_at(value, pointer).is_ok_and(|state| state["shape"] == shape))
        .ok_or_else(|| format!("the current document has no {shape} graphic").into())
}

/// Calls `visit` on every JSON object, at any depth.
fn for_each_object(value: &mut Value, visit: &mut impl FnMut(&mut Map<String, Value>)) {
    match value {
        Value::Object(map) => {
            visit(map);
            for child in map.values_mut() {
                for_each_object(child, visit);
            }
        }
        Value::Array(values) => {
            for child in values {
                for_each_object(child, visit);
            }
        }
        _ => {}
    }
}

/// Removes `key` from every object, at any depth.
fn strip_key(value: &mut Value, key: &str) {
    for_each_object(value, &mut |map| {
        map.remove(key);
    });
}

/// Removes the `arrow` key from every graphic state, at any depth. Versions below 33 forbid it.
fn strip_arrow(value: &mut Value) {
    for_each_object(value, &mut |map| {
        if map.get("kind").and_then(Value::as_str) == Some("graphic") {
            map.remove("arrow");
        }
    });
}

/// Removes the `style` key from every graphic state, at any depth. Versions below 34 forbid it.
fn strip_style(value: &mut Value) {
    for_each_object(value, &mut |map| {
        if map.get("kind").and_then(Value::as_str) == Some("graphic") {
            map.remove("style");
        }
    });
}

/// Panics when a file of version 1 to 34 holds a symbol, or a file of version 1 to 35 holds an
/// orbital, because the downgrade helpers cannot strip one.
fn assert_no_symbols(value: &Value) {
    match value {
        Value::Object(map) => {
            assert!(
                map.get("kind").and_then(Value::as_str) != Some("symbol"),
                "a v1–34 file cannot hold a symbol; this helper does not strip one"
            );
            assert!(
                map.get("kind").and_then(Value::as_str) != Some("orbital"),
                "a v1–35 file cannot hold an orbital; this helper does not strip one"
            );
            for child in map.values() {
                assert_no_symbols(child);
            }
        }
        Value::Array(values) => {
            for child in values {
                assert_no_symbols(child);
            }
        }
        _ => {}
    }
}

/// Rewrites a current (version 36) file as `version`, which forbids every arrow and style key.
/// Version 31 also loses the page setup key, which version 32 introduced.
fn downgraded(mut value: Value, version: u64) -> Value {
    assert_no_symbols(&value);
    if version < 32 {
        strip_key(&mut value, PAGE_SETUP);
    }
    strip_style(&mut value);
    strip_arrow(&mut value);
    value["format_version"] = json!(version);
    value
}

/// A version 36 file, with an `arrow` key on every one of its `expected` graphic states, current
/// and history.
fn assert_arrow_keys(label: &str, value: &Value, expected: usize) -> TestResult {
    assert_eq!(
        value["format_version"], 36,
        "{label}: the file must be version 36"
    );
    let pointers = graphic_pointers(value);
    assert_eq!(
        pointers.len(),
        expected,
        "{label}: the graphic states, current and history"
    );
    for pointer in &pointers {
        let state = state_at(value, pointer)?;
        assert!(
            state.get("arrow").is_some(),
            "{label}: {pointer} must hold an arrow key, null or an object"
        );
    }
    Ok(())
}

/// The arrows of the three current graphics, in any order. The molecule instance has no arrow and
/// is not counted.
fn assert_current_arrows(label: &str, value: &Value) -> TestResult {
    let objects = value["document"]["objects"]
        .as_array()
        .ok_or_else(|| format!("{label}: the document has no object list"))?;
    let arrows: Vec<Value> = objects
        .iter()
        .filter(|object| object["state"]["kind"] == "graphic")
        .map(|object| object["state"]["arrow"].clone())
        .collect();
    assert_eq!(
        arrows.len(),
        3,
        "{label}: the document holds three graphics"
    );
    for expected in [stored_resonance(), stored_open_half(), Value::Null] {
        assert!(
            arrows.contains(&expected),
            "{label}: a current graphic must hold the arrow {expected}"
        );
    }
    Ok(())
}

/// The arrow of each history side that [`arrow_document`] changes, at the position it has in the
/// stored history: the add of the arrow graphic, its change, the first heads of the spline, and
/// the clear of those heads that is undone.
fn assert_history_arrows(label: &str, value: &Value) -> TestResult {
    let sides = [
        ("/history/undo/0/objects/0/after", stored_full_end()),
        ("/history/undo/3/objects/0/before", stored_full_end()),
        ("/history/undo/3/objects/0/after", stored_resonance()),
        ("/history/undo/4/objects/0/before", Value::Null),
        ("/history/undo/4/objects/0/after", stored_open_half()),
        ("/history/redo/0/objects/0/before", stored_open_half()),
        ("/history/redo/0/objects/0/after", Value::Null),
    ];
    for (pointer, arrow) in sides {
        let state = state_at(value, pointer)?;
        assert_eq!(
            state["kind"], "graphic",
            "{label}: {pointer} must be a graphic state"
        );
        assert_eq!(
            state["arrow"], arrow,
            "{label}: {pointer} must hold the arrow of its change"
        );
    }
    Ok(())
}

/// Every graphic state of a stored file holds `null` as its arrow.
fn assert_arrows_null(label: &str, value: &Value) -> TestResult {
    for pointer in graphic_pointers(value) {
        let state = state_at(value, &pointer)?;
        assert_eq!(
            state["arrow"],
            Value::Null,
            "{label}: {pointer} must have no arrow"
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
            Kind::Document => self.root.path().join("documents/graphic-arrow.json"),
            Kind::Draft => self.root.path().join("drafts/graphic-arrow.json"),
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

#[test]
fn v33_writes_arrow_on_every_graphic_state() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&arrow_document()?)?;
    for kind in KINDS {
        let label = format!("{kind:?}");
        let raw = store.read(kind)?;
        assert_arrow_keys(&label, &raw, ARROW_STATES)?;
        assert_current_arrows(&label, &raw)?;
        assert_history_arrows(&label, &raw)?;
    }
    Ok(())
}

#[test]
fn saved_arrows_round_trip_and_replay() -> TestResult {
    let store = Store::new()?;
    let document = arrow_document()?;
    store.save_with_draft(&document)?;
    let mut loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the saved document is missing")?;
    assert_eq!(
        loaded, document,
        "saved arrows must load with the same history"
    );
    assert_eq!(
        arrows(&loaded)?,
        (Some(RESONANCE), Some(OPEN_HALF)),
        "the saved current arrows"
    );

    loaded.undo()?;
    assert_eq!(
        arrows(&loaded)?,
        (Some(RESONANCE), None),
        "undo must restore the spline's arrow from before its heads were set"
    );
    loaded.undo()?;
    assert_eq!(
        arrows(&loaded)?,
        (Some(FULL_END), None),
        "undo must restore the arrow graphic's arrow from before the resonance change"
    );
    loaded.redo()?;
    assert_eq!(
        arrows(&loaded)?,
        (Some(RESONANCE), None),
        "redo must reapply the resonance change"
    );
    loaded.redo()?;
    assert_eq!(
        arrows(&loaded)?,
        (Some(RESONANCE), Some(OPEN_HALF)),
        "redo must reapply the spline's heads"
    );
    loaded.redo()?;
    assert_eq!(
        arrows(&loaded)?,
        (Some(RESONANCE), None),
        "redo must clear the spline's arrow again"
    );
    loaded.undo()?;
    assert_eq!(
        arrows(&loaded)?,
        (Some(RESONANCE), Some(OPEN_HALF)),
        "undo must restore the spline's arrow"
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
fn missing_arrow_key_is_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&arrow_document()?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for place in PLACES {
            let pointer = pointer_of(&stored, place)?;
            let mut value = stored.clone();
            let removed = graphic_mut(&mut value, &pointer)?.remove("arrow");
            assert!(
                removed.is_some(),
                "{pointer} must hold an arrow key before the case removes it"
            );
            store.assert_refused(
                &format!("{kind:?} without arrow at {pointer}"),
                kind,
                &value,
                MISSING_ARROW,
            )?;
        }
    }
    Ok(())
}

#[test]
fn earlier_versions_forbid_the_arrow_key() -> TestResult {
    for version in [32, 31] {
        let store = Store::new()?;
        store.save_with_draft(&history_document()?)?;
        for kind in KINDS {
            let base = downgraded(store.read(kind)?, version);
            // The history-only state first, then the current graphic.
            for place in [Place::HistoryOnly, Place::Current] {
                let pointer = pointer_of(&base, place)?;
                let mut value = base.clone();
                let previous =
                    graphic_mut(&mut value, &pointer)?.insert("arrow".to_owned(), Value::Null);
                assert!(
                    previous.is_none(),
                    "{pointer} must have no arrow key in version {version} before the case adds one"
                );
                store.assert_refused(
                    &format!("version {version} {kind:?} with arrow null at {pointer}"),
                    kind,
                    &value,
                    FORBIDDEN_ARROW,
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn v32_reads_with_null_arrows_and_is_archived() -> TestResult {
    let store = Store::new()?;
    store.repo.save(&history_document()?, None)?;
    let original = serde_json::to_vec_pretty(&downgraded(store.read(Kind::Document)?, 32))?;
    fs::write(store.path(Kind::Document), &original)?;

    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the version 32 document is missing")?;
    assert_eq!(
        arrow_of(&loaded, ARROW)?,
        None,
        "a version 32 graphic has no arrow"
    );
    assert_eq!(
        (loaded.undo_depth(), loaded.redo_depth()),
        (4, 0),
        "a version 32 document keeps its history"
    );
    assert_eq!(
        fs::read(store.path(Kind::Document))?,
        original,
        "reading must not rewrite the version 32 file"
    );

    store.repo.save(&loaded, Some(loaded.revision()))?;
    let archived = store.repo.migrated_path(&store.id, 32);
    assert!(
        archived.is_file(),
        "the version 32 bytes must be archived before the first current (version 36) write, at {}",
        archived.display()
    );
    assert_eq!(
        fs::read(archived)?,
        original,
        "the archived copy must equal the original version 32 bytes"
    );
    let migrated = store.read(Kind::Document)?;
    assert_arrow_keys("migrated document", &migrated, HISTORY_STATES)?;
    assert_arrows_null("migrated document", &migrated)?;

    store.repo.write_draft(&draft_of(&loaded))?;
    store.repo.release_draft(&store.id);
    let draft_original = serde_json::to_vec_pretty(&downgraded(store.read(Kind::Draft)?, 32))?;
    fs::write(store.path(Kind::Draft), &draft_original)?;
    assert_eq!(
        store.repo.claim_draft(&store.id)?,
        Some(Ok(draft_of(&loaded))),
        "the version 32 draft must claim with no arrows"
    );
    store.repo.prepare_draft_for_recovery(
        &store.id,
        DraftRecoveryTarget::Original {
            base_revision: loaded.revision(),
        },
    )?;
    assert_eq!(
        fs::read(store.repo.migrated_draft_path(&store.id, 32))?,
        draft_original,
        "the version 32 draft bytes must be archived before recovery"
    );
    store.repo.release_draft(&store.id);
    Ok(())
}

#[test]
fn v37_is_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&arrow_document()?)?;
    for kind in KINDS {
        let mut value = store.read(kind)?;
        value["format_version"] = json!(37);
        store.assert_refused(
            &format!("{kind:?} as version 37"),
            kind,
            &value,
            "version 37",
        )?;
    }
    Ok(())
}

#[test]
fn invalid_stored_arrows_are_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&arrow_document()?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for invalid in invalid_arrows() {
            let pointer = current_graphic(&stored, invalid.shape)?;
            let mut value = stored.clone();
            graphic_mut(&mut value, &pointer)?.insert("arrow".to_owned(), invalid.arrow);
            store.assert_refused(
                &format!("{kind:?} {} at {pointer}", invalid.name),
                kind,
                &value,
                invalid.needle,
            )?;
        }
    }
    Ok(())
}
