//! Native version 31 image orientation. Every stored image state, in the current, undo and redo
//! lists of documents and drafts, carries its orientation. A version 30 image reads with the
//! identity orientation and is archived before the first version 37 write. Versions 1 to 30
//! refuse the key, including history, and a version 38 file is refused untouched.
use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{Command, Document, DocumentId, ObjectId, Point};
use chemifree_domain::image::{Image, ImageOrientation, ImageSize, PngCache};
use chemifree_domain::scene::{DeleteMode, Selection, SelectionTransform};
use chemifree_providers::FileDocumentRepository;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type TestResult = Result<(), Box<dyn Error>>;
/// Changes the orientation key of one parsed image state.
type Edit = fn(&mut Map<String, Value>);
/// A stored orientation: clockwise quarter turns and the left-right mirror.
type Orientation = (u64, bool);
/// One image state in a change list: the object, `before` or `after`, and its orientation.
type Change = (String, &'static str, Orientation);

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";
const ORIENTATION_REQUIRED: &str = "Image orientation";
const EMBEDDED_IMAGES_V30: &str = "Embedded images require native v30";
const VERSION_38: &str = "version 38";

/// The eight orientations, one per image object s2 to s9, as (quarter turns, reflected).
const ORIENTATIONS: [(u8, bool); 8] = [
    (0, false),
    (1, false),
    (2, false),
    (3, false),
    (0, true),
    (1, true),
    (2, true),
    (3, true),
];

/// The current objects after the fixture. Object s2 was turned once; its second turn was undone.
const EXPECTED_CURRENT: [(&str, (u64, bool)); 8] = [
    ("s2", (1, false)),
    ("s3", (1, false)),
    ("s4", (2, false)),
    ("s5", (3, false)),
    ("s6", (0, true)),
    ("s7", (1, true)),
    ("s8", (2, true)),
    ("s9", (3, true)),
];

fn document_id() -> Result<DocumentId, Box<dyn Error>> {
    DocumentId::parse("image-native")
        .ok_or_else(|| "image-native is not a document identifier".into())
}

fn object(serial: u32) -> Result<ObjectId, Box<dyn Error>> {
    ObjectId::from_serial(serial).ok_or_else(|| format!("object serial {serial} is zero").into())
}

/// The test PNG in a fixed box, drawn with `orientation` (quarter turns, reflected).
fn image_with(orientation: (u8, bool)) -> Result<Image, Box<dyn Error>> {
    let mut cache = PngCache::default();
    let asset = cache.decode(PNG, &EmbeddedPngDecoder)?;
    let (quarter_turns, reflected) = orientation;
    let image = Image::new(asset, Point::new(-10., 20.)?, ImageSize::new(30., 40.)?)?
        .with_orientation(ImageOrientation {
            quarter_turns,
            reflected,
        })?;
    Ok(image)
}

/// A document holding one identity image, object s2.
fn image_document() -> Result<Document, Box<dyn Error>> {
    let mut document = Document::new(document_id()?, "Image")?;
    document.apply(&[Command::AddImage {
        image: image_with((0, false))?,
        parent: None,
        index: None,
    }])?;
    Ok(document)
}

/// Eight images, one per orientation (s2 to s9), then two quarter turns of s2 and one undo. The
/// undo list and the redo list both hold image states afterwards.
fn eight_orientation_document() -> Result<Document, Box<dyn Error>> {
    let mut document = Document::new(document_id()?, "Orientations")?;
    for orientation in ORIENTATIONS {
        document.apply(&[Command::AddImage {
            image: image_with(orientation)?,
            parent: None,
            index: None,
        }])?;
    }
    for _ in 0..2 {
        document.apply(&[Command::TransformSelection {
            selection: Selection {
                objects: [object(2)?].into(),
                ..Selection::default()
            },
            instance: None,
            pivot: Point::new(0., 0.)?,
            transform: SelectionTransform::Rotate { degrees: 90. },
        }])?;
    }
    document.undo()?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (9, 1),
        "eight additions and the first turn are undoable; the second turn is redoable"
    );
    Ok(document)
}

fn document_path(root: &Path) -> PathBuf {
    root.join("documents/image-native.json")
}

fn draft_path(root: &Path) -> PathBuf {
    root.join("drafts/image-native.json")
}

