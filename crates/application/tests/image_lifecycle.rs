//! Image lifecycle (P36 S6): one image through a mirror, a quarter turn, a crop, grouping, reordering,
//! ungrouping, undo and redo, save and reopen, export and crash recovery, all through the operation
//! boundary. Each step checks the image's bytes, crop, orientation, box and scene order, so a step
//! that changes one of them fails where it happens. The wire helpers are in `support/image_wire.rs`.

use std::fs;

use serde_json::{Value, json};

#[path = "support/image_wire.rs"]
mod image_wire;

use image_wire::{
    App, FORMAT_VERSION, NOTICE, PNG, PNG_SIGNATURE, TestResult, add_image_command, app,
    assert_point, call, content_bytes, content_of, create, crop_command, export, history, id_of,
    line_command, point_of, revision_of, snapshot, transact,
};

/// The document that undo and redo are compared by: the document of a snapshot without its revision
/// and selection, which undo and redo change along with the content.
fn state(application: &App, id: &str) -> TestResult<Value> {
    let mut document = snapshot(application, id)?["document"].clone();
    let fields = document
        .as_object_mut()
        .ok_or("the snapshot has no document object")?;
    fields.remove("revision");
    fields.remove("selection");
    Ok(document)
}

/// Applies `commands` as one transaction, which must be applied. Records the document that it leaves
/// in `states` and returns that document.
fn step(
    application: &App,
    id: &str,
    commands: Value,
    states: &mut Vec<Value>,
) -> TestResult<Value> {
    let reply = transact(application, id, commands)?;
    if reply["outcome"] != "ok" {
        return Err(format!("the transaction was refused: {reply}").into());
    }
    let document = state(application, id)?;
    states.push(document.clone());
    Ok(document)
}

/// How many entries of an export reply's `loss_report` name the hidden-pixel notice.
fn notices(reply: &Value) -> TestResult<usize> {
    let losses = reply["loss_report"]
        .as_array()
        .ok_or_else(|| format!("the reply has no loss_report: {reply}"))?;
    Ok(losses
        .iter()
        .filter(|loss| loss["feature"] == NOTICE)
        .count())
}

/// The scene objects of `kind` in `document`, a document of a snapshot, in scene order.
fn objects_of_kind<'a>(document: &'a Value, kind: &str) -> TestResult<Vec<&'a Value>> {
    let objects = document["scene"]["objects"]
        .as_array()
        .ok_or("the document has no scene objects")?;
    Ok(objects
        .iter()
        .filter(|object| object["kind"] == kind)
        .collect())
}

/// The ids of the scene objects of `kind` in `document`, in scene order.
fn ids_of_kind(document: &Value, kind: &str) -> TestResult<Vec<String>> {
    objects_of_kind(document, kind)?
        .into_iter()
        .map(id_of)
        .collect()
}

/// The id of the only scene object of `kind` in `document`.
fn sole_id(document: &Value, kind: &str) -> TestResult<String> {
    match ids_of_kind(document, kind)?.as_slice() {
        [id] => Ok(id.clone()),
        found => Err(format!("expected one {kind} object, found {}", found.len()).into()),
    }
}

/// The scene object `object` in `document`.
fn object_in(document: &Value, object: &str) -> TestResult<Value> {
    document["scene"]["objects"]
        .as_array()
        .ok_or("the document has no scene objects")?
        .iter()
        .find(|candidate| candidate["id"] == object)
        .cloned()
        .ok_or_else(|| format!("the document has no object {object}").into())
}

/// The ids that a JSON array of strings holds, in order.
fn ids_in(list: &Value) -> TestResult<Vec<String>> {
    Ok(serde_json::from_value(list.clone())?)
}

/// The root ids of the scene in `document`, in drawing order.
fn roots_of(document: &Value) -> TestResult<Vec<String>> {
    ids_in(&document["scene"]["roots"])
}

/// The ids of the children of group `group` in `document`, in order.
fn children_of(document: &Value, group: &str) -> TestResult<Vec<String>> {
    ids_in(&object_in(document, group)?["children"])
}

