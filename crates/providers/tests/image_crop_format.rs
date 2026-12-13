//! Native version 37 image crop. Every image state, in the current, undo and redo lists of
//! documents and drafts, carries a nullable `crop` rectangle. Versions 30 to 36 forbid the key,
//! even as null and even in history, and read with no crop; the first version 40 write archives
//! their bytes first. Malformed crops and a version 41 file are refused, and each refused file
//! keeps its bytes.
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chemifree_application::{DocumentRepository, Draft, DraftRecoveryTarget};
use chemifree_domain::document::{Command, Document, DocumentId, ObjectId, Point};
use chemifree_domain::image::{Image, ImageCrop, ImageSize, PngCache};
use chemifree_domain::scene::DeleteMode;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::{FileDocumentRepository, MAX_DOCUMENT_BYTES};
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type TestResult = Result<(), Box<dyn Error>>;
/// A stored crop as (x, y, width, height) in stored PNG pixels; `None` is null.
type Crop = Option<[u64; 4]>;

/// The stored PNG of the cropped fixture: four pixels across and two down.
const PIXEL_WIDTH: u32 = 4;
const PIXEL_HEIGHT: u32 = 2;
/// The first crop: the two middle columns, as (x, y, width, height).
const CROP_A: [u32; 4] = [1, 0, 2, 2];
/// The second crop: the three left pixels of the top row.
const CROP_B: [u32; 4] = [0, 0, 3, 1];
/// A large stored PNG and a crop with four-digit numbers.
const LARGE_WIDTH: u32 = 2048;
const LARGE_HEIGHT: u32 = 512;
const LARGE_CROP: [u32; 4] = [1000, 100, 1000, 300];

const CROP_REQUIRED: &str = "Image crop is required";
const CROP_FORBIDDEN: &str = "Image crop is forbidden in v1–36";
const CROP_INVALID: &str = "Image crop needs whole-pixel";
const VERSION_41: &str = "version 41";
const VERSION_LIST_END: &str = "36, 37, 38, 39, and 40";

fn document_id() -> Result<DocumentId, Box<dyn Error>> {
    DocumentId::parse("image-native")
        .ok_or_else(|| "image-native is not a document identifier".into())
}

fn object(serial: u32) -> Result<ObjectId, Box<dyn Error>> {
    ObjectId::from_serial(serial).ok_or_else(|| format!("object serial {serial} is zero").into())
}

/// The crop rectangle of the given (x, y, width, height).
fn image_crop([x, y, width, height]: [u32; 4]) -> ImageCrop {
    ImageCrop {
        x,
        y,
        width,
        height,
    }
}

/// The JSON object a version 40 file stores for the crop (x, y, width, height).
fn crop_json([x, y, width, height]: [u32; 4]) -> Value {
    json!({"x": x, "y": y, "width": width, "height": height})
}

/// A transparent `width` x `height` RGBA PNG, as the base64 text a document stores.
fn png_base64(width: u32, height: u32) -> Result<String, Box<dyn Error>> {
    let pixels = usize::try_from(width)? * usize::try_from(height)? * 4;
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&vec![0; pixels])?;
        writer.finish()?;
    }
    Ok(STANDARD.encode(bytes))
}

/// An image of the `width` x `height` PNG at a fixed place, with identity orientation and no crop.
fn image_of(width: u32, height: u32) -> Result<Image, Box<dyn Error>> {
    let mut cache = PngCache::default();
    let asset = cache.decode(&png_base64(width, height)?, &EmbeddedPngDecoder)?;
    let image = Image::new(asset, Point::new(-10., 20.)?, ImageSize::new(30., 40.)?)?;
    Ok(image)
}

/// A document holding one image object, `s2`, with no crop.
fn image_document(width: u32, height: u32) -> Result<Document, Box<dyn Error>> {
    let mut document = Document::new(document_id()?, "Image")?;
    document.apply(&[Command::AddImage {
        image: image_of(width, height)?,
        parent: None,
        index: None,
    }])?;
    Ok(document)
}

/// The image of `image_document` cropped to A and then to B, with the second crop undone. The
/// current image holds A; the undo list holds the addition and A; the redo list holds B.
fn cropped_document() -> Result<Document, Box<dyn Error>> {
    let mut document = image_document(PIXEL_WIDTH, PIXEL_HEIGHT)?;
    for crop in [CROP_A, CROP_B] {
        document.apply(&[Command::SetImageCrop {
            object: object(2)?,
            crop: Some(image_crop(crop)),
        }])?;
    }
    document.undo()?;
    Ok(document)
}

