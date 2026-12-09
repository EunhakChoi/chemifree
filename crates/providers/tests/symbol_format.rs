//! Native version 35 scientific symbols. Every symbol state of a document or draft, the current
//! objects and both sides of each undo and redo entry, holds exactly the keys `kind`, `symbol`,
//! `position`, `angle_deg` and `color`, and no history entry changes a symbol's glyph. Versions 1
//! to 34 forbid symbol objects anywhere, including history, and version 38 is refused untouched.
//! A version 34 file without symbols reads unchanged, and its original bytes are archived before
//! the first version 37 write. One symbol's persistence reservation covers its longest encoding,
//! and a worst-case file fits its reservation.
use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{Command, Document, DocumentId, DocumentParts, ObjectId, Point};
use chemifree_domain::scene::{
    DeleteMode, Graphic, GraphicDash, GraphicShape, GraphicStyle, SceneObject, Symbol, SymbolKind,
};
use chemifree_providers::FileDocumentRepository;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn Error>>;

/// The serial of the plus that [`symbols_document`] adds first. Serial 1 is the molecule instance
/// that every new document holds.
const PLUS_SERIAL: u32 = 2;
/// The serial of the minus that [`symbols_document`] adds and later deletes.
const MINUS_SERIAL: u32 = 3;
/// The serial of the circled plus that [`symbols_document`] adds and then undoes.
const CIRCLED_PLUS_SERIAL: u32 = 4;
/// The serial of the rectangle that [`graphics_document`] adds first.
const RECTANGLE_SERIAL: u32 = 2;
/// The serial of the ellipse that [`graphics_document`] adds and later deletes.
const ELLIPSE_SERIAL: u32 = 3;
/// Symbol states of [`symbols_document`]: the current plus, then its six symbol sides in history.
const SYMBOL_STATES: usize = 7;
/// The serial of the worst-case symbol. It has ten digits, so its stored id `s1000000000` is as
/// long as any id a serial can store.
const WORST_SERIAL: u32 = 1_000_000_000;
/// Worst-case symbols in the file test.
const WORST_SYMBOLS: u32 = 100;
/// The stored entry of the worst-case symbol: its ten-digit id, and a state with the longest glyph
/// name, a canonical colour and the longest stored lexemes.
const WORST_ENTRY_BYTES: usize = 196;
/// `persistence_weight` charges 16 bytes for each root id, on top of an object's own reservation.
const ROOT_ID_RESERVE: usize = 16;
/// Coordinates with the longest stored lexemes: 17 significant digits and a three-digit exponent,
/// 24 bytes with the sign.
const WORST_X: &str = "-1.2345678901234567e-100";
const WORST_Y: &str = "-2.2345678901234567e-100";
/// The longest stored angle. An angle is never negative, so this lexeme is 23 bytes.
const WORST_ANGLE: &str = "1.2345678901234567e-100";
/// The refusal of an angle or colour that the domain does not store as written.
const SYMBOL_REFUSAL: &str = "A symbol's angle_deg must be finite, stored in [0, 360) with no negative zero, and its color null or canonical opaque #RRGGBB with uppercase hex digits.";
/// The refusal of a version 35 symbol state without its `color` key.
const MISSING_COLOR: &str = "Symbol color is required as null or a string in v35–37.";
/// The refusal of a symbol object in versions 1 to 34, including history.
const FORBIDDEN_SYMBOL: &str = "Symbol objects are forbidden in v1–34, including history.";
/// The refusal of a history entry that changes an object's kind, which a glyph change does.
const KIND_CHANGE_REFUSAL: &str = "changes an object's kind";

/// Which stored file a case reads or writes: the document file or the recovery draft.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Document,
    Draft,
}

const KINDS: [Kind; 2] = [Kind::Document, Kind::Draft];

/// A stored state that a case edits, by its place in the file. [`symbols_document`] and
/// [`graphics_document`] share one history layout, so one set of pointers names the same places
/// in both.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// The first current object of the kind.
    Current,
    /// The after side of the add of the second object, which the later delete removes.
    HistoryOnly,
    /// The before side of the change of the first object.
    UndoBefore,
    /// The after side of the change of the first object.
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