/// The image fields that the lifecycle keeps: the bytes, crop, orientation, box and pixel size.
fn image_core(image: &Value) -> Value {
    json!({
        "data_base64": image["data_base64"],
        "crop": image["crop"],
        "orientation": image["orientation"],
        "origin": image["origin"],
        "size_pt": image["size_pt"],
        "pixel_width": image["pixel_width"],
        "pixel_height": image["pixel_height"],
    })
}

/// Asserts that image `image` in `document` still has the lifecycle fields `core`, with `message` as
/// the failure text.
fn assert_image_unchanged(
    document: &Value,
    image: &str,
    core: &Value,
    message: &str,
) -> TestResult {
    assert_eq!(&image_core(&object_in(document, image)?), core, "{message}");
    Ok(())
}

/// One transaction that moves `object` to `index` among its siblings, which must be applied.
fn reorder(
    application: &App,
    id: &str,
    object: &str,
    index: usize,
    states: &mut Vec<Value>,
) -> TestResult<Value> {
    step(
        application,
        id,
        json!([{"op": "reorder", "object": object, "index": index}]),
        states,
    )
}

/// Asserts that `image` holds the test PNG unchanged, with the given orientation and crop (JSON, null
/// for none), in a box at `origin` and of `size` pt.
fn assert_image(
    image: &Value,
    label: &str,
    orientation: Value,
    crop: Value,
    origin: (f64, f64),
    size: (f64, f64),
) -> TestResult {
    assert_eq!(image["data_base64"], PNG, "{label}: the stored PNG bytes");
    assert_eq!(image["pixel_width"], 4, "{label}: the PNG is 4 pixels wide");
    assert_eq!(
        image["pixel_height"], 2,
        "{label}: the PNG is 2 pixels high"
    );
    assert_eq!(
        image["orientation"], orientation,
        "{label}: the orientation"
    );
    assert_eq!(image["crop"], crop, "{label}: the crop");
    assert_point(
        &format!("{label}: the origin"),
        point_of(&image["origin"])?,
        origin,
    );
    assert_point(
        &format!("{label}: the size"),
        point_of(&image["size_pt"])?,
        size,
    );
    Ok(())
}

/// The `transform_selection` command that applies `transform` to image `image` about the page origin.
fn transform_command(image: &str, transform: Value) -> Value {
    json!({
        "op": "transform_selection",
        "selection": {"objects": [image]},
        "pivot": {"x": 0, "y": 0},
        "transform": transform,
    })
}

/// A new document with a molecule (C and O), an image of 40 x 20 pt at origin (60, 0) and a line from
/// (0, 40) to (30, 40) pt, added in three transactions. Records the state after `create` and after each
/// transaction in `states`. Returns the document, instance, image and line ids.
fn drawing(
    application: &App,
    states: &mut Vec<Value>,
) -> TestResult<(String, String, String, String)> {
    let id = create(application)?;
    states.push(state(application, &id)?);
    let molecule = step(
        application,
        &id,
        json!([
            {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}},
            {"op": "add_atom", "element": "O", "position": {"x": 20, "y": 0},
             "bond_to": {"atom": "$0", "order": "single"}},
        ]),
        states,
    )?;
    let instance = sole_id(&molecule, "instance")?;
    assert_eq!(
        roots_of(&molecule)?,
        [instance.as_str()],
        "the molecule is the only root"
    );

    let with_image = step(
        application,
        &id,
        json!([add_image_command((60.0, 0.0), (40.0, 20.0))]),
        states,
    )?;
    let image = sole_id(&with_image, "image")?;
    assert_eq!(
        roots_of(&with_image)?,
        [instance.as_str(), image.as_str()],
        "the image follows the molecule"
    );
    assert_image(
        &object_in(&with_image, &image)?,
        "the new image",
        json!({"quarter_turns": 0, "reflected": false}),
        Value::Null,
        (60.0, 0.0),
        (40.0, 20.0),
    )?;

    let drawn = step(
        application,
        &id,
        json!([line_command((0.0, 40.0), (30.0, 40.0))]),
        states,
    )?;
    let line = sole_id(&drawn, "graphic")?;
    assert_eq!(
        roots_of(&drawn)?,
        [instance.as_str(), image.as_str(), line.as_str()],
        "the line is the last root"
    );
    assert_eq!(
        object_in(&drawn, &image)?["parent"],
        Value::Null,
        "the image is a root"
    );
    Ok((id, instance, image, line))
}

