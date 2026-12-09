//! Native version 32 page setup. The key is required, as `null` or an object, in the document and
//! in every undo and redo entry of documents and drafts, and the object holds exactly the stored
//! fields with no orientation. Versions 1 to 31 forbid the key. A version 31 file loads with no
//! setup and its original bytes are archived before the first version 37 write. Version 38 is
//! refused untouched.
use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{Command, Document, DocumentId, Point};
use chemifree_domain::image::{Image, ImageSize, PngCache};
use chemifree_domain::page_setup::{PageMargins, PageOrigin, PageSetup, PageSize, Preset};
use chemifree_providers::FileDocumentRepository;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn Error>>;

/// A one-pixel PNG, embedded as base64, for the unrelated image command.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";
const PAGE_SETUP: &str = "page_setup";
/// The sorted keys of a stored page setup. Orientation is derived, so it is not one of them.
const SETUP_KEYS: [&str; 6] = [
    "columns",
    "margins_pt",
    "origin_pt",
    "preset",
    "rows",
    "size_pt",
];
/// The objects that hold a `page_setup` key: the document, then the first undo and redo entries.
const HOLDERS: [&str; 3] = ["/document", "/history/undo/0", "/history/redo/0"];
/// The stored page setup objects that the invalid-value cases edit: the document's, and the after
/// side of the first undo entry.
const SETUP_LOCATIONS: [&str; 2] = ["/document/page_setup", "/history/undo/0/page_setup/after"];
/// Every key that version 7 refuses at any depth. The page setup key is one of them.
const VERSION_7_FORBIDDEN: [&str; 9] = [
    PAGE_SETUP,
    "abbreviations",
    "display_labels",
    "fragment_displays",
    "label_weight",
    "label_style",
    "label_underline",
    "label_outline",
    "label_shadow",
];

/// Which stored file a case reads or writes: the document file or the recovery draft.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Document,
    Draft,
}

const KINDS: [Kind; 2] = [Kind::Document, Kind::Draft];

/// A command that sets no page setup, so the history entry it makes holds `page_setup: null`.
#[derive(Clone, Copy)]
enum Unrelated {
    Image,
    Title,
}

/// A4 portrait with 36 pt margins and one cell.
const SETUP_A: PageSetup = PageSetup {
    preset: Preset::A4,
    size_pt: PageSize {
        width: 595.2756,
        height: 841.8898,
    },
    margins_pt: PageMargins {
        top: 36.0,
        right: 36.0,
        bottom: 36.0,
        left: 36.0,
    },
    origin_pt: PageOrigin { x: 36.0, y: 36.0 },
    columns: 1,
    rows: 1,
};

/// Letter landscape with 72 pt margins and two cells across.
const SETUP_B: PageSetup = PageSetup {
    preset: Preset::Letter,
    size_pt: PageSize {
        width: 792.0,
        height: 612.0,
    },
    margins_pt: PageMargins {
        top: 72.0,
        right: 72.0,
        bottom: 72.0,
        left: 72.0,
    },
    origin_pt: PageOrigin { x: 72.0, y: 72.0 },
    columns: 2,
    rows: 1,
};

/// A custom 500 by 700 pt page with four distinct margins, three cells across and two down.
const SETUP_C: PageSetup = PageSetup {
    preset: Preset::Custom,
    size_pt: PageSize {
        width: 500.0,
        height: 700.0,
    },
    margins_pt: PageMargins {
        top: 10.0,
        right: 20.0,
        bottom: 30.0,
        left: 40.0,
    },
    origin_pt: PageOrigin { x: 0.0, y: 0.0 },
    columns: 3,
    rows: 2,
};

/// Letter portrait with 36 pt margins and one cell.
const SETUP_D: PageSetup = PageSetup {
    preset: Preset::Letter,
    size_pt: PageSize {
        width: 612.0,
        height: 792.0,
    },
    margins_pt: PageMargins {
        top: 36.0,
        right: 36.0,
        bottom: 36.0,
        left: 36.0,
    },
    origin_pt: PageOrigin { x: 36.0, y: 36.0 },
    columns: 1,
    rows: 1,
};