/// A stored symbol state that version 35 refuses, and the refusal's needle.
struct InvalidSymbol {
    name: &'static str,
    state: Value,
    needle: &'static str,
}

fn document_id() -> Result<DocumentId, Box<dyn Error>> {
    DocumentId::parse("symbol-format")
        .ok_or_else(|| "symbol-format is not a document identifier".into())
}

fn object(serial: u32) -> Result<ObjectId, Box<dyn Error>> {
    ObjectId::from_serial(serial)
        .ok_or_else(|| format!("{serial} is not an object identifier").into())
}

fn point(x: f64, y: f64) -> Result<Point, Box<dyn Error>> {
    Ok(Point::new(x, y)?)
}

/// A symbol of `kind` centred at (`x`, `y`), with `angle_deg` and `color`.
fn symbol(
    kind: SymbolKind,
    x: f64,
    y: f64,
    angle_deg: f64,
    color: Option<&str>,
) -> Result<Symbol, Box<dyn Error>> {
    Ok(Symbol::new(
        kind,
        point(x, y)?,
        angle_deg,
        color.map(str::to_owned),
    )?)
}

/// The command that adds a symbol built by [`symbol`], at the top level.
fn add_symbol(
    kind: SymbolKind,
    x: f64,
    y: f64,
    angle_deg: f64,
    color: Option<&str>,
) -> Result<Command, Box<dyn Error>> {
    Ok(Command::AddSymbol {
        symbol: symbol(kind, x, y, angle_deg, color)?,
        parent: None,
        index: None,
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

/// Four transactions and one undo. A plus is added, then a minus is added and deleted, so the
/// minus survives only in history. The plus takes a new angle and colour. A circled plus is added
/// and then undone, so it is redoable. The current symbol is the plus.
fn symbols_document() -> Result<Document, Box<dyn Error>> {
    let mut document = document_with(
        "Symbols",
        vec![
            add_symbol(SymbolKind::Plus, 0., 0., 30., Some("#FF0000"))?,
            add_symbol(SymbolKind::Minus, 40., 0., 0., None)?,
            Command::DeleteObjects {
                objects: vec![object(MINUS_SERIAL)?],
                mode: DeleteMode::Subtree,
            },
            Command::UpdateSymbol {
                object: object(PLUS_SERIAL)?,
                angle_deg: 45.,
                color: Some("#0000FF".to_owned()),
            },
            add_symbol(SymbolKind::CircledPlus, 80., 0., 90., Some("#00FF00"))?,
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

/// The same history shape as [`symbols_document`], with graphics: a rectangle is added, an ellipse
/// is added and deleted, the rectangle takes a new style, and a line is added and undone. The
/// current object is the rectangle. Versions 1 to 34 forbid symbols, so a case that holds a symbol
/// at one place of this file is refused for that symbol alone.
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

/// The plus of [`symbols_document`] before its change, in its stored form.
fn plus_red_stored() -> Value {
    json!({"kind": "symbol", "symbol": "plus", "position": {"x": 0.0, "y": 0.0}, "angle_deg": 30.0, "color": "#FF0000"})
}

/// The plus after its change, in its stored form.
fn plus_blue_stored() -> Value {
    json!({"kind": "symbol", "symbol": "plus", "position": {"x": 0.0, "y": 0.0}, "angle_deg": 45.0, "color": "#0000FF"})
}

/// The minus of [`symbols_document`], in its stored form.
fn minus_stored() -> Value {
    json!({"kind": "symbol", "symbol": "minus", "position": {"x": 40.0, "y": 0.0}, "angle_deg": 0.0, "color": null})
}

/// The circled plus of [`symbols_document`], in its stored form.
fn circled_plus_stored() -> Value {
    json!({"kind": "symbol", "symbol": "circled_plus", "position": {"x": 80.0, "y": 0.0}, "angle_deg": 90.0, "color": "#00FF00"})
}

/// The symbol with the longest stored encoding: the longest glyph name, a canonical colour, and
/// the longest lexemes for its centre and angle.
fn worst_symbol() -> Result<Symbol, Box<dyn Error>> {
    let position = point(WORST_X.parse()?, WORST_Y.parse()?)?;
    Ok(Symbol::new(
        SymbolKind::CircledMinus,
        position,
        WORST_ANGLE.parse()?,
        Some("#ABCDEF".to_owned()),
    )?)
}

/// `base` with each symbol added as a root under its serial. The object counter moves past the
/// largest serial, so the restored document owns every identifier that it names.
fn with_symbols(base: &Document, symbols: &[(u32, Symbol)]) -> Result<Document, Box<dyn Error>> {
    let mut parts: DocumentParts = base.to_parts();
    for (serial, symbol) in symbols {
        let id = object(*serial)?;
        parts
            .objects
            .push((id, SceneObject::Symbol(symbol.clone())));
        parts.roots.push(id);
    }
    if let Some(largest) = symbols.iter().map(|(serial, _)| *serial).max() {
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

fn invalid_symbols() -> Vec<InvalidSymbol> {
    vec![
        InvalidSymbol {
            name: "missing colour",
            state: without_field(plus_red_stored(), "color"),
            needle: MISSING_COLOR,
        },
        InvalidSymbol {
            name: "lowercase colour",
            state: with_field(plus_red_stored(), "color", json!("#ff0000")),
            needle: SYMBOL_REFUSAL,
        },
        InvalidSymbol {
            name: "angle 360",
            state: with_field(plus_red_stored(), "angle_deg", json!(360.0)),
            needle: SYMBOL_REFUSAL,
        },
        InvalidSymbol {
            name: "negative zero angle",
            state: with_field(plus_red_stored(), "angle_deg", json!(-0.0)),
            needle: SYMBOL_REFUSAL,
        },
        InvalidSymbol {
            name: "unknown glyph",
            state: with_field(plus_red_stored(), "symbol", json!("hexagon")),
            needle: "unknown variant `hexagon`",
        },
        InvalidSymbol {
            name: "extra field",
            state: with_field(plus_red_stored(), "opacity", json!(1)),
            needle: "unknown field `opacity`",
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

/// Changes the glyph of the symbol state at `pointer`, which must be a symbol.
fn set_symbol_glyph(value: &mut Value, pointer: &str, glyph: &str) -> Result<(), String> {
    let state = value
        .pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .filter(|state| state.get("kind").and_then(Value::as_str) == Some("symbol"))
        .ok_or_else(|| format!("no symbol state at {pointer}"))?;
    state.insert("symbol".to_owned(), json!(glyph));
    Ok(())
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

/// Removes the `style` key from every graphic state, at any depth. Versions below 34 forbid it.
fn strip_style(value: &mut Value) {
    for_each_object(value, &mut |map| {
        if map.get("kind").and_then(Value::as_str) == Some("graphic") {
            map.remove("style");
        }
    });
}

/// Panics when a file of version 1 to 35 holds an orbital, because the downgrade helpers cannot
/// strip one.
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

/// Rewrites a version 37 file of [`graphics_document`] as `version`. Version 34 keeps each graphic's
/// style, and versions below 34 forbid it.
fn downgraded(mut value: Value, version: u64) -> Value {
    assert_no_orbitals(&value);
    if version < 34 {
        strip_style(&mut value);
    }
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

/// Every symbol state of a stored version 37 file holds its exact stored form, and the file has
/// [`SYMBOL_STATES`] of them, current and history.
fn assert_symbol_states(label: &str, value: &Value) -> TestResult {
    assert_eq!(
        value["format_version"], 37,
        "{label}: the file must be version 37"
    );
    let pointers = kind_pointers(value, "symbol");
    assert_eq!(
        pointers.len(),
        SYMBOL_STATES,
        "{label}: the symbol states, current and history"
    );
    let current = pointer_of(value, Place::Current, "symbol")?;
    assert_eq!(
        state_at(value, &current)?,
        &plus_blue_stored(),
        "{label}: the current plus must hold its changed angle and colour"
    );
    let history = [
        ("/history/undo/0/objects/0/after", plus_red_stored()),
        ("/history/undo/1/objects/0/after", minus_stored()),
        ("/history/undo/2/objects/0/before", minus_stored()),
        ("/history/undo/3/objects/0/before", plus_red_stored()),
        ("/history/undo/3/objects/0/after", plus_blue_stored()),
        ("/history/redo/0/objects/0/after", circled_plus_stored()),
    ];
    for (pointer, expected) in history {
        assert_eq!(
            state_at(value, pointer)?,
            &expected,
            "{label}: {pointer} must hold its symbol state"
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
            Kind::Document => self.root.path().join("documents/symbol-format.json"),
            Kind::Draft => self.root.path().join("drafts/symbol-format.json"),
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

/// The current symbol `serial`, or `None` when no current object has that serial.
fn symbol_of(document: &Document, serial: u32) -> Result<Option<Symbol>, Box<dyn Error>> {
    match document.object(object(serial)?) {
        Some(SceneObject::Symbol(symbol)) => Ok(Some(symbol.clone())),
        None => Ok(None),
        Some(_) => Err(format!("object {serial} is not a current symbol").into()),
    }
}

#[test]
fn v35_round_trips_symbols_in_current_state_and_history() -> TestResult {
    let store = Store::new()?;
    let document = symbols_document()?;
    store.save_with_draft(&document)?;
    for kind in KINDS {
        assert_symbol_states(&format!("{kind:?}"), &store.read(kind)?)?;
    }

    let mut loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the saved document is missing")?;
    assert_eq!(
        loaded, document,
        "saved symbols must load with the same history"
    );
    let circled_plus = symbol(SymbolKind::CircledPlus, 80., 0., 90., Some("#00FF00"))?;
    let plus_red = symbol(SymbolKind::Plus, 0., 0., 30., Some("#FF0000"))?;
    let plus_blue = symbol(SymbolKind::Plus, 0., 0., 45., Some("#0000FF"))?;
    loaded.redo()?;
    assert_eq!(
        symbol_of(&loaded, CIRCLED_PLUS_SERIAL)?,
        Some(circled_plus),
        "redo must add the circled plus back"
    );
    loaded.undo()?;
    assert_eq!(
        symbol_of(&loaded, CIRCLED_PLUS_SERIAL)?,
        None,
        "undo must remove the circled plus again"
    );
    loaded.undo()?;
    assert_eq!(
        symbol_of(&loaded, PLUS_SERIAL)?,
        Some(plus_red),
        "undo must restore the plus's angle and colour from before its change"
    );
    loaded.redo()?;
    assert_eq!(
        symbol_of(&loaded, PLUS_SERIAL)?,
        Some(plus_blue),
        "redo must reapply the plus's change"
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
fn v35_refuses_invalid_stored_symbols_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&symbols_document()?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for invalid in invalid_symbols() {
            for place in PLACES {
                let pointer = pointer_of(&stored, place, "symbol")?;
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
fn earlier_versions_forbid_symbols_anywhere() -> TestResult {
    for version in [34, 33] {
        let store = Store::new()?;
        store.save_with_draft(&graphics_document()?)?;
        for kind in KINDS {
            let base = downgraded(store.read(kind)?, version);
            for place in PLACES {
                let pointer = pointer_of(&base, place, "graphic")?;
                let mut value = base.clone();
                replace_state(&mut value, &pointer, plus_red_stored())?;
                store.assert_refused(
                    &format!("version {version} {kind:?} with a symbol at {pointer}"),
                    kind,
                    &value,
                    FORBIDDEN_SYMBOL,
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn v34_reads_and_is_archived_before_the_first_v37_save() -> TestResult {
    let store = Store::new()?;
    let document = graphics_document()?;
    store.repo.save(&document, None)?;
    let original = serde_json::to_vec(&downgraded(store.read(Kind::Document)?, 34))?;
    fs::write(store.path(Kind::Document), &original)?;

    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the version 34 document is missing")?;
    assert_eq!(
        loaded, document,
        "a version 34 file without symbols must read unchanged"
    );
    assert_eq!(
        fs::read(store.path(Kind::Document))?,
        original,
        "reading must not rewrite the version 34 file"
    );

    store.repo.save(&loaded, Some(loaded.revision()))?;
    let archived = store.repo.migrated_path(&store.id, 34);
    assert!(
        archived.is_file(),
        "the version 34 bytes must be archived before the first version 37 write, at {}",
        archived.display()
    );
    assert_eq!(
        fs::read(archived)?,
        original,
        "the archived copy must equal the original version 34 bytes"
    );
    assert_eq!(
        store.read(Kind::Document)?["format_version"],
        37,
        "the first save after reading must write version 37"
    );

    store.repo.write_draft(&draft_of(&loaded))?;
    store.repo.release_draft(&store.id);
    let draft_original = serde_json::to_vec(&downgraded(store.read(Kind::Draft)?, 34))?;
    fs::write(store.path(Kind::Draft), &draft_original)?;
    assert_eq!(
        store.repo.claim_draft(&store.id)?,
        Some(Ok(draft_of(&loaded))),
        "the version 34 draft must claim unchanged"
    );
    store.repo.prepare_draft_for_recovery(
        &store.id,
        DraftRecoveryTarget::Original {
            base_revision: loaded.revision(),
        },
    )?;
    assert_eq!(
        fs::read(store.repo.migrated_draft_path(&store.id, 34))?,
        draft_original,
        "the version 34 draft bytes must be archived before recovery"
    );
    store.repo.release_draft(&store.id);
    Ok(())
}

#[test]
fn version_38_is_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&symbols_document()?)?;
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
fn history_cannot_change_a_symbol_glyph() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&symbols_document()?)?;
    for kind in KINDS {
        let mut value = store.read(kind)?;
        // The plus is added as a minus and the update changes it to a plus, so each state
        // replays from the one before it. Only the update changes the glyph.
        set_symbol_glyph(&mut value, "/history/undo/0/objects/0/after", "minus")?;
        set_symbol_glyph(&mut value, "/history/undo/3/objects/0/before", "minus")?;
        store.assert_refused(
            &format!("{kind:?} with a glyph change in history"),
            kind,
            &value,
            KIND_CHANGE_REFUSAL,
        )?;
    }
    Ok(())
}

#[test]
fn symbol_reservation_covers_the_encoding() -> TestResult {
    let empty = empty_document()?;
    let worst = with_symbols(&empty, &[(WORST_SERIAL, worst_symbol()?)])?;
    let store = Store::new()?;
    store.repo.save(&worst, None)?;
    let stored = store.read(Kind::Document)?;
    let id = object(WORST_SERIAL)?.to_string();
    let entry = object_entry(&stored, &id).ok_or("the worst-case symbol is not stored")?;
    let measured = serde_json::to_vec(entry)?.len();
    assert_eq!(
        measured, WORST_ENTRY_BYTES,
        "the worst-case symbol entry must be its longest encoding"
    );
    // One symbol root adds its own reservation and one root id to the weight.
    let reserved = worst
        .persistence_weight()
        .saturating_sub(empty.persistence_weight())
        .saturating_sub(ROOT_ID_RESERVE);
    assert!(
        reserved >= measured,
        "a symbol reserves {reserved} bytes, under its {measured}-byte encoding"
    );
    assert_eq!(
        reserved % 32,
        0,
        "the symbol reservation must be a multiple of 32 bytes, got {reserved}"
    );
    Ok(())
}

#[test]
fn worst_case_symbol_file_fits_the_persistence_weight() -> TestResult {
    let mut symbols = Vec::new();
    for offset in 0..WORST_SYMBOLS {
        symbols.push((WORST_SERIAL + offset, worst_symbol()?));
    }
    let document = with_symbols(&empty_document()?, &symbols)?;
    let store = Store::new()?;
    store.repo.save(&document, None)?;
    let bytes = fs::read(store.path(Kind::Document))?;
    let reserved = document.persistence_weight();
    assert!(
        bytes.len() <= reserved,
        "{WORST_SYMBOLS} worst-case symbols write {} bytes, over the reservation {reserved}",
        bytes.len()
    );
    Ok(())
}