/// Mirrors image `image`, turns it a quarter turn clockwise and crops it to the stored pixels x 1 to 3
/// and y 0 to 2, one transaction each, and records each state in `states`. The boxes follow from the
/// transform oracles in `image_transform_plan.rs`: a mirror sends x to -x, and a quarter turn sends
/// (x, y) to (-y, x) and takes the componentwise minimum as the new origin. The crop keeps 10 pt per
/// pixel and the kept pixels in place: under the mirror and turn it shows displayed x 0 to 2 and y 1 to
/// 3, so the origin moves down by 10 pt.
fn orient_and_crop(
    application: &App,
    id: &str,
    image: &str,
    states: &mut Vec<Value>,
) -> TestResult {
    let mirrored = step(
        application,
        id,
        json!([transform_command(
            image,
            json!({"type": "reflect_vertical"})
        )]),
        states,
    )?;
    assert_image(
        &object_in(&mirrored, image)?,
        "after the mirror",
        json!({"quarter_turns": 0, "reflected": true}),
        Value::Null,
        (-100.0, 0.0),
        (40.0, 20.0),
    )?;

    let turned = step(
        application,
        id,
        json!([transform_command(
            image,
            json!({"type": "rotate", "degrees": 90})
        )]),
        states,
    )?;
    assert_image(
        &object_in(&turned, image)?,
        "after the quarter turn",
        json!({"quarter_turns": 1, "reflected": true}),
        Value::Null,
        (-20.0, -100.0),
        (20.0, 40.0),
    )?;

    let cropped = step(
        application,
        id,
        json!([crop_command(
            image,
            json!({"x": 1, "y": 0, "width": 2, "height": 2})
        )]),
        states,
    )?;
    assert_image(
        &object_in(&cropped, image)?,
        "after the crop",
        json!({"quarter_turns": 1, "reflected": true}),
        json!({"x": 1, "y": 0, "width": 2, "height": 2}),
        (-20.0, -90.0),
        (20.0, 20.0),
    )
}

/// A drawing whose image is oriented, cropped and sent to the back, saved nowhere, with the store
/// directory that holds it and the snapshot taken after the last edit.
struct OrientedCroppedImage {
    directory: tempfile::TempDir,
    application: App,
    id: String,
    instance: String,
    image: String,
    line: String,
    before: Value,
    revision: u64,
}

/// Builds the `drawing`, runs `orient_and_crop` on its image, reorders the image to root index 0 and
/// takes the snapshot.
fn oriented_cropped_image_sent_to_back() -> TestResult<OrientedCroppedImage> {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let mut states = Vec::new();
    let (id, instance, image, line) = drawing(&application, &mut states)?;
    orient_and_crop(&application, &id, &image, &mut states)?;
    reorder(&application, &id, &image, 0, &mut states)?;
    let before = snapshot(&application, &id)?;
    let revision = revision_of(&before)?;
    Ok(OrientedCroppedImage {
        directory,
        application,
        id,
        instance,
        image,
        line,
        before,
        revision,
    })
}

/// Asserts the final state of the oriented, cropped image sent to the back: `assert_image` with its
/// orientation, crop, box, and the roots in the order image, instance, line.
fn assert_oriented_cropped(
    document: &Value,
    image: &str,
    instance: &str,
    line: &str,
    label: &str,
) -> TestResult {
    assert_image(
        &object_in(document, image)?,
        label,
        json!({"quarter_turns": 1, "reflected": true}),
        json!({"x": 1, "y": 0, "width": 2, "height": 2}),
        (-20.0, -90.0),
        (20.0, 20.0),
    )?;
    assert_eq!(
        roots_of(document)?,
        [image, instance, line],
        "{label}: the image keeps its root index"
    );
    Ok(())
}

