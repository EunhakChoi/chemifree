//! Native version 34 graphic styles. Every graphic state of a document or draft, the current
//! objects and both sides of each undo and redo entry, holds the `style` key as `null` or as an
//! object with exactly `color`, `dash` and `fill`. Versions 1 to 33 forbid the key, even as `null`
//! and even in history. A version 33 file loads with no styles, and its original bytes are
//! archived before the first version 36 write. Version 37 is refused untouched, and so is every
//! stored style that the file format or the domain refuses. The persistence reservation of a
//! non-null style covers its longest encoding, and a worst-case file fits its reservation.
use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{Command, Document, DocumentId, ObjectId, Point};
use chemifree_domain::scene::arrow::{Head, Variant};
use chemifree_domain::scene::{
    ArrowStyle, DeleteMode, Graphic, GraphicDash, GraphicShape, GraphicStyle, SceneObject,
};
use chemifree_providers::FileDocumentRepository;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn Error>>;

/// The serial of the rectangle, the first graphic that a document adds. Serial 1 is the molecule
/// instance that every new document holds.
const RECTANGLE: u32 = 2;
/// The serial of the spline, the second graphic that a document adds.
const SPLINE: u32 = 3;
/// The serial of the plain line, the third graphic that a document adds.
const LINE: u32 = 4;
/// The serial of the ellipse, the fourth graphic that a document adds.
const ELLIPSE: u32 = 5;
/// Graphic states of [`styles_document`]: three current graphics, then the seven graphic sides of
/// its undo entries and the two of its redo entry.
const STYLE_STATES: usize = 12;
/// Graphic states of [`history_document`]: three current graphics, then the five graphic sides of
/// its undo entries.
const HISTORY_STATES: usize = 8;
/// Graphics in the worst-case document of the persistence test.
const WORST_GRAPHICS: usize = 100;
/// Coordinates whose stored lexemes are 24 bytes: 17 significant digits and a three-digit
/// exponent, the longest that serde_json writes for a finite f64.
const WORST_X: &str = "-1.2345678901234567e-100";
const WORST_Y: &str = "-2.2345678901234567e-100";
/// The 13-byte key that a graphic without a style stores.
const NULL_STYLE_KEY: &str = ",\"style\":null";
/// The longest style key: both colours, and `dashed`, which is as long as `dotted`.
const LONGEST_STYLE_KEY: &str =
    ",\"style\":{\"color\":\"#ABCDEF\",\"dash\":\"dashed\",\"fill\":\"#ABCDEF\"}";
/// The refusal of a graphic state without the `style` key in version 35.
const MISSING_STYLE: &str = "Graphic style is required";
/// The refusal of the key in versions 1 to 33.
const FORBIDDEN_STYLE: &str = "forbidden in v1–33";
/// The domain refusal of a colour or fill that is not canonical, of a fill on a shape that may not
/// hold one, and of an all-default style.
const STYLE_REFUSAL: &str =
    "A graphic style's color and fill must be null or canonical opaque #RRGGBB";

/// Which stored file a case reads or writes: the document file or the recovery draft.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Document,
    Draft,
}

const KINDS: [Kind; 2] = [Kind::Document, Kind::Draft];

/// A graphic state that a case edits, by its place in the stored file. The pointers of the
/// history places name entries of [`styles_document`]; the first two also exist in
/// [`history_document`].
#[derive(Clone, Copy, Debug)]
enum Place {
    /// The first current object that is a graphic.
    Current,
    /// The after side of the add of the ellipse, which the later delete removed from the document.
    HistoryOnly,
    /// The before side of the spline's style change in [`styles_document`].
    UndoBefore,
    /// The after side of the spline's style change in [`styles_document`].
    UndoAfter,
    /// The after side of the redo entry in [`styles_document`], which restyles the rectangle.
    RedoAfter,
}

const PLACES: [Place; 5] = [
    Place::Current,
    Place::HistoryOnly,
    Place::UndoBefore,
    Place::UndoAfter,
    Place::RedoAfter,
];

/// A stored style that version 35 refuses, written onto the current graphic of `shape`.
struct InvalidStyle {
    name: &'static str,
    shape: &'static str,
    style: Value,
    needle: &'static str,
}

fn document_id() -> Result<DocumentId, Box<dyn Error>> {
    DocumentId::parse("graphic-style")
        .ok_or_else(|| "graphic-style is not a document identifier".into())
}