fn read_json(path: &Path) -> Result<Value, Box<dyn Error>> {
    let value = serde_json::from_slice(&fs::read(path)?)?;
    Ok(value)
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

fn alter_images(value: &mut Value, edit: &impl Fn(&mut Map<String, Value>)) {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("image") {
                edit(map);
            }
            for child in map.values_mut() {
                alter_images(child, edit);
            }
        }
        Value::Array(values) => {
            for child in values {
                alter_images(child, edit);
            }
        }
        _ => {}
    }
}

/// Removes every `page_setup` key at any depth. Versions below 32 forbid the key.
fn strip_page_setup(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("page_setup");
            for child in map.values_mut() {
                strip_page_setup(child);
            }
        }
        Value::Array(values) => {
            for child in values {
                strip_page_setup(child);
            }
        }
        _ => {}
    }
}

/// Removes every `arrow` key from a graphic at any depth. Versions below 33 forbid the key.
fn strip_arrow(value: &mut Value) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("graphic") {
                object.remove("arrow");
            }
            for child in object.values_mut() {
                strip_arrow(child);
            }
        }
        Value::Array(values) => {
            for child in values {
                strip_arrow(child);
            }
        }
        _ => {}
    }
}

/// Removes the v37 `crop` key from every image state, current and history, for a file written as
/// an older version.
fn strip_crop(value: &mut Value) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("image") {
                object.remove("crop");
            }
            for child in object.values_mut() {
                strip_crop(child);
            }
        }
        Value::Array(values) => {
            for child in values {
                strip_crop(child);
            }
        }
        _ => {}
    }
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

/// Every JSON object whose `kind` is `image`, at any depth.
fn image_states(value: &Value) -> Vec<&Map<String, Value>> {
    let mut found = Vec::new();
    collect_image_states(value, &mut found);
    found
}

fn collect_image_states<'a>(value: &'a Value, found: &mut Vec<&'a Map<String, Value>>) {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("image") {
                found.push(map);
            }
            for child in map.values() {
                collect_image_states(child, found);
            }
        }
        Value::Array(values) => {
            for child in values {
                collect_image_states(child, found);
            }
        }
        _ => {}
    }
}

/// The orientation stored in an image state, as (quarter turns, reflected). The object must hold
/// exactly these two keys, an unsigned integer and a boolean.
fn orientation_of(state: &Map<String, Value>) -> Result<(u64, bool), String> {
    let orientation = state
        .get("orientation")
        .and_then(Value::as_object)
        .ok_or("an image state has no orientation object")?;
    let mut keys: Vec<&str> = orientation.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["quarter_turns", "reflected"] {
        return Err(format!("orientation keys are {keys:?}"));
    }
    let quarter_turns = orientation
        .get("quarter_turns")
        .and_then(Value::as_u64)
        .ok_or("quarter_turns is not an unsigned integer")?;
    let reflected = orientation
        .get("reflected")
        .and_then(Value::as_bool)
        .ok_or("reflected is not a boolean")?;
    Ok((quarter_turns, reflected))
}

/// The orientation of every current image object, in stored order.
fn current_orientations(raw: &Value) -> Result<Vec<(&str, Orientation)>, String> {
    let mut found = Vec::new();
    for object in raw["document"]["objects"]
        .as_array()
        .ok_or("the document has no object list")?
    {
        let state = object["state"]
            .as_object()
            .ok_or("an object has no state")?;
        if state.get("kind").and_then(Value::as_str) == Some("image") {
            let id = object["id"].as_str().ok_or("an object has no id")?;
            found.push((id, orientation_of(state)?));
        }
    }
    Ok(found)
}