/// Checks the SVG of the cropped image: its one nested `svg` shows the crop as its view box, and its
/// only element is the stored PNG, unchanged.
fn assert_cropped_svg(markup: &str) -> TestResult {
    let document = roxmltree::Document::parse(markup)?;
    let root = document.root_element();
    let nested: Vec<roxmltree::Node> = document
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "svg" && *node != root)
        .collect();
    let [viewport] = nested.as_slice() else {
        return Err(format!("expected one nested svg, found {}", nested.len()).into());
    };
    let view_box = viewport
        .attribute("viewBox")
        .ok_or("the nested svg has no viewBox")?;
    let numbers = view_box
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<f64>, _>>()?;
    assert_eq!(
        numbers,
        [1.0, 0.0, 2.0, 2.0],
        "the view box is the crop: {view_box}"
    );
    let elements: Vec<roxmltree::Node> = viewport
        .children()
        .filter(|child| child.is_element())
        .collect();
    let [picture] = elements.as_slice() else {
        return Err("the nested svg does not hold exactly one element".into());
    };
    assert_eq!(
        picture.tag_name().name(),
        "image",
        "the viewport holds the picture"
    );
    let href = format!("data:image/png;base64,{PNG}");
    assert_eq!(
        picture.attribute(("http://www.w3.org/1999/xlink", "href")),
        Some(href.as_str()),
        "the picture is the stored PNG, unchanged"
    );
    Ok(())
}