/// A stored page setup that version 32 refuses, with the text its refusal must carry.
#[derive(Clone, Copy, Debug)]
enum Invalid {
    Width,
    Orientation,
    Preset,
    Columns,
}

impl Invalid {
    const ALL: [Self; 4] = [Self::Width, Self::Orientation, Self::Preset, Self::Columns];

    /// The object the edit sets a key in, relative to the page setup, the key, and its new value.
    fn edit(self) -> (&'static str, &'static str, Value) {
        match self {
            Self::Width => ("/size_pt", "width", json!(50.0)),
            Self::Orientation => ("", "orientation", json!("portrait")),
            Self::Preset => ("", "preset", json!("a5")),
            Self::Columns => ("", "columns", json!(0)),
        }
    }

    fn needle(self) -> &'static str {
        match self {
            Self::Width => "page_setup.size_pt.width",
            Self::Orientation => "unknown field `orientation`",
            Self::Preset => "unknown variant `a5`",
            Self::Columns => "page_setup.columns",
        }
    }
}

fn document_id() -> Result<DocumentId, Box<dyn Error>> {
    DocumentId::parse("page-setup").ok_or_else(|| "page-setup is not a document identifier".into())
}

/// The test PNG at a fixed box, with the identity orientation.
fn test_image() -> Result<Image, Box<dyn Error>> {
    let mut cache = PngCache::default();
    let asset = cache.decode(PNG, &EmbeddedPngDecoder)?;
    let image = Image::new(asset, Point::new(-10., 20.)?, ImageSize::new(30., 40.)?)?;
    Ok(image)
}

fn unrelated_command(unrelated: Unrelated) -> Result<Command, Box<dyn Error>> {
    let command = match unrelated {
        Unrelated::Image => Command::AddImage {
            image: test_image()?,
            parent: None,
            index: None,
        },
        Unrelated::Title => Command::Rename {
            title: "Titled".to_owned(),
        },
    };
    Ok(command)
}

/// Five page setup changes and one unrelated command, then one undo. The current setup is
/// [`SETUP_C`], and the only redo entry changes it to [`SETUP_D`].
fn setup_document(unrelated: Unrelated) -> Result<Document, Box<dyn Error>> {
    let mut document = Document::new(document_id()?, "Page setup")?;
    let steps = [
        Command::SetPageSetup(Some(SETUP_A)),
        unrelated_command(unrelated)?,
        Command::SetPageSetup(Some(SETUP_B)),
        Command::SetPageSetup(None),
        Command::SetPageSetup(Some(SETUP_C)),
        Command::SetPageSetup(Some(SETUP_D)),
    ];
    for step in steps {
        document.apply(&[step])?;
    }
    document.undo()?;
    assert_eq!(
        (document.undo_depth(), document.redo_depth()),
        (5, 1),
        "the five transactions before the last change are undoable, and the last change is redoable"
    );
    Ok(document)
}

/// A document with an image and a title change, and no page setup.
fn plain_document() -> Result<Document, Box<dyn Error>> {
    let mut document = Document::new(document_id()?, "Plain")?;
    document.apply(&[unrelated_command(Unrelated::Image)?])?;
    document.apply(&[unrelated_command(Unrelated::Title)?])?;
    Ok(document)
}

fn draft_of(document: &Document) -> Draft {
    Draft {
        document: document.clone(),
        base_revision: document.revision(),
        saved_at_ms: 42,
    }
}