/// Every image state in a list of change sets, as (object identifier, side, orientation), where the
/// side is `before` or `after`, sorted.
fn history_orientations(sets: &Value) -> Result<Vec<Change>, String> {
    let mut found = Vec::new();
    for set in sets.as_array().ok_or("the history is not a list")? {
        for change in set["objects"]
            .as_array()
            .ok_or("a change set has no object list")?
        {
            let id = change["id"].as_str().ok_or("an object change has no id")?;
            for (side, state) in [("before", &change["before"]), ("after", &change["after"])] {
                if let Some(state) = state.as_object() {
                    found.push((id.to_owned(), side, orientation_of(state)?));
                }
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The undo states of `eight_orientation_document`: eight additions, each stored after the
/// addition, and the first turn of s2 with its before and after states.
fn expected_undo() -> Vec<Change> {
    let mut expected: Vec<Change> = ORIENTATIONS
        .iter()
        .enumerate()
        .map(|(index, &(quarter_turns, reflected))| {
            (
                format!("s{}", index + 2),
                "after",
                (u64::from(quarter_turns), reflected),
            )
        })
        .collect();
    expected.push(("s2".to_owned(), "before", (0, false)));
    expected.push(("s2".to_owned(), "after", (1, false)));
    expected.sort();
    expected
}

/// The redo states of `eight_orientation_document`: the second turn of s2, before and after.
fn expected_redo() -> Vec<Change> {
    let mut expected: Vec<Change> = Vec::from([
        ("s2".to_owned(), "before", (1, false)),
        ("s2".to_owned(), "after", (2, false)),
    ]);
    expected.sort();
    expected
}

/// Checks one stored file of `eight_orientation_document`: 20 image states (8 current, 10 undo and
/// 2 redo), each with exactly the two orientation keys, and the expected orientation of each.
fn assert_orientations(label: &str, raw: &Value) -> TestResult {
    let states = image_states(raw);
    assert_eq!(
        states.len(),
        20,
        "{label}: expected 8 current, 10 undo and 2 redo image states"
    );
    for state in states {
        orientation_of(state)?;
    }
    assert_eq!(
        current_orientations(raw)?,
        EXPECTED_CURRENT,
        "{label}: current objects"
    );
    assert_eq!(
        history_orientations(&raw["history"]["undo"])?,
        expected_undo(),
        "{label}: undo states"
    );
    assert_eq!(
        history_orientations(&raw["history"]["redo"])?,
        expected_redo(),
        "{label}: redo states"
    );
    Ok(())
}

fn remove_orientation(state: &mut Map<String, Value>) {
    state.remove("orientation");
}

fn null_orientation(state: &mut Map<String, Value>) {
    state.insert("orientation".to_owned(), Value::Null);
}

fn four_quarter_turns(state: &mut Map<String, Value>) {
    state.insert(
        "orientation".to_owned(),
        json!({"quarter_turns": 4, "reflected": false}),
    );
}

fn extra_key(state: &mut Map<String, Value>) {
    state.insert(
        "orientation".to_owned(),
        json!({"quarter_turns": 1, "reflected": false, "extra": 1}),
    );
}

fn text_quarter_turns(state: &mut Map<String, Value>) {
    state.insert(
        "orientation".to_owned(),
        json!({"quarter_turns": "1", "reflected": false}),
    );
}

/// Applies `edit` to every image state under the JSON pointer `section`.
fn edit_section(value: &mut Value, section: &str, edit: Edit) -> TestResult {
    let target = value
        .pointer_mut(section)
        .ok_or_else(|| format!("no {section} section"))?;
    alter_images(target, &edit);
    Ok(())
}

fn assert_message(name: &str, message: &str, needle: Option<&str>) {
    if let Some(needle) = needle {
        assert!(
            message.contains(needle),
            "{name}: expected {needle:?} in the refusal {message:?}"
        );
    }
}

/// Writes `value` as the document file and checks that loading refuses it, with `needle` in the
/// message when one is given, and that the refused file keeps the bytes it was given.
fn assert_document_refused(
    name: &str,
    repo: &FileDocumentRepository,
    root: &Path,
    id: &DocumentId,
    value: &Value,
    needle: Option<&str>,
) -> TestResult {
    let bytes = serde_json::to_vec(value)?;
    fs::write(document_path(root), &bytes)?;
    let Err(error) = repo.load(id) else {
        return Err(format!("{name}: a refused document loaded").into());
    };
    assert_message(name, &error.to_string(), needle);
    assert_eq!(
        fs::read(document_path(root))?,
        bytes,
        "{name}: loading must not rewrite the document file"
    );
    Ok(())
}

/// Writes `value` as the draft file and checks that claiming refuses it, with `needle` in the
/// message when one is given, and that the refused draft keeps the bytes it was given.
fn assert_draft_refused(
    name: &str,
    repo: &FileDocumentRepository,
    root: &Path,
    id: &DocumentId,
    value: &Value,
    needle: Option<&str>,
) -> TestResult {
    let bytes = serde_json::to_vec(value)?;
    fs::write(draft_path(root), &bytes)?;
    let claimed = repo.claim_draft(id);
    repo.release_draft(id);
    let message = match claimed? {
        Some(Err(message)) => message,
        other => {
            return Err(format!("{name}: a refused draft was not refused: {other:?}").into());
        }
    };
    assert_message(name, &message, needle);
    assert_eq!(
        fs::read(draft_path(root))?,
        bytes,
        "{name}: claiming must not rewrite the draft file"
    );
    Ok(())
}

#[test]
fn v37_writes_orientation_on_every_current_and_history_image_state() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = eight_orientation_document()?;
    repo.save(&document, None)?;
    let raw = read_json(&document_path(root.path()))?;
    assert_eq!(raw["format_version"], 37);
    assert_orientations("document", &raw)?;
    assert_eq!(repo.load(document.id())?, Some(document.clone()));

    write_draft_of(&repo, &document)?;
    let raw_draft = read_json(&draft_path(root.path()))?;
    assert_eq!(raw_draft["format_version"], 37);
    assert_orientations("draft", &raw_draft)?;
    assert_eq!(
        repo.claim_draft(document.id())?,
        Some(Ok(draft_of(&document)))
    );
    repo.release_draft(document.id());
    Ok(())
}

#[test]
fn v31_image_states_without_a_valid_orientation_are_refused_untouched() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = eight_orientation_document()?;
    repo.save(&document, None)?;
    write_draft_of(&repo, &document)?;
    let saved = read_json(&document_path(root.path()))?;
    let saved_draft = read_json(&draft_path(root.path()))?;
    // The untouched files load, so each refusal below comes from its own edit. Edits to every
    // state keep the history consistent, so only the orientation check can refuse them.
    assert_eq!(repo.load(document.id())?, Some(document.clone()));
    assert_eq!(
        repo.claim_draft(document.id())?,
        Some(Ok(draft_of(&document)))
    );
    repo.release_draft(document.id());

    let refusals: [(&str, &str, Edit, Option<&str>); 9] = [
        (
            "every image state without orientation",
            "",
            remove_orientation,
            Some(ORIENTATION_REQUIRED),
        ),
        (
            "every image state with a null orientation",
            "",
            null_orientation,
            Some(ORIENTATION_REQUIRED),
        ),
        (
            "a current image state without orientation",
            "/document",
            remove_orientation,
            Some(ORIENTATION_REQUIRED),
        ),
        (
            "an undo image state without orientation",
            "/history/undo",
            remove_orientation,
            Some(ORIENTATION_REQUIRED),
        ),
        (
            "a redo image state without orientation",
            "/history/redo",
            remove_orientation,
            Some(ORIENTATION_REQUIRED),
        ),
        (
            "a null orientation",
            "/document",
            null_orientation,
            Some(ORIENTATION_REQUIRED),
        ),
        ("quarter turns of 4", "/document", four_quarter_turns, None),
        (
            "an orientation with an extra key",
            "/document",
            extra_key,
            None,
        ),
        (
            "quarter turns as text",
            "/document",
            text_quarter_turns,
            None,
        ),
    ];
    for (name, section, edit, needle) in refusals {
        let mut document_value = saved.clone();
        edit_section(&mut document_value, section, edit)?;
        assert_document_refused(
            name,
            &repo,
            root.path(),
            document.id(),
            &document_value,
            needle,
        )?;
        let mut draft_value = saved_draft.clone();
        edit_section(&mut draft_value, section, edit)?;
        assert_draft_refused(
            name,
            &repo,
            root.path(),
            document.id(),
            &draft_value,
            needle,
        )?;
    }
    Ok(())
}

#[test]
fn v30_images_read_as_identity_and_are_archived_before_the_first_v37_write() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let mut document = image_document()?;
    document.apply(&[Command::UpdateImageGeometry {
        object: object(2)?,
        origin: Point::new(5., 6.)?,
        size_pt: ImageSize::new(7., 8.)?,
    }])?;
    repo.save(&document, None)?;
    let mut value = read_json(&document_path(root.path()))?;
    alter_images(&mut value, &|state| {
        state.remove("orientation");
    });
    strip_page_setup(&mut value);
    strip_arrow(&mut value);
    strip_crop(&mut value);
    value["format_version"] = json!(30);
    let original = serde_json::to_vec_pretty(&value)?;
    fs::write(document_path(root.path()), &original)?;

    let loaded = repo
        .load(document.id())?
        .ok_or("the version 30 document is missing")?;
    assert_eq!(
        loaded, document,
        "a version 30 image must read with the identity orientation"
    );
    assert_eq!(
        fs::read(document_path(root.path()))?,
        original,
        "reading must not rewrite the version 30 file"
    );

    repo.save(&loaded, Some(loaded.revision()))?;
    assert_eq!(
        fs::read(repo.migrated_path(document.id(), 30))?,
        original,
        "the version 30 bytes must be archived before the first version 37 write"
    );
    let migrated = read_json(&document_path(root.path()))?;
    assert_eq!(migrated["format_version"], 37);
    let states = image_states(&migrated);
    assert!(
        !states.is_empty(),
        "the migrated file must hold image states"
    );
    for state in states {
        assert_eq!(
            orientation_of(state)?,
            (0, false),
            "a migrated image keeps the identity orientation"
        );
    }

    let draft = draft_of(&loaded);
    repo.write_draft(&draft)?;
    repo.release_draft(loaded.id());
    let mut draft_value = read_json(&draft_path(root.path()))?;
    alter_images(&mut draft_value, &|state| {
        state.remove("orientation");
    });
    strip_page_setup(&mut draft_value);
    strip_arrow(&mut draft_value);
    strip_crop(&mut draft_value);
    draft_value["format_version"] = json!(30);
    let draft_original = serde_json::to_vec_pretty(&draft_value)?;
    fs::write(draft_path(root.path()), &draft_original)?;
    assert_eq!(repo.claim_draft(loaded.id())?, Some(Ok(draft)));
    repo.prepare_draft_for_recovery(
        loaded.id(),
        DraftRecoveryTarget::Original {
            base_revision: loaded.revision(),
        },
    )?;
    assert_eq!(
        fs::read(repo.migrated_draft_path(loaded.id(), 30))?,
        draft_original,
        "the version 30 draft bytes must be archived before recovery"
    );
    repo.release_draft(loaded.id());
    Ok(())
}

#[test]
fn v1_to_30_forbid_the_orientation_key_and_v38_is_refused_untouched() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = eight_orientation_document()?;
    repo.save(&document, None)?;
    write_draft_of(&repo, &document)?;
    let saved = read_json(&document_path(root.path()))?;
    let saved_draft = read_json(&draft_path(root.path()))?;
    // Version 30 keeps the key in current and history states, version 29 keeps its image refusal,
    // and version 38 is a future file. Downgrades below 32 drop the page setup key first,
    // downgrades below 33 drop the arrow key, and downgrades below 37 drop the crop key.
    let versions: [(u64, Option<&str>); 3] = [
        (30, Some(ORIENTATION_REQUIRED)),
        (29, Some(EMBEDDED_IMAGES_V30)),
        (38, Some(VERSION_38)),
    ];
    for (version, needle) in versions {
        let mut document_value = saved.clone();
        let mut draft_value = saved_draft.clone();
        assert_no_orbitals(&document_value);
        assert_no_orbitals(&draft_value);
        if version < 32 {
            strip_page_setup(&mut document_value);
            strip_page_setup(&mut draft_value);
        }
        if version < 33 {
            strip_arrow(&mut document_value);
            strip_arrow(&mut draft_value);
        }
        if version < 37 {
            strip_crop(&mut document_value);
            strip_crop(&mut draft_value);
        }
        document_value["format_version"] = json!(version);
        assert_document_refused(
            &format!("document as version {version}"),
            &repo,
            root.path(),
            document.id(),
            &document_value,
            needle,
        )?;
        draft_value["format_version"] = json!(version);
        assert_draft_refused(
            &format!("draft as version {version}"),
            &repo,
            root.path(),
            document.id(),
            &draft_value,
            needle,
        )?;
    }

    // Version 30 with the image only in history: the image is added and then deleted, so the
    // current state holds no image and the key survives only in the undo states.
    let history_root = tempfile::tempdir()?;
    let history_repo = FileDocumentRepository::new(history_root.path());
    let mut history_only = Document::new(document_id()?, "History only")?;
    history_only.apply(&[Command::AddImage {
        image: image_with((1, true))?,
        parent: None,
        index: None,
    }])?;
    history_only.apply(&[Command::DeleteObjects {
        objects: vec![object(2)?],
        mode: DeleteMode::Subtree,
    }])?;
    history_repo.save(&history_only, None)?;
    let mut history_value = read_json(&document_path(history_root.path()))?;
    assert!(
        image_states(&history_value["document"]).is_empty(),
        "the current state must hold no image"
    );
    assert_eq!(
        image_states(&history_value).len(),
        2,
        "the addition and the deletion are the only image states"
    );
    strip_page_setup(&mut history_value);
    strip_arrow(&mut history_value);
    strip_crop(&mut history_value);
    history_value["format_version"] = json!(30);
    assert_document_refused(
        "history-only document as version 30",
        &history_repo,
        history_root.path(),
        history_only.id(),
        &history_value,
        Some(ORIENTATION_REQUIRED),
    )?;
    Ok(())
}