/// One image through the whole lifecycle. The check after each step is described in the module comment.
#[test]
fn an_image_keeps_its_bytes_crop_orientation_box_and_order_through_the_whole_lifecycle()
-> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let mut states = Vec::new();
    let (id, instance, image, line) = drawing(&application, &mut states)?;
    orient_and_crop(&application, &id, &image, &mut states)?;
    let cropped = states.last().ok_or("no state was recorded")?;
    let core = image_core(&object_in(cropped, &image)?);

    let grouped = step(
        &application,
        &id,
        json!([{"op": "group", "objects": [image, line]}]),
        &mut states,
    )?;
    let group = sole_id(&grouped, "group")?;
    assert_eq!(
        roots_of(&grouped)?,
        [instance.as_str(), group.as_str()],
        "the group takes the place of its first member"
    );
    assert_eq!(
        children_of(&grouped, &group)?,
        [image.as_str(), line.as_str()],
        "the group holds its members in scene order"
    );
    assert_eq!(
        object_in(&grouped, &image)?["parent"],
        group.as_str(),
        "the image is in the group"
    );
    assert_image_unchanged(
        &grouped,
        &image,
        &core,
        "grouping keeps the image unchanged",
    )?;

    let inside_forward = reorder(&application, &id, &image, 1, &mut states)?;
    assert_eq!(
        children_of(&inside_forward, &group)?,
        [line.as_str(), image.as_str()],
        "the image moves forward inside the group"
    );
    assert_image_unchanged(
        &inside_forward,
        &image,
        &core,
        "reordering keeps the image unchanged",
    )?;

    let inside_back = reorder(&application, &id, &image, 0, &mut states)?;
    assert_eq!(
        children_of(&inside_back, &group)?,
        [image.as_str(), line.as_str()],
        "the image moves back inside the group"
    );
    assert_eq!(
        roots_of(&inside_back)?,
        [instance.as_str(), group.as_str()],
        "moving a child leaves the group at root index 1"
    );
    assert_image_unchanged(
        &inside_back,
        &image,
        &core,
        "reordering keeps the image unchanged",
    )?;

    let group_back = reorder(&application, &id, &group, 0, &mut states)?;
    assert_eq!(
        roots_of(&group_back)?,
        [group.as_str(), instance.as_str()],
        "the group moves back to root index 0"
    );
    assert_eq!(
        children_of(&group_back, &group)?,
        [image.as_str(), line.as_str()],
        "moving the group keeps its children"
    );

    let group_forward = reorder(&application, &id, &group, 1, &mut states)?;
    assert_eq!(
        roots_of(&group_forward)?,
        [instance.as_str(), group.as_str()],
        "the group moves forward to root index 1"
    );

    let ungrouped = step(
        &application,
        &id,
        json!([{"op": "ungroup", "group": group}]),
        &mut states,
    )?;
    assert_eq!(
        roots_of(&ungrouped)?,
        [instance.as_str(), image.as_str(), line.as_str()],
        "the members take the group's place, in order"
    );
    assert!(
        ids_of_kind(&ungrouped, "group")?.is_empty(),
        "ungrouping removes the group object"
    );
    assert_eq!(
        object_in(&ungrouped, &image)?["parent"],
        Value::Null,
        "the image is a root again"
    );
    assert_image_unchanged(
        &ungrouped,
        &image,
        &core,
        "ungrouping keeps the image unchanged",
    )?;

    let root_front = reorder(&application, &id, &image, 0, &mut states)?;
    assert_eq!(
        roots_of(&root_front)?,
        [image.as_str(), instance.as_str(), line.as_str()],
        "the image moves to root index 0"
    );
    assert_image_unchanged(
        &root_front,
        &image,
        &core,
        "reordering keeps the image unchanged",
    )?;
    assert_eq!(states.len(), 14, "the start and the 13 transactions");

    // Each undo reaches the state recorded before the step it undoes, down to the start; each redo
    // reaches the state recorded after its step, up to the end.
    for (undone, expected) in states.iter().rev().skip(1).enumerate() {
        history(&application, &id, "history.undo")?;
        assert_eq!(
            state(&application, &id)?,
            *expected,
            "after undo {}",
            undone + 1
        );
    }
    for (redone, expected) in states.iter().skip(1).enumerate() {
        history(&application, &id, "history.redo")?;
        assert_eq!(
            state(&application, &id)?,
            *expected,
            "after redo {}",
            redone + 1
        );
    }

    let revision = revision_of(&snapshot(&application, &id)?)?;
    let saved = call(
        &application,
        "document.save",
        json!({"document_id": id, "expected_revision": revision}),
    )?;
    assert_eq!(saved["outcome"], "ok", "{saved}");
    let stored: Value = serde_json::from_slice(&fs::read(
        directory
            .path()
            .join("documents")
            .join(format!("{id}.json")),
    )?)?;
    assert_eq!(
        stored["format_version"], FORMAT_VERSION,
        "the save writes format version 37"
    );

    let last = states.last().ok_or("no state was recorded")?;
    drop(application);
    let reopened = app(directory.path());
    assert_eq!(
        state(&reopened, &id)?,
        *last,
        "reopening the saved document restores its final state"
    );

    let svg = export(&reopened, &id, "svg", None)?;
    assert_eq!(svg["outcome"], "partial", "{svg}");
    assert_eq!(
        notices(&svg)?,
        1,
        "the SVG names the hidden pixels once: {svg}"
    );
    assert_cropped_svg(content_of(&svg)?)?;

    let pdf = export(&reopened, &id, "pdf", None)?;
    assert_eq!(pdf["outcome"], "partial", "{pdf}");
    assert_eq!(
        notices(&pdf)?,
        1,
        "the PDF names the hidden pixels once: {pdf}"
    );
    assert!(
        content_bytes(&pdf)?.starts_with(b"%PDF-"),
        "the PDF starts with its header"
    );

    let png = export(&reopened, &id, "png", None)?;
    assert_ne!(png["outcome"], "error", "{png}");
    assert_eq!(
        notices(&png)?,
        0,
        "a PNG keeps only the visible pixels: {png}"
    );
    assert!(
        content_bytes(&png)?.starts_with(&PNG_SIGNATURE),
        "the PNG starts with its signature"
    );
    Ok(())
}