/// [`SETUP_A`] in its stored form, written out by hand.
fn stored_a() -> Value {
    json!({
        "preset": "a4",
        "size_pt": {"width": 595.2756, "height": 841.8898},
        "margins_pt": {"top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0},
        "origin_pt": {"x": 36.0, "y": 36.0},
        "columns": 1,
        "rows": 1
    })
}

/// [`SETUP_B`] in its stored form.
fn stored_b() -> Value {
    json!({
        "preset": "letter",
        "size_pt": {"width": 792.0, "height": 612.0},
        "margins_pt": {"top": 72.0, "right": 72.0, "bottom": 72.0, "left": 72.0},
        "origin_pt": {"x": 72.0, "y": 72.0},
        "columns": 2,
        "rows": 1
    })
}

/// [`SETUP_C`] in its stored form.
fn stored_c() -> Value {
    json!({
        "preset": "custom",
        "size_pt": {"width": 500.0, "height": 700.0},
        "margins_pt": {"top": 10.0, "right": 20.0, "bottom": 30.0, "left": 40.0},
        "origin_pt": {"x": 0.0, "y": 0.0},
        "columns": 3,
        "rows": 2
    })
}

/// [`SETUP_D`] in its stored form.
fn stored_d() -> Value {
    json!({
        "preset": "letter",
        "size_pt": {"width": 612.0, "height": 792.0},
        "margins_pt": {"top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0},
        "origin_pt": {"x": 36.0, "y": 36.0},
        "columns": 1,
        "rows": 1
    })
}

/// The stored undo entries of [`setup_document`], oldest first: none to A, the unrelated command
/// (no page setup change), A to B, B to none, and none to C.
fn expected_undo() -> [Value; 5] {
    [
        json!({"before": null, "after": stored_a()}),
        Value::Null,
        json!({"before": stored_a(), "after": stored_b()}),
        json!({"before": stored_b(), "after": null}),
        json!({"before": null, "after": stored_c()}),
    ]
}

/// The stored redo entries of [`setup_document`]: the last change, from C to D.
fn expected_redo() -> [Value; 1] {
    [json!({"before": stored_c(), "after": stored_d()})]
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

/// Removes every key in `keys` from every object, at any depth.
fn strip_keys(value: &mut Value, keys: &[&str]) {
    for_each_object(value, &mut |map| {
        for key in keys {
            map.remove(*key);
        }
    });
}

/// Removes every `arrow` key from a graphic at any depth. Versions below 33 forbid the key.
fn strip_arrow(value: &mut Value) {
    for_each_object(value, &mut |map| {
        if map.get("kind").and_then(Value::as_str) == Some("graphic") {
            map.remove("arrow");
        }
    });
}

/// Removes the v37 `crop` key from every image state, current and history, for a file written as
/// an older version.
fn strip_crop(value: &mut Value) {
    for_each_object(value, &mut |map| {
        if map.get("kind").and_then(Value::as_str) == Some("image") {
            map.remove("crop");
        }
    });
}

/// Removes the orientation key from every image state, at any depth.
fn remove_orientation(value: &mut Value) {
    for_each_object(value, &mut |map| {
        if map.get("kind").and_then(Value::as_str) == Some("image") {
            map.remove("orientation");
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

/// Rewrites a version 33 file as `version`, which forbids the page setup, arrow and crop keys.
/// Version 30 also loses the orientation key it forbids, and version 7 loses every later key its
/// checks refuse.
fn downgraded(mut value: Value, version: u64) -> Value {
    assert_no_orbitals(&value);
    match version {
        7 => strip_keys(&mut value, &VERSION_7_FORBIDDEN),
        30 => {
            strip_keys(&mut value, &[PAGE_SETUP]);
            remove_orientation(&mut value);
        }
        _ => strip_keys(&mut value, &[PAGE_SETUP]),
    }
    strip_arrow(&mut value);
    strip_crop(&mut value);
    value["format_version"] = json!(version);
    value
}

/// The JSON object at `location`, a JSON pointer, for editing.
fn holder_mut<'a>(
    value: &'a mut Value,
    location: &str,
) -> Result<&'a mut Map<String, Value>, String> {
    value
        .pointer_mut(location)
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("no object at {location}"))
}

/// The keys of a stored object, sorted.
fn sorted_keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .map(|map| map.keys().map(String::as_str).collect())
        .unwrap_or_default();
    keys.sort_unstable();
    keys
}

/// The `page_setup` value of every entry in a stored undo or redo list, in list order.
fn page_setup_entries(sets: &Value) -> Result<Vec<Value>, String> {
    let entries = sets.as_array().ok_or("the history is not a list")?;
    entries
        .iter()
        .map(|entry| {
            entry
                .get(PAGE_SETUP)
                .cloned()
                .ok_or_else(|| "a history entry has no page_setup key".to_owned())
        })
        .collect()
}

/// Checks a stored document or draft at version 37: the current setup, and the setup of every undo
/// and redo entry.
fn assert_page_setup_states(label: &str, raw: &Value) -> TestResult {
    assert_eq!(
        raw["format_version"], 37,
        "{label}: the file must be version 37"
    );
    let current = &raw["document"]["page_setup"];
    assert_eq!(
        sorted_keys(current),
        SETUP_KEYS,
        "{label}: the setup must hold exactly the stored fields, with no orientation"
    );
    assert_eq!(current, &stored_c(), "{label}: the current setup");
    assert_eq!(
        page_setup_entries(&raw["history"]["undo"])?,
        expected_undo(),
        "{label}: the undo entries"
    );
    assert_eq!(
        page_setup_entries(&raw["history"]["redo"])?,
        expected_redo(),
        "{label}: the redo entries"
    );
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
            Kind::Document => self.root.path().join("documents/page-setup.json"),
            Kind::Draft => self.root.path().join("drafts/page-setup.json"),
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
        let value = serde_json::from_slice(&fs::read(self.path(kind))?)?;
        Ok(value)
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
fn v37_writes_page_setup_on_the_document_and_every_history_state() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&setup_document(Unrelated::Image)?)?;
    assert_page_setup_states("document", &store.read(Kind::Document)?)?;
    assert_page_setup_states("draft", &store.read(Kind::Draft)?)?;
    Ok(())
}

#[test]
fn saved_page_setups_round_trip_and_undo_redo_replay_them() -> TestResult {
    let store = Store::new()?;
    let document = setup_document(Unrelated::Image)?;
    store.save_with_draft(&document)?;
    let mut loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the saved document is missing")?;
    assert_eq!(
        loaded, document,
        "a saved page setup must load with its history"
    );
    assert_eq!(
        (loaded.undo_depth(), loaded.redo_depth()),
        (5, 1),
        "the loaded history must match the saved one"
    );

    let mut undone = Vec::new();
    for _ in 0..5 {
        loaded.undo()?;
        undone.push(loaded.page_setup().copied());
    }
    assert_eq!(
        undone,
        [None, Some(SETUP_B), Some(SETUP_A), Some(SETUP_A), None],
        "each undo must restore the page setup from before the change it reverts"
    );

    let mut redone = Vec::new();
    for _ in 0..6 {
        loaded.redo()?;
        redone.push(loaded.page_setup().copied());
    }
    assert_eq!(
        redone,
        [
            Some(SETUP_A),
            Some(SETUP_A),
            Some(SETUP_B),
            None,
            Some(SETUP_C),
            Some(SETUP_D),
        ],
        "each redo must reapply the page setup of the change it restores"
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
fn removing_the_page_setup_key_is_refused_at_every_location_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&setup_document(Unrelated::Image)?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for location in HOLDERS {
            let mut value = stored.clone();
            let removed = holder_mut(&mut value, location)?.remove(PAGE_SETUP);
            assert!(
                removed.is_some(),
                "{location} must hold a page_setup key before the case removes it"
            );
            store.assert_refused(
                &format!("{kind:?} without page_setup at {location}"),
                kind,
                &value,
                PAGE_SETUP,
            )?;
        }
    }
    Ok(())
}

#[test]
fn invalid_stored_page_setups_are_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&setup_document(Unrelated::Image)?)?;
    for kind in KINDS {
        let stored = store.read(kind)?;
        for invalid in Invalid::ALL {
            for location in SETUP_LOCATIONS {
                let (holder, key, new) = invalid.edit();
                let mut value = stored.clone();
                holder_mut(&mut value, &format!("{location}{holder}"))?.insert(key.to_owned(), new);
                store.assert_refused(
                    &format!("{kind:?} {invalid:?} at {location}"),
                    kind,
                    &value,
                    invalid.needle(),
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn versions_below_32_forbid_the_page_setup_key_untouched() -> TestResult {
    // Version 30 cannot keep orientation keys, and its checks refuse them before the page setup
    // key, so its base drops them. Version 7 cannot hold images, so its base has none.
    let cases = [
        (31, Unrelated::Image),
        (30, Unrelated::Image),
        (7, Unrelated::Title),
    ];
    for (version, unrelated) in cases {
        let store = Store::new()?;
        store.save_with_draft(&setup_document(unrelated)?)?;
        for kind in KINDS {
            let base = downgraded(store.read(kind)?, version);
            for location in HOLDERS {
                let mut value = base.clone();
                holder_mut(&mut value, location)?.insert(PAGE_SETUP.to_owned(), Value::Null);
                store.assert_refused(
                    &format!("version {version} {kind:?} with page_setup at {location}"),
                    kind,
                    &value,
                    PAGE_SETUP,
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn v31_document_loads_without_page_setup_and_archives_its_original_bytes() -> TestResult {
    let store = Store::new()?;
    let document = plain_document()?;
    store.repo.save(&document, None)?;
    let value = downgraded(store.read(Kind::Document)?, 31);
    let original = serde_json::to_vec_pretty(&value)?;
    fs::write(store.path(Kind::Document), &original)?;

    let loaded = store
        .repo
        .load(&store.id)?
        .ok_or("the version 31 document is missing")?;
    assert_eq!(
        loaded, document,
        "a version 31 document must load with no page setup and its history intact"
    );
    assert_eq!(
        loaded.page_setup(),
        None,
        "a version 31 document has no page setup"
    );
    assert_eq!(
        fs::read(store.path(Kind::Document))?,
        original,
        "reading must not rewrite the version 31 file"
    );

    store.repo.save(&loaded, Some(loaded.revision()))?;
    let archived = store.repo.migrated_path(&store.id, 31);
    assert!(
        archived.is_file(),
        "the version 31 bytes must be archived before the first version 37 write, at {}",
        archived.display()
    );
    assert_eq!(
        fs::read(archived)?,
        original,
        "the archived copy must equal the original version 31 bytes"
    );
    let migrated = store.read(Kind::Document)?;
    assert_eq!(migrated["format_version"], 37);
    assert_eq!(
        migrated["document"]["page_setup"],
        Value::Null,
        "the version 37 write must hold a null page setup"
    );
    assert!(
        page_setup_entries(&migrated["history"]["undo"])?
            .iter()
            .all(Value::is_null),
        "every migrated undo entry must hold a null page setup"
    );

    let draft = draft_of(&loaded);
    store.repo.write_draft(&draft)?;
    store.repo.release_draft(&store.id);
    let draft_value = downgraded(store.read(Kind::Draft)?, 31);
    let draft_original = serde_json::to_vec_pretty(&draft_value)?;
    fs::write(store.path(Kind::Draft), &draft_original)?;
    assert_eq!(
        store.repo.claim_draft(&store.id)?,
        Some(Ok(draft)),
        "the version 31 draft must claim with no page setup"
    );
    store.repo.prepare_draft_for_recovery(
        &store.id,
        DraftRecoveryTarget::Original {
            base_revision: loaded.revision(),
        },
    )?;
    assert_eq!(
        fs::read(store.repo.migrated_draft_path(&store.id, 31))?,
        draft_original,
        "the version 31 draft bytes must be archived before recovery"
    );
    store.repo.release_draft(&store.id);
    Ok(())
}

#[test]
fn version_38_is_refused_untouched() -> TestResult {
    let store = Store::new()?;
    store.save_with_draft(&setup_document(Unrelated::Image)?)?;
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