/// The image added and then deleted: the current state holds no image, and the image states
/// survive only in the undo list.
fn history_only_document() -> Result<Document, Box<dyn Error>> {
    let mut document = image_document(PIXEL_WIDTH, PIXEL_HEIGHT)?;
    document.apply(&[Command::DeleteObjects {
        objects: vec![object(2)?],
        mode: DeleteMode::Subtree,
    }])?;
    Ok(document)
}

/// An image document with one `LARGE_WIDTH` x `LARGE_HEIGHT` image, cropped when `crop` is given.
fn large_image_document(crop: Option<[u32; 4]>) -> Result<Document, Box<dyn Error>> {
    let mut document = image_document(LARGE_WIDTH, LARGE_HEIGHT)?;
    if let Some(values) = crop {
        document.apply(&[Command::SetImageCrop {
            object: object(2)?,
            crop: Some(image_crop(values)),
        }])?;
    }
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

/// Applies `edit` to every image state at any depth.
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

/// Removes `key` from every object at any depth.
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

/// Sets the `crop` key of every image state under the JSON pointer `section` to `crop`, or removes
/// the key when `crop` is `None`. The section must hold an image state, or the case proves nothing.
fn replace_crop(value: &mut Value, section: &str, crop: Option<Value>) -> TestResult {
    let target = value
        .pointer_mut(section)
        .ok_or_else(|| format!("no {section} section"))?;
    if image_states(target).is_empty() {
        return Err(format!("the {section} section holds no image state").into());
    }
    alter_images(target, &|state| match &crop {
        Some(crop) => {
            state.insert("crop".to_owned(), crop.clone());
        }
        None => {
            state.remove("crop");
        }
    });
    Ok(())
}

/// Rewrites a version 40 file as `version` (30 to 36): drops the keys that version forbids, then
/// sets the version. The fixtures hold no graphic, so the arrow and style keys never occur.
fn downgrade(value: &mut Value, version: u32) {
    alter_images(value, &|state| {
        state.remove("crop");
    });
    if version < 32 {
        remove_key(value, "page_setup");
    }
    if version < 31 {
        alter_images(value, &|state| {
            state.remove("orientation");
        });
    }
    value["format_version"] = json!(version);
}

/// The crop of an image state: `None` for null, otherwise the four numbers of an object with
/// exactly the keys `x`, `y`, `width` and `height`.
fn crop_of(state: &Map<String, Value>) -> Result<Crop, String> {
    match state.get("crop") {
        Some(Value::Null) => Ok(None),
        Some(Value::Object(crop)) => {
            let mut keys: Vec<&str> = crop.keys().map(String::as_str).collect();
            keys.sort_unstable();
            if keys != ["height", "width", "x", "y"] {
                return Err(format!("crop keys are {keys:?}"));
            }
            let number = |key: &str| {
                crop.get(key)
                    .and_then(Value::as_u64)
                    .ok_or_else(|| format!("crop {key} is not an unsigned integer"))
            };
            Ok(Some([
                number("x")?,
                number("y")?,
                number("width")?,
                number("height")?,
            ]))
        }
        other => Err(format!("an image state has crop {other:?}")),
    }
}

/// The crop of every current image object, in stored order.
fn current_crops(raw: &Value) -> Result<Vec<(&str, Crop)>, String> {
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
            found.push((id, crop_of(state)?));
        }
    }
    Ok(found)
}