/// A crash after an autosave with no save in between. The recovered image is the same object, in its
/// place, and the recovered history undoes the last reorder.
#[test]
fn a_recovered_draft_restores_the_oriented_cropped_image_in_its_place() -> TestResult {
    let OrientedCroppedImage {
        directory,
        application,
        id,
        instance,
        image,
        line,
        before,
        revision,
    } = oriented_cropped_image_sent_to_back()?;
    let drafted = application.autosave(&id, Some("image-lifecycle-autosave"))?;
    assert_eq!(
        drafted.session.draft_revision,
        Some(revision),
        "the draft holds the unsaved revision"
    );
    drop(application);

    let recovered_app = app(directory.path());
    let recovered = recovered_app.recover(&id, Some("image-lifecycle-recover"))?;
    let recovered_document = serde_json::to_value(&recovered.document)?;
    assert_eq!(
        recovered_document["scene"], before["document"]["scene"],
        "the recovered scene is the pre-crash scene"
    );
    assert_eq!(
        recovered.document.revision, revision,
        "the recovered revision is the pre-crash revision"
    );
    assert_oriented_cropped(
        &recovered_document,
        &image,
        &instance,
        &line,
        "the recovered image",
    )?;

    let undone = recovered_app.undo(
        &id,
        Some("image-lifecycle-undo"),
        recovered.document.revision,
    )?;
    assert_eq!(
        roots_of(&serde_json::to_value(&undone.document)?)?,
        [instance.as_str(), image.as_str(), line.as_str()],
        "the recovered history undoes the last reorder"
    );
    Ok(())
}

/// A regression check of observed behaviour, not of a contract rule: undo puts a deleted image back at
/// the root index it had when the delete ran, and redo deletes it again.
#[test]
fn undoing_a_delete_after_a_reorder_restores_the_image_at_its_index() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let mut states = Vec::new();
    let (id, instance, image, line) = drawing(&application, &mut states)?;
    step(
        &application,
        &id,
        json!([crop_command(
            &image,
            json!({"x": 1, "y": 0, "width": 2, "height": 2})
        )]),
        &mut states,
    )?;
    reorder(&application, &id, &image, 0, &mut states)?;
    let before = state(&application, &id)?;

    let deleted = step(
        &application,
        &id,
        json!([{"op": "delete_objects", "objects": [image], "mode": "subtree"}]),
        &mut states,
    )?;
    assert_eq!(
        roots_of(&deleted)?,
        [instance.as_str(), line.as_str()],
        "the delete removes the image from the roots"
    );
    assert!(
        ids_of_kind(&deleted, "image")?.is_empty(),
        "the image is gone after the delete"
    );

    history(&application, &id, "history.undo")?;
    assert_eq!(
        state(&application, &id)?,
        before,
        "undo restores the image at root index 0, crop and box included"
    );
    history(&application, &id, "history.redo")?;
    assert_eq!(
        state(&application, &id)?,
        deleted,
        "redo deletes the image again"
    );
    Ok(())
}

/// Save as copy: the copy is a new document that holds the image with the same bytes, crop, orientation,
/// box and scene order, in its own session and again after it is reopened from the store.
#[test]
fn a_save_as_copy_holds_the_oriented_cropped_image_in_its_place() -> TestResult {
    let OrientedCroppedImage {
        directory,
        application,
        id,
        instance,
        image,
        line,
        before,
        revision,
    } = oriented_cropped_image_sent_to_back()?;
    let core = image_core(&object_in(&before["document"], &image)?);

    let copied = application.save_as(&id, Some("image-lifecycle-copy"), revision, None)?;
    let copy_id = copied.copy.document.id.clone();
    assert_ne!(copy_id, id, "the copy is a new document");

    let in_session = serde_json::to_value(&copied.copy.document)?;
    drop(application);
    let reopened = app(directory.path());
    let stored = snapshot(&reopened, &copy_id)?["document"].clone();
    for (label, document) in [("the copy", &in_session), ("the reopened copy", &stored)] {
        assert_oriented_cropped(document, &image, &instance, &line, label)?;
        assert_image_unchanged(document, &image, &core, label)?;
    }
    Ok(())
}