fn object(serial: u32) -> Result<ObjectId, Box<dyn Error>> {
    ObjectId::from_serial(serial)
        .ok_or_else(|| format!("{serial} is not an object identifier").into())
}

fn point(x: f64, y: f64) -> Result<Point, Box<dyn Error>> {
    Ok(Point::new(x, y)?)
}

/// The command that adds a rectangle with `style`, between two opposite corners.
fn add_rectangle(style: Option<GraphicStyle>) -> Result<Command, Box<dyn Error>> {
    Ok(Command::AddGraphic {
        graphic: Graphic {
            line_width_pt: None,
            arrow: None,
            style,
            shape: GraphicShape::Rectangle,
            points: vec![point(0., 0.)?, point(40., 20.)?],
        },
        parent: None,
        index: None,
    })
}

/// The command that adds an ellipse with `style`, between two opposite bounding-box corners.
fn add_ellipse(style: Option<GraphicStyle>) -> Result<Command, Box<dyn Error>> {
    Ok(Command::AddGraphic {
        graphic: Graphic {
            line_width_pt: None,
            arrow: None,
            style,
            shape: GraphicShape::Ellipse,
            points: vec![point(60., 0.)?, point(100., 30.)?],
        },
        parent: None,
        index: None,
    })
}

/// The command that adds a plain line, which holds no style.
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

/// The command that adds the spline with `style`, and no arrow.
fn add_spline(style: Option<GraphicStyle>) -> Result<Command, Box<dyn Error>> {
    Ok(Command::AddSpline {
        points: [
            point(0., 60.)?,
            point(10., 80.)?,
            point(30., 80.)?,
            point(40., 60.)?,
        ],
        line_width_pt: None,
        arrow: None,
        style,
        parent: None,
        index: None,
    })
}