/// Every image state in a list of change sets, as (object identifier, side, crop), sorted. The side
/// is `before` or `after`; a null or absent side holds no state.
fn history_crops(sets: &Value) -> Result<Vec<(&str, &'static str, Crop)>, String> {
    let mut found = Vec::new();
    for set in sets.as_array().ok_or("the history is not a list")? {
        for change in set["objects"]
            .as_array()
            .ok_or("a change set has no object list")?
        {
            let id = change["id"].as_str().ok_or("an object change has no id")?;
            for (side, state) in [("before", &change["before"]), ("after", &change["after"])] {
                if let Some(state) = state.as_object() {
                    found.push((id, side, crop_of(state)?));
                }
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The undo list of `cropped_document`, sorted: the addition's state, then A's before and after.
fn expected_undo() -> [(&'static str, &'static str, Crop); 3] {
    let mut expected = [
        ("s2", "after", None),
        ("s2", "after", Some(CROP_A.map(u64::from))),
        ("s2", "before", None),
    ];
    expected.sort();
    expected
}

/// The redo list of `cropped_document`, sorted: B's before (A) and after (B).
fn expected_redo() -> [(&'static str, &'static str, Crop); 2] {
    let mut expected = [
        ("s2", "before", Some(CROP_A.map(u64::from))),
        ("s2", "after", Some(CROP_B.map(u64::from))),
    ];
    expected.sort();
    expected
}

/// Checks one stored file of `cropped_document`: six image states (one current, three undo and two
/// redo), each with a `crop` key, and the expected crops in each list.
fn assert_crops(label: &str, raw: &Value) -> TestResult {
    let states = image_states(raw);
    assert_eq!(
        states.len(),
        6,
        "{label}: expected 1 current, 3 undo and 2 redo image states"
    );
    for state in states {
        crop_of(state)?;
    }
    assert_eq!(
        current_crops(raw)?,
        [("s2", Some(CROP_A.map(u64::from)))],
        "{label}: current crops"
    );
    assert_eq!(
        history_crops(&raw["history"]["undo"])?,
        expected_undo(),
        "{label}: undo crops"
    );
    assert_eq!(
        history_crops(&raw["history"]["redo"])?,
        expected_redo(),
        "{label}: redo crops"
    );
    Ok(())
}

/// Checks that every image state of `raw` carries `crop` null.
fn assert_crops_null(label: &str, raw: &Value) -> TestResult {
    let states = image_states(raw);
    assert!(
        !states.is_empty(),
        "{label}: the file must hold image states"
    );
    for state in states {
        assert_eq!(
            crop_of(state)?,
            None,
            "{label}: every image state must carry crop null"
        );
    }
    Ok(())
}

/// Checks that the refusal `message` names every needle.
fn assert_message(name: &str, message: &str, needles: &[&str]) {
    for &needle in needles {
        assert!(
            message.contains(needle),
            "{name}: expected {needle:?} in the refusal {message:?}"
        );
    }
}

/// Writes `value` as the document file and checks that loading refuses it, with every needle in
/// the message, and that the refused file keeps the bytes it was given.
fn assert_document_refused(
    name: &str,
    repo: &FileDocumentRepository,
    root: &Path,
    id: &DocumentId,
    value: &Value,
    needles: &[&str],
) -> TestResult {
    let bytes = serde_json::to_vec(value)?;
    fs::write(document_path(root), &bytes)?;
    let Err(error) = repo.load(id) else {
        return Err(format!("{name}: a refused document loaded").into());
    };
    assert_message(name, &error.to_string(), needles);
    assert_eq!(
        fs::read(document_path(root))?,
        bytes,
        "{name}: loading must not rewrite the document file"
    );
    Ok(())
}

/// Writes `value` as the draft file and checks that claiming refuses it, with every needle in the
/// message, and that the refused draft keeps the bytes it was given.
fn assert_draft_refused(
    name: &str,
    repo: &FileDocumentRepository,
    root: &Path,
    id: &DocumentId,
    value: &Value,
    needles: &[&str],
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
    assert_message(name, &message, needles);
    assert_eq!(
        fs::read(draft_path(root))?,
        bytes,
        "{name}: claiming must not rewrite the draft file"
    );
    Ok(())
}

#[test]
fn v37_writes_the_crop_on_every_current_and_history_image_state() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = cropped_document()?;
    repo.save(&document, None)?;
    let raw = read_json(&document_path(root.path()))?;
    assert_eq!(raw["format_version"], 40);
    assert_crops("document", &raw)?;
    assert_eq!(repo.load(document.id())?, Some(document.clone()));

    write_draft_of(&repo, &document)?;
    let raw_draft = read_json(&draft_path(root.path()))?;
    assert_eq!(raw_draft["format_version"], 40);
    assert_crops("draft", &raw_draft)?;
    assert_eq!(
        repo.claim_draft(document.id())?,
        Some(Ok(draft_of(&document)))
    );
    repo.release_draft(document.id());
    Ok(())
}

#[test]
fn v37_refuses_a_malformed_crop_in_any_state_untouched() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = cropped_document()?;
    repo.save(&document, None)?;
    write_draft_of(&repo, &document)?;
    let saved = read_json(&document_path(root.path()))?;
    let saved_draft = read_json(&draft_path(root.path()))?;
    // Each row names the rule that refuses it: a missing or extra key, the number parser for a
    // value that is not a non-negative integer, or the domain for a rectangle outside the PNG.
    let malformed: [(&str, Option<Value>, &[&str]); 10] = [
        ("crop key removed", None, &[CROP_REQUIRED]),
        (
            "crop without height",
            Some(json!({"x": 1, "y": 0, "width": 2})),
            &[CROP_REQUIRED],
        ),
        (
            "crop with an extra key",
            Some(json!({"x": 1, "y": 0, "width": 2, "height": 2, "extra": 1})),
            &[CROP_REQUIRED],
        ),
        ("crop as text", Some(json!("1,0,2,2")), &[CROP_REQUIRED]),
        (
            "negative x",
            Some(json!({"x": -1, "y": 0, "width": 2, "height": 2})),
            &[],
        ),
        (
            "fractional x",
            Some(json!({"x": 0.5, "y": 0, "width": 2, "height": 2})),
            &[],
        ),
        (
            "text x",
            Some(json!({"x": "1", "y": 0, "width": 2, "height": 2})),
            &[],
        ),
        (
            "zero width",
            Some(json!({"x": 1, "y": 0, "width": 0, "height": 2})),
            &[CROP_INVALID],
        ),
        (
            "crop past the right edge",
            Some(json!({"x": 2, "y": 0, "width": 3, "height": 2})),
            &[CROP_INVALID],
        ),
        (
            "whole PNG as a crop",
            Some(json!({"x": 0, "y": 0, "width": 4, "height": 2})),
            &[CROP_INVALID],
        ),
    ];
    let scopes: [(&str, &str); 4] = [
        ("every list", ""),
        ("current", "/document"),
        ("undo", "/history/undo"),
        ("redo", "/history/redo"),
    ];
    for (scope, section) in scopes {
        for (name, crop, needles) in &malformed {
            let label = format!("{name} in the {scope}");
            let mut value = saved.clone();
            replace_crop(&mut value, section, crop.clone())?;
            assert_document_refused(
                &format!("document: {label}"),
                &repo,
                root.path(),
                document.id(),
                &value,
                needles,
            )?;
            let mut draft_value = saved_draft.clone();
            replace_crop(&mut draft_value, section, crop.clone())?;
            assert_draft_refused(
                &format!("draft: {label}"),
                &repo,
                root.path(),
                document.id(),
                &draft_value,
                needles,
            )?;
        }
    }
    // The untouched files load last, so each refusal above comes from its own edit.
    fs::write(document_path(root.path()), serde_json::to_vec(&saved)?)?;
    assert_eq!(
        repo.load(document.id())?,
        Some(document.clone()),
        "the untouched document must load"
    );
    fs::write(draft_path(root.path()), serde_json::to_vec(&saved_draft)?)?;
    assert_eq!(
        repo.claim_draft(document.id())?,
        Some(Ok(draft_of(&document))),
        "the untouched draft must be claimed"
    );
    repo.release_draft(document.id());
    Ok(())
}

#[test]
fn v36_to_v30_forbid_the_crop_key_even_as_null_and_even_in_history() -> TestResult {
    let scopes = [
        (
            "a current image",
            image_document(PIXEL_WIDTH, PIXEL_HEIGHT)?,
            "/document",
        ),
        ("a history-only image", history_only_document()?, "/history"),
    ];
    for (scope, document, section) in scopes {
        let root = tempfile::tempdir()?;
        let repo = FileDocumentRepository::new(root.path());
        repo.save(&document, None)?;
        write_draft_of(&repo, &document)?;
        let saved = read_json(&document_path(root.path()))?;
        let saved_draft = read_json(&draft_path(root.path()))?;
        for version in [36, 31, 30] {
            let mut base = saved.clone();
            downgrade(&mut base, version);
            let mut base_draft = saved_draft.clone();
            downgrade(&mut base_draft, version);
            // The downgraded files load first, so each refusal below comes from its crop key alone.
            fs::write(document_path(root.path()), serde_json::to_vec(&base)?)?;
            assert!(
                repo.load(document.id())?.is_some(),
                "version {version} with {scope}: the downgraded document must load"
            );
            fs::write(draft_path(root.path()), serde_json::to_vec(&base_draft)?)?;
            assert!(
                matches!(repo.claim_draft(document.id())?, Some(Ok(_))),
                "version {version} with {scope}: the downgraded draft must be claimed"
            );
            repo.release_draft(document.id());
            for crop in [Value::Null, crop_json(CROP_A)] {
                let label = format!("version {version} with {scope} and crop {crop}");
                let mut value = base.clone();
                replace_crop(&mut value, section, Some(crop.clone()))?;
                assert_document_refused(
                    &format!("document: {label}"),
                    &repo,
                    root.path(),
                    document.id(),
                    &value,
                    &[CROP_FORBIDDEN],
                )?;
                let mut draft_value = base_draft.clone();
                replace_crop(&mut draft_value, section, Some(crop))?;
                assert_draft_refused(
                    &format!("draft: {label}"),
                    &repo,
                    root.path(),
                    document.id(),
                    &draft_value,
                    &[CROP_FORBIDDEN],
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn v36_to_v30_files_read_with_null_crop_and_archive_before_the_first_v37_write() -> TestResult {
    for version in [36, 31, 30] {
        let root = tempfile::tempdir()?;
        let repo = FileDocumentRepository::new(root.path());
        let document = image_document(PIXEL_WIDTH, PIXEL_HEIGHT)?;
        repo.save(&document, None)?;
        let mut value = read_json(&document_path(root.path()))?;
        downgrade(&mut value, version);
        let original = serde_json::to_vec_pretty(&value)?;
        fs::write(document_path(root.path()), &original)?;

        let loaded = repo
            .load(document.id())?
            .ok_or("the downgraded document is missing")?;
        assert_eq!(
            loaded, document,
            "version {version}: an image without a crop key must read with crop null"
        );
        assert_eq!(
            fs::read(document_path(root.path()))?,
            original,
            "version {version}: reading must not rewrite the file"
        );

        repo.save(&loaded, Some(loaded.revision()))?;
        let archive = repo.migrated_path(document.id(), version);
        assert!(
            archive.exists(),
            "version {version}: the original was not archived before the first version 40 write"
        );
        assert_eq!(
            fs::read(archive)?,
            original,
            "version {version}: the archived bytes must be the original file"
        );
        let migrated = read_json(&document_path(root.path()))?;
        assert_eq!(migrated["format_version"], 40);
        assert_crops_null(&format!("version {version} after migration"), &migrated)?;

        write_draft_of(&repo, &loaded)?;
        let mut draft_value = read_json(&draft_path(root.path()))?;
        downgrade(&mut draft_value, version);
        let draft_original = serde_json::to_vec_pretty(&draft_value)?;
        fs::write(draft_path(root.path()), &draft_original)?;
        assert_eq!(
            repo.claim_draft(loaded.id())?,
            Some(Ok(draft_of(&loaded))),
            "version {version}: the draft must read with crop null"
        );
        repo.prepare_draft_for_recovery(
            loaded.id(),
            DraftRecoveryTarget::Original {
                base_revision: loaded.revision(),
            },
        )?;
        let draft_archive = repo.migrated_draft_path(loaded.id(), version);
        assert!(
            draft_archive.exists(),
            "version {version}: the draft was not archived before recovery"
        );
        assert_eq!(
            fs::read(draft_archive)?,
            draft_original,
            "version {version}: the archived draft bytes must be the original file"
        );
        repo.release_draft(loaded.id());
    }
    Ok(())
}

#[test]
fn version_41_is_refused_untouched_with_the_version_list_ending_36_37_38_39_and_40() -> TestResult {
    let root = tempfile::tempdir()?;
    let repo = FileDocumentRepository::new(root.path());
    let document = cropped_document()?;
    repo.save(&document, None)?;
    write_draft_of(&repo, &document)?;

    let mut value = read_json(&document_path(root.path()))?;
    value["format_version"] = json!(41);
    assert_document_refused(
        "document as version 41",
        &repo,
        root.path(),
        document.id(),
        &value,
        &[VERSION_41, VERSION_LIST_END],
    )?;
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

    let mut draft_value = read_json(&draft_path(root.path()))?;
    draft_value["format_version"] = json!(41);
    assert_draft_refused(
        "draft as version 41",
        &repo,
        root.path(),
        document.id(),
        &draft_value,
        &[VERSION_41, VERSION_LIST_END],
    )?;
    Ok(())
}

#[test]
fn cropped_images_are_admitted_within_their_persistence_weight() -> TestResult {
    for crop in [None, Some(LARGE_CROP)] {
        let root = tempfile::tempdir()?;
        let repo = FileDocumentRepository::new(root.path());
        let document = large_image_document(crop)?;
        repo.save(&document, None)?;
        let bytes = fs::read(document_path(root.path()))?;
        let weight = document.persistence_weight();
        assert!(
            bytes.len() <= weight,
            "crop {crop:?}: {} written bytes exceed the persistence weight {weight}",
            bytes.len()
        );
        assert!(
            u64::try_from(weight)? < MAX_DOCUMENT_BYTES,
            "crop {crop:?}: the persistence weight {weight} reaches the document limit"
        );
        assert_eq!(repo.load(document.id())?, Some(document));
    }
    Ok(())
}