/// The command that adds the worst-case two-point graphic: an arrow with the longest stored arrow
/// (`half_right` at both ends) and the longest coordinate lexemes, with no style.
fn worst_arrow() -> Result<Command, Box<dyn Error>> {
    let first = point(WORST_X.parse()?, WORST_X.parse()?)?;
    let second = point(WORST_Y.parse()?, WORST_Y.parse()?)?;
    Ok(Command::AddGraphic {
        graphic: Graphic {
            line_width_pt: None,
            arrow: Some(ArrowStyle {
                start: Head::HalfRight,
                end: Head::HalfRight,
                variant: Variant::Single,
            }),
            style: None,
            shape: GraphicShape::Arrow,
            points: vec![first, second],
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

/// The rectangle's first style, which [`styles_document`] adds.
fn rectangle_style() -> GraphicStyle {
    GraphicStyle {
        color: Some("#FF0000".to_owned()),
        dash: GraphicDash::Dashed,
        fill: Some("#00FF00".to_owned()),
    }
}

/// The spline's first style, which [`styles_document`] adds.
fn spline_style() -> GraphicStyle {
    GraphicStyle {
        color: Some("#0000FF".to_owned()),
        dash: GraphicDash::Dotted,
        fill: None,
    }
}

/// The ellipse's style, which the later delete removes from the document.
fn ellipse_style() -> GraphicStyle {
    GraphicStyle {
        color: None,
        dash: GraphicDash::Dotted,
        fill: Some("#0000FF".to_owned()),
    }
}

/// The spline's style after its change, which the undo entry records.
fn recoloured_spline_style() -> GraphicStyle {
    GraphicStyle {
        color: Some("#00FF00".to_owned()),
        dash: GraphicDash::Dotted,
        fill: None,
    }
}

/// The rectangle's style after its change, which the redo entry records.
fn redone_rectangle_style() -> GraphicStyle {
    GraphicStyle {
        color: Some("#00FF00".to_owned()),
        dash: GraphicDash::Solid,
        fill: Some("#FF0000".to_owned()),
    }
}

/// Seven transactions and one undo. The rectangle, the spline, a plain line and an ellipse are
/// added, and then the ellipse is deleted, so it survives only in history. The spline takes a new
/// colour, and the rectangle takes a new style that the undo moves into the redo entry. The
/// current graphics are the rectangle, the spline and the line.
fn styles_document() -> Result<Document, Box<dyn Error>> {
    let mut document = document_with(
        "Styles",
        vec![
            add_rectangle(Some(rectangle_style()))?,
            add_spline(Some(spline_style()))?,
            add_line()?,
            add_ellipse(Some(ellipse_style()))?,
            Command::DeleteObjects {
                objects: vec![object(ELLIPSE)?],
                mode: DeleteMode::Subtree,
            },
            Command::SetGraphicStyle {
                object: object(SPLINE)?,
                style: Some(recoloured_spline_style()),
            },
            Command::SetGraphicStyle {
                object: object(RECTANGLE)?,
                style: Some(redone_rectangle_style()),
            },
        ],
    )?;
    document.undo()?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (6, 1),
        "six transactions are undoable, and the last one is redoable"
    );
    Ok(document)
}

/// Five transactions and no style edit: the rectangle, the spline, a plain line and an ellipse are
/// added, and then the ellipse is deleted. A style edit would record a change that is a no-op once
/// a version 33 file drops the keys, and the domain refuses no-op history, so the earlier-version
/// cases need a history without one.
fn history_document() -> Result<Document, Box<dyn Error>> {
    let document = document_with(
        "History",
        vec![
            add_rectangle(Some(rectangle_style()))?,
            add_spline(Some(spline_style()))?,
            add_line()?,
            add_ellipse(Some(ellipse_style()))?,
            Command::DeleteObjects {
                objects: vec![object(ELLIPSE)?],
                mode: DeleteMode::Subtree,
            },
        ],
    )?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (5, 0),
        "five transactions are undoable"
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

/// [`rectangle_style`] in its stored form.
fn stored_rectangle() -> Value {
    json!({"color": "#FF0000", "dash": "dashed", "fill": "#00FF00"})
}

/// [`spline_style`] in its stored form.
fn stored_spline() -> Value {
    json!({"color": "#0000FF", "dash": "dotted", "fill": null})
}

/// [`ellipse_style`] in its stored form.
fn stored_ellipse() -> Value {
    json!({"color": null, "dash": "dotted", "fill": "#0000FF"})
}

/// [`recoloured_spline_style`] in its stored form.
fn stored_recoloured_spline() -> Value {
    json!({"color": "#00FF00", "dash": "dotted", "fill": null})
}

/// [`redone_rectangle_style`] in its stored form.
fn stored_redone_rectangle() -> Value {
    json!({"color": "#00FF00", "dash": "solid", "fill": "#FF0000"})
}

/// The stored style that version 35 refuses on the current graphic of each shape, each refused on
/// its own: a colour that is not canonical, a fill on a line, an all-default style, and the two
/// unknown names that the codec refuses.
fn invalid_styles() -> Vec<InvalidStyle> {
    vec![
        InvalidStyle {
            name: "lowercase colour",
            shape: "rectangle",
            style: json!({"color": "#ff0000", "dash": "dashed", "fill": "#00FF00"}),
            needle: STYLE_REFUSAL,
        },
        InvalidStyle {
            name: "fill on a line",
            shape: "line",
            style: json!({"color": null, "dash": "solid", "fill": "#00FF00"}),
            needle: STYLE_REFUSAL,
        },
        InvalidStyle {
            name: "all-default style",
            shape: "spline",
            style: json!({"color": null, "dash": "solid", "fill": null}),
            needle: STYLE_REFUSAL,
        },
        InvalidStyle {
            name: "unknown dash",
            shape: "spline",
            style: json!({"color": null, "dash": "dash_dot", "fill": null}),
            needle: "unknown variant `dash_dot`",
        },
        InvalidStyle {
            name: "extra field",
            shape: "rectangle",
            style: json!({"color": null, "dash": "solid", "fill": null, "opacity": 1}),
            needle: "unknown field `opacity`",
        },
    ]
}

/// The style of the current graphic object `serial`, which must be a graphic.
fn style_of(document: &Document, serial: u32) -> Result<Option<GraphicStyle>, Box<dyn Error>> {
    match document.object(object(serial)?) {
        Some(SceneObject::Graphic(graphic)) => Ok(graphic.style.clone()),
        _ => Err(format!("object {serial} is not a current graphic").into()),
    }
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

/// The JSON pointer of the graphic state that `place` names in a stored file of
/// [`styles_document`] or of [`history_document`].
fn pointer_of(value: &Value, place: Place) -> Result<String, Box<dyn Error>> {
    let pointer = match place {
        Place::Current => graphic_pointers(value)
            .into_iter()
            .find(|pointer| pointer.starts_with("/document/"))
            .ok_or("the document has no current graphic")?,
        Place::HistoryOnly => "/history/undo/3/objects/0/after".to_owned(),
        Place::UndoBefore => "/history/undo/5/objects/0/before".to_owned(),
        Place::UndoAfter => "/history/undo/5/objects/0/after".to_owned(),
        Place::RedoAfter => "/history/redo/0/objects/0/after".to_owned(),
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

/// Removes the `style` key from every graphic state, at any depth. Versions below 34 forbid it.
fn strip_style(value: &mut Value) {
    for_each_object(value, &mut |map| {
        if map.get("kind").and_then(Value::as_str) == Some("graphic") {
            map.remove("style");
        }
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

/// Rewrites a version 36 file as `version`, which forbids the style key, and which forbids the
/// arrow key too below version 33.
fn downgraded(mut value: Value, version: u64) -> Value {
    assert_no_symbols(&value);
    strip_style(&mut value);
    if version < 33 {
        strip_arrow(&mut value);
    }
    value["format_version"] = json!(version);
    value
}

/// Whether `style` has the stored form: `null`, or an object with exactly the keys `color`, `dash`
/// and `fill`.
fn style_is_stored_form(style: &Value) -> bool {
    match style {
        Value::Null => true,
        Value::Object(fields) => {
            fields.len() == 3
                && ["color", "dash", "fill"]
                    .iter()
                    .all(|key| fields.contains_key(*key))
        }
        _ => false,
    }
}

/// Every graphic state of a stored version 36 file holds the `style` key in the stored form. The
/// file must hold `expected` graphic states, current and history.
fn assert_style_keys(label: &str, value: &Value, expected: usize) -> TestResult {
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
        let style = state_at(value, pointer)?
            .get("style")
            .ok_or_else(|| format!("{label}: {pointer} must hold a style key"))?;
        assert!(
            style_is_stored_form(style),
            "{label}: {pointer} must hold null or exactly color, dash and fill, got {style}"
        );
    }
    Ok(())
}

/// The stored style of the current graphic whose stored shape is `shape`.
fn current_style(value: &Value, shape: &str) -> Result<Value, Box<dyn Error>> {
    let pointer = current_graphic(value, shape)?;
    Ok(state_at(value, &pointer)?["style"].clone())
}

/// The stored styles of the current graphics of [`styles_document`], after its undo.
fn assert_current_styles(label: &str, value: &Value) -> TestResult {
    let expected = [
        ("rectangle", stored_rectangle()),
        ("spline", stored_recoloured_spline()),
        ("line", Value::Null),
    ];
    for (shape, style) in expected {
        assert_eq!(
            current_style(value, shape)?,
            style,
            "{label}: the current {shape} must hold its style"
        );
    }
    Ok(())
}

/// The style of each history side that [`styles_document`] changes, at the position it has in the
/// stored history: the add of the rectangle, the spline and the ellipse, the delete of the
/// ellipse, the spline's change, and the rectangle's change that is redoable.
fn assert_history_styles(label: &str, value: &Value) -> TestResult {
    let sides = [
        ("/history/undo/0/objects/0/after", stored_rectangle()),
        ("/history/undo/1/objects/0/after", stored_spline()),
        ("/history/undo/3/objects/0/after", stored_ellipse()),
        ("/history/undo/4/objects/0/before", stored_ellipse()),
        ("/history/undo/5/objects/0/before", stored_spline()),
        (
            "/history/undo/5/objects/0/after",
            stored_recoloured_spline(),
        ),
        ("/history/redo/0/objects/0/before", stored_rectangle()),
        ("/history/redo/0/objects/0/after", stored_redone_rectangle()),
    ];
    for (pointer, style) in sides {
        let state = state_at(value, pointer)?;
        assert_eq!(
            state["kind"], "graphic",
            "{label}: {pointer} must be a graphic state"
        );
        assert_eq!(
            state["style"], style,
            "{label}: {pointer} must hold the style of its change"
        );
    }
    Ok(())
}

/// Every graphic state of a stored file holds `null` as its style.
fn assert_styles_null(label: &str, value: &Value) -> TestResult {
    for pointer in graphic_pointers(value) {
        assert_eq!(
            state_at(value, &pointer)?["style"],
            Value::Null,
            "{label}: {pointer} must have no style"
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
            Kind::Document => self.root.path().join("documents/graphic-style.json"),
            Kind::Draft => self.root.path().join("drafts/graphic-style.json"),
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

/// A document whose one graphic, a rectangle with `style`, is added and then undone. Its only
/// graphic state is the after side of the redo entry, so the style is counted once.
fn one_graphic_document(style: Option<GraphicStyle>) -> Result<Document, Box<dyn Error>> {
    let mut document = document_with("Reservation", vec![add_rectangle(style)?])?;
    document.undo()?;
    Ok(document)
}

/// The longest style: both colours, and `dashed`.
fn longest_style() -> GraphicStyle {
    GraphicStyle {
        color: Some("#ABCDEF".to_owned()),
        dash: GraphicDash::Dashed,
        fill: Some("#ABCDEF".to_owned()),
    }
}

/// The bytes that a save writes for `document`, in a new repository.
fn saved_bytes(document: &Document) -> Result<Vec<u8>, Box<dyn Error>> {
    let store = Store::new()?;
    store.repo.save(document, None)?;
    Ok(fs::read(store.path(Kind::Document))?)
}

#[test]
fn v36_writes_the_style_key_on_every_graphic_state() -> TestResult {
    let store = Store::new()?;
    let document = styles_document()?;
    store.save_with_draft(&document)?;
    for kind in KINDS {
        let label = format!("{kind:?}");
        let raw = store.read(kind)?;
        assert_style_keys(&label, &raw, STYLE_STATES)?;
        assert_current_styles(&label, &raw)?;
        assert_history_styles(&label, &raw)?;
    }

    let mut loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the saved document is missing")?;
    assert_eq!(
        loaded, document,
        "saved styles must load with the same history"
    );
    loaded.redo()?;
    assert_eq!(
        style_of(&loaded, RECTANGLE)?,
        Some(redone_rectangle_style()),
        "redo must restyle the rectangle"
    );
    loaded.undo()?;
    assert_eq!(
        style_of(&loaded, RECTANGLE)?,
        Some(rectangle_style()),
        "undo must restore the rectangle's style"
    );
    loaded.undo()?;
    assert_eq!(
        style_of(&loaded, SPLINE)?,
        Some(spline_style()),
        "undo must restore the spline's style from before its change"
    );
    loaded.redo()?;
    assert_eq!(
        style_of(&loaded, SPLINE)?,
        Some(recoloured_spline_style()),
        "redo must reapply the spline's change"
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
fn v36_refuses_a_missing_style_key_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&styles_document()?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for place in PLACES {
            let pointer = pointer_of(&stored, place)?;
            let mut value = stored.clone();
            let removed = graphic_mut(&mut value, &pointer)?.remove("style");
            assert!(
                removed.is_some(),
                "{pointer} must hold a style key before the case removes it"
            );
            store.assert_refused(
                &format!("{kind:?} without style at {pointer}"),
                kind,
                &value,
                MISSING_STYLE,
            )?;
        }
    }
    Ok(())
}

#[test]
fn v36_refuses_invalid_stored_styles_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&styles_document()?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for invalid in invalid_styles() {
            let pointer = current_graphic(&stored, invalid.shape)?;
            let mut value = stored.clone();
            graphic_mut(&mut value, &pointer)?.insert("style".to_owned(), invalid.style);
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

#[test]
fn earlier_versions_forbid_the_style_key() -> TestResult {
    for version in [33, 32] {
        let store = Store::new()?;
        store.save_with_draft(&history_document()?)?;
        for kind in KINDS {
            let base = downgraded(store.read(kind)?, version);
            for place in [Place::Current, Place::HistoryOnly] {
                let pointer = pointer_of(&base, place)?;
                for style in [Value::Null, stored_rectangle()] {
                    let mut value = base.clone();
                    let previous = graphic_mut(&mut value, &pointer)?
                        .insert("style".to_owned(), style.clone());
                    assert!(
                        previous.is_none(),
                        "{pointer} must have no style key in version {version} before the case"
                    );
                    store.assert_refused(
                        &format!("version {version} {kind:?} with style {style} at {pointer}"),
                        kind,
                        &value,
                        FORBIDDEN_STYLE,
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn v33_reads_with_null_styles_and_is_archived() -> TestResult {
    let store = Store::new()?;
    store.repo.save(&history_document()?, None)?;
    let original = serde_json::to_vec(&downgraded(store.read(Kind::Document)?, 33))?;
    fs::write(store.path(Kind::Document), &original)?;

    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the version 33 document is missing")?;
    assert_eq!(
        (loaded.undo_depth(), loaded.redo_depth()),
        (5, 0),
        "a version 33 document keeps its history"
    );
    for serial in [RECTANGLE, SPLINE, LINE] {
        assert_eq!(
            style_of(&loaded, serial)?,
            None,
            "version 33 graphic {serial} must read with no style"
        );
    }
    assert_eq!(
        fs::read(store.path(Kind::Document))?,
        original,
        "reading must not rewrite the version 33 file"
    );

    store.repo.save(&loaded, Some(loaded.revision()))?;
    let archived = store.repo.migrated_path(&store.id, 33);
    assert!(
        archived.is_file(),
        "the version 33 bytes must be archived before the first version 36 write, at {}",
        archived.display()
    );
    assert_eq!(
        fs::read(archived)?,
        original,
        "the archived copy must equal the original version 33 bytes"
    );
    let migrated = store.read(Kind::Document)?;
    assert_style_keys("migrated document", &migrated, HISTORY_STATES)?;
    assert_styles_null("migrated document", &migrated)?;

    store.repo.write_draft(&draft_of(&loaded))?;
    store.repo.release_draft(&store.id);
    let draft_original = serde_json::to_vec(&downgraded(store.read(Kind::Draft)?, 33))?;
    fs::write(store.path(Kind::Draft), &draft_original)?;
    assert_eq!(
        store.repo.claim_draft(&store.id)?,
        Some(Ok(draft_of(&loaded))),
        "the version 33 draft must claim with no styles"
    );
    store.repo.prepare_draft_for_recovery(
        &store.id,
        DraftRecoveryTarget::Original {
            base_revision: loaded.revision(),
        },
    )?;
    assert_eq!(
        fs::read(store.repo.migrated_draft_path(&store.id, 33))?,
        draft_original,
        "the version 33 draft bytes must be archived before recovery"
    );
    store.repo.release_draft(&store.id);
    Ok(())
}

#[test]
fn version_37_is_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&styles_document()?)?;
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
fn style_reservation_covers_the_encoding() -> TestResult {
    let styled = one_graphic_document(Some(longest_style()))?;
    let plain = one_graphic_document(None)?;
    let styled_bytes = saved_bytes(&styled)?;
    let plain_bytes = saved_bytes(&plain)?;
    // The one graphic state is stored once, in the redo entry, so the two files differ only by
    // its style key: the styled key stands where the 13-byte null key stands.
    let measured = styled_bytes.len() + NULL_STYLE_KEY.len() - plain_bytes.len();
    assert_eq!(
        measured,
        LONGEST_STYLE_KEY.len(),
        "the measured style key must be the longest one"
    );
    let reserved = styled
        .persistence_weight()
        .saturating_sub(plain.persistence_weight());
    assert!(
        reserved >= measured,
        "a non-null style reserves {reserved} bytes, under its {measured}-byte key"
    );
    assert_eq!(
        reserved % 32,
        0,
        "the style reservation must be a multiple of 32 bytes, got {reserved}"
    );
    Ok(())
}

#[test]
fn worst_case_file_fits_the_persistence_weight() -> TestResult {
    for text in [WORST_X, WORST_Y] {
        let lexeme = serde_json::to_string(&text.parse::<f64>()?)?;
        assert_eq!(
            lexeme.len(),
            24,
            "{text} must be stored as a 24-byte lexeme, got {lexeme}"
        );
    }
    let mut document = document_with("Worst", Vec::new())?;
    for _ in 0..WORST_GRAPHICS {
        document.apply(&[worst_arrow()?])?;
    }
    let bytes = saved_bytes(&document)?;
    let reserved = document.persistence_weight();
    assert!(
        bytes.len() <= reserved,
        "{WORST_GRAPHICS} worst-case graphics write {} bytes, over the reservation {reserved}",
        bytes.len()
    );
    Ok(())
}
