//! Image crop (P36 S5a) through the operation boundary. A crop is a rectangle of the stored PNG that is
//! drawn by clipping and never re-encoded. `set_image_crop` keeps the scale of the visible region and
//! the place of the pixels that both regions show; a crop survives geometry edits, turns, reflections,
//! groups, undo and saving. The SVG draws the clip, the PNG and PDF inherit it, and an SVG or PDF
//! export of a cropped image names the hidden pixels (`image_crop_hidden_pixels`). A PNG keeps only
//! the visible pixels, so it names nothing. The golden drawings are written with `CHEMIFREE_BLESS_SVG`.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::svg::{ObjectLayout, layout_and_view_box, render_drawing};
use chemifree_application::{Application, transport_base64};
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::pdf::KrillaPdfWriter;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::raster::ResvgRasterizer;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec, V2000Codec};
use serde_json::{Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// A 4 x 2 opaque RGBA PNG: columns 0 and 1 are red, columns 2 and 3 are blue. The decoder reports it
/// as 4 by 2 pixels, which the snapshots check.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAYAAAB/qH1jAAAAFElEQVR42mP4z8DwH4Sh1H8GdAEABykP8SfadKYAAAAASUVORK5CYII=";
/// The first eight bytes of every PNG file.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const PIXEL_WIDTH: u32 = 4;
const PIXEL_HEIGHT: u32 = 2;
/// The scale of every box in these tests, in pt per displayed pixel.
const POINTS_PER_PIXEL: f64 = 10.0;
/// The slack allowed when a computed point is compared with a stored or drawn one.
const EPSILON: f64 = 1e-9;
/// The environment variable that rewrites the two golden drawings; that run then fails by design.
const BLESS: &str = "CHEMIFREE_BLESS_SVG";
/// The model of an SVG drawing and of a scene layout, as the replies name them.
const SVG_MODEL: &str = "chemifree-svg-11";
const SCENE_MODEL: &str = "chemifree-scene-10";
/// The format version of a file that this build writes (v37).
const FORMAT_VERSION: u64 = 37;
/// The feature of the notice that an SVG or PDF export lists for a cropped image.
const NOTICE: &str = "image_crop_hidden_pixels";

/// A rectangle of the stored PNG in its pixel coordinates before orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Crop {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl Crop {
    /// The crop as the command's JSON object.
    fn json(self) -> Value {
        json!({"x": self.x, "y": self.y, "width": self.width, "height": self.height})
    }

    /// The four corners of the rectangle, in pixel coordinates.
    fn corners(self) -> [(f64, f64); 4] {
        let left = f64::from(self.x);
        let top = f64::from(self.y);
        let right = left + f64::from(self.width);
        let bottom = top + f64::from(self.height);
        [(left, top), (right, top), (left, bottom), (right, bottom)]
    }
}

/// The two crops of the tests. The first is symmetric about the vertical centre line of the PNG, so a
/// mirror that forgot the crop would leave it where it is; the second is not, so that mistake moves it.
fn crops() -> [Crop; 2] {
    [
        Crop {
            x: 1,
            y: 0,
            width: 2,
            height: 1,
        },
        Crop {
            x: 0,
            y: 1,
            width: 3,
            height: 1,
        },
    ]
}

/// The red columns of the PNG, which the PNG and PDF tests draw alone.
fn red_crop() -> Crop {
    Crop {
        x: 0,
        y: 0,
        width: 2,
        height: 2,
    }
}

/// One of the eight orientations: `quarter_turns` clockwise turns after an optional left-right mirror.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Orientation {
    quarter_turns: u8,
    reflected: bool,
}

const IDENTITY: Orientation = Orientation {
    quarter_turns: 0,
    reflected: false,
};

impl Orientation {
    /// The eight orientations, each quarter-turn count unreflected and then reflected.
    fn all() -> Vec<Self> {
        (0..4_u8)
            .flat_map(|quarter_turns| {
                [false, true].map(|reflected| Self {
                    quarter_turns,
                    reflected,
                })
            })
            .collect()
    }

    /// The world transforms that take the identity to this orientation: a left-right mirror, which
    /// the domain names `reflect_vertical`, when reflected, then one clockwise turn per quarter turn.
    fn transforms(self) -> Vec<Value> {
        let mut transforms = Vec::new();
        if self.reflected {
            transforms.push(json!({"type": "reflect_vertical"}));
        }
        transforms
            .extend((0..self.quarter_turns).map(|_| json!({"type": "rotate", "degrees": 90})));
        transforms
    }

    /// The size of the whole PNG as displayed, in displayed pixels: an odd turn swaps the sides.
    fn displayed_size(self) -> (f64, f64) {
        let (width, height) = (f64::from(PIXEL_WIDTH), f64::from(PIXEL_HEIGHT));
        if self.quarter_turns % 2 == 1 {
            (height, width)
        } else {
            (width, height)
        }
    }

    /// Where the stored pixel corner `(x, y)` lands in displayed pixels. The mirror sends `x` to
    /// `width - x`, a clockwise turn sends `(x, y)` to `(height - y, x)`, and the eight integer maps
    /// below are those two steps composed: the mirror first, then the turns.
    fn displayed(self, (x, y): (f64, f64)) -> (f64, f64) {
        let (width, height) = (f64::from(PIXEL_WIDTH), f64::from(PIXEL_HEIGHT));
        match (self.quarter_turns % 4, self.reflected) {
            (0, false) => (x, y),
            (0, true) => (width - x, y),
            (1, false) => (height - y, x),
            (1, true) => (height - y, width - x),
            (2, false) => (width - x, height - y),
            (2, true) => (x, height - y),
            (3, false) => (y, width - x),
            (3, true) => (y, x),
            _ => unreachable!("a quarter-turn count is 0 to 3"),
        }
    }
}

/// The page point of the displayed pixel `(x, y)` of a box whose origin is `origin`.
fn page_point(origin: (f64, f64), (x, y): (f64, f64)) -> (f64, f64) {
    (
        origin.0 + POINTS_PER_PIXEL * x,
        origin.1 + POINTS_PER_PIXEL * y,
    )
}

/// The low and high corners of the displayed pixel rectangle that `crop` shows under `orientation`.
fn displayed_bounds(orientation: Orientation, crop: Crop) -> ((f64, f64), (f64, f64)) {
    let corners = crop.corners().map(|corner| orientation.displayed(corner));
    let low_x = corners
        .iter()
        .map(|corner| corner.0)
        .fold(f64::INFINITY, f64::min);
    let low_y = corners
        .iter()
        .map(|corner| corner.1)
        .fold(f64::INFINITY, f64::min);
    let high_x = corners
        .iter()
        .map(|corner| corner.0)
        .fold(f64::NEG_INFINITY, f64::max);
    let high_y = corners
        .iter()
        .map(|corner| corner.1)
        .fold(f64::NEG_INFINITY, f64::max);
    ((low_x, low_y), (high_x, high_y))
}

/// One request through `Application::execute`, as its JSON reply. Each request gets its own id, so no
/// two requests of a test repeat each other.
fn call(application: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let request_id = format!("image-crop-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let request = json!({
        "contract": 1,
        "request_id": request_id,
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    Ok(serde_json::to_value(
        application.execute(request.to_string().as_bytes()),
    )?)
}

/// An application with every codec, decoder, rasterizer and PDF writer that these tests use.
fn app(root: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(root))
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
        .with_image_decoder(EmbeddedPngDecoder)
        .with_rasterizer(ResvgRasterizer::new())
        .with_pdf_writer(KrillaPdfWriter::new())
}

/// A new document, and its id.
fn create(application: &App) -> TestResult<String> {
    let created = call(application, "document.create", json!({}))?;
    Ok(created["result"]["document"]["id"]
        .as_str()
        .ok_or_else(|| format!("document.create replied without an id: {created}"))?
        .to_owned())
}

/// The `result` of `document.snapshot` for document `id`.
fn snapshot(application: &App, id: &str) -> TestResult<Value> {
    let reply = call(application, "document.snapshot", json!({"document_id": id}))?;
    Ok(reply["result"].clone())
}

/// The revision that a snapshot reports.
fn revision_of(snapshot: &Value) -> TestResult<u64> {
    snapshot["document"]["revision"]
        .as_u64()
        .ok_or_else(|| format!("the snapshot has no revision: {snapshot}").into())
}

/// One transaction of `commands` at document `id`'s current revision, and its reply.
fn transact(application: &App, id: &str, commands: Value) -> TestResult<Value> {
    let revision = revision_of(&snapshot(application, id)?)?;
    call(
        application,
        "document.transaction",
        json!({"document_id": id, "expected_revision": revision, "commands": commands}),
    )
}

/// `transact`, which must be applied.
fn apply_ok(application: &App, id: &str, commands: Value) -> TestResult<Value> {
    let reply = transact(application, id, commands)?;
    if reply["outcome"] != "ok" {
        return Err(format!("the transaction was refused: {reply}").into());
    }
    Ok(reply)
}

/// `history.undo` or `history.redo` at document `id`'s current revision, which must be applied.
fn history(application: &App, id: &str, operation: &str) -> TestResult<Value> {
    let revision = revision_of(&snapshot(application, id)?)?;
    let reply = call(
        application,
        operation,
        json!({"document_id": id, "expected_revision": revision}),
    )?;
    if reply["outcome"] != "ok" {
        return Err(format!("{operation} was refused: {reply}").into());
    }
    Ok(reply)
}

/// `document.export` of `format` for document `id`, drawing `region` when one is given.
fn export(application: &App, id: &str, format: &str, region: Option<Value>) -> TestResult<Value> {
    let mut parameters = json!({"format": format, "document_id": id});
    if let Some(region) = region {
        parameters["region"] = region;
    }
    call(application, "document.export", parameters)
}

/// The text content of an export reply.
fn content_of(reply: &Value) -> TestResult<&str> {
    reply["result"]["content"]
        .as_str()
        .ok_or_else(|| format!("the reply has no content: {reply}").into())
}

/// The bytes of a PNG or PDF export, which its reply carries as canonical base64 text.
fn content_bytes(reply: &Value) -> TestResult<Vec<u8>> {
    let text = content_of(reply)?;
    transport_base64::decode(text)
        .map_err(|error| format!("the content is not canonical base64: {error:?}").into())
}

/// The `loss_report` of a reply, in the order that it lists the losses.
fn losses_of(reply: &Value) -> TestResult<&Vec<Value>> {
    reply["loss_report"]
        .as_array()
        .ok_or_else(|| format!("the reply has no loss_report: {reply}").into())
}

/// The scene objects of `kind` in a snapshot, in scene order.
fn objects_of_kind<'a>(snapshot: &'a Value, kind: &str) -> TestResult<Vec<&'a Value>> {
    let objects = snapshot["document"]["scene"]["objects"]
        .as_array()
        .ok_or("the snapshot has no scene objects")?;
    Ok(objects
        .iter()
        .filter(|object| object["kind"] == kind)
        .collect())
}

/// The id of a scene object.
fn id_of(object: &Value) -> TestResult<String> {
    Ok(object["id"]
        .as_str()
        .ok_or_else(|| format!("a scene object has no id: {object}"))?
        .to_owned())
}

/// The ids of the scene objects of `kind` in a snapshot, in scene order.
fn ids_of_kind(snapshot: &Value, kind: &str) -> TestResult<Vec<String>> {
    objects_of_kind(snapshot, kind)?
        .into_iter()
        .map(id_of)
        .collect()
}

/// The only scene object of `kind` in a snapshot.
fn sole_object<'a>(snapshot: &'a Value, kind: &str) -> TestResult<&'a Value> {
    match objects_of_kind(snapshot, kind)?.as_slice() {
        [object] => Ok(*object),
        found => Err(format!("expected one {kind} object, found {}", found.len()).into()),
    }
}

/// The image object `object` in a snapshot.
fn image_in(snapshot: &Value, object: &str) -> TestResult<Value> {
    objects_of_kind(snapshot, "image")?
        .into_iter()
        .find(|image| image["id"] == object)
        .cloned()
        .ok_or_else(|| format!("the document has no image {object}").into())
}

/// The image object `object` of document `id`, as its snapshot reports it.
fn image_state(application: &App, id: &str, object: &str) -> TestResult<Value> {
    image_in(&snapshot(application, id)?, object)
}

/// The `x` and `y` of a JSON point, as numbers.
fn point_of(value: &Value) -> TestResult<(f64, f64)> {
    let x = value["x"]
        .as_f64()
        .ok_or_else(|| format!("a point has no x: {value}"))?;
    let y = value["y"]
        .as_f64()
        .ok_or_else(|| format!("a point has no y: {value}"))?;
    Ok((x, y))
}

/// The orientation that an image object reports.
fn orientation_of(image: &Value) -> TestResult<Orientation> {
    let turns = image["orientation"]["quarter_turns"]
        .as_u64()
        .ok_or("the image has no quarter turns")?;
    Ok(Orientation {
        quarter_turns: u8::try_from(turns)?,
        reflected: image["orientation"]["reflected"]
            .as_bool()
            .ok_or("the image has no reflection flag")?,
    })
}

/// Asserts that `actual` and `expected` agree within `EPSILON` in both coordinates.
fn assert_point(label: &str, actual: (f64, f64), expected: (f64, f64)) {
    assert!(
        (actual.0 - expected.0).abs() <= EPSILON && (actual.1 - expected.1).abs() <= EPSILON,
        "{label}: {actual:?} is not {expected:?}"
    );
}

/// The `add_image` command for the test PNG, with its box at `origin` and of `size` pt.
fn add_image_command(origin: (f64, f64), size: (f64, f64)) -> Value {
    json!({
        "op": "add_image",
        "mime_type": "image/png",
        "data_base64": PNG,
        "origin": {"x": origin.0, "y": origin.1},
        "size_pt": {"x": size.0, "y": size.1},
    })
}

/// The `update_image_geometry` command that moves image `object` to `origin` and sizes it to `size`.
fn update_geometry_command(object: &str, origin: (f64, f64), size: (f64, f64)) -> Value {
    json!({
        "op": "update_image_geometry",
        "object": object,
        "origin": {"x": origin.0, "y": origin.1},
        "size_pt": {"x": size.0, "y": size.1},
    })
}

/// The `set_image_crop` command for image `object`; `None` removes the crop.
fn crop_command(object: &str, crop: Option<Crop>) -> Value {
    json!({
        "op": "set_image_crop",
        "object": object,
        "crop": crop.map_or(Value::Null, Crop::json),
    })
}

/// The `add_graphic` command for a line from `start` to `end`, in pt.
fn line_command(start: (f64, f64), end: (f64, f64)) -> Value {
    json!({
        "op": "add_graphic",
        "shape": "line",
        "points": [{"x": start.0, "y": start.1}, {"x": end.0, "y": end.1}],
    })
}

/// Turns image `object` of document `id` into `orientation`, one transaction per transform, and checks
/// that the snapshot then reports that orientation.
fn orient(application: &App, id: &str, object: &str, orientation: Orientation) -> TestResult {
    for transform in orientation.transforms() {
        let command = json!({
            "op": "transform_selection",
            "selection": {"objects": [object]},
            "pivot": {"x": 0, "y": 0},
            "transform": transform,
        });
        apply_ok(application, id, json!([command]))?;
    }
    let image = image_state(application, id, object)?;
    assert_eq!(
        orientation_of(&image)?,
        orientation,
        "the transforms reach {orientation:?}"
    );
    Ok(())
}

/// A new document with one image at origin (10, 20) pt and of size (40, 20) pt, so 10 pt per pixel,
/// and the image's object id.
fn document_with_image(application: &App) -> TestResult<(String, String)> {
    let id = create(application)?;
    apply_ok(
        application,
        &id,
        json!([add_image_command((10.0, 20.0), (40.0, 20.0))]),
    )?;
    let object = ids_of_kind(&snapshot(application, &id)?, "image")?
        .into_iter()
        .next()
        .ok_or("the document has no image")?;
    Ok((id, object))
}

/// A new document with one image at origin (0, 0) and of size (40, 20) pt, cropped to `crop` when it is
/// given, and a line from (40, 40) to (50, 50) pt that extends the drawing past the image. Returns the
/// document id, the image id and the line id.
fn scene(application: &App, crop: Option<Crop>) -> TestResult<(String, String, String)> {
    let id = create(application)?;
    apply_ok(
        application,
        &id,
        json!([add_image_command((0.0, 0.0), (40.0, 20.0))]),
    )?;
    let image = ids_of_kind(&snapshot(application, &id)?, "image")?
        .into_iter()
        .next()
        .ok_or("the document has no image")?;
    if let Some(crop) = crop {
        apply_ok(application, &id, json!([crop_command(&image, Some(crop))]))?;
    }
    apply_ok(
        application,
        &id,
        json!([line_command((40.0, 40.0), (50.0, 50.0))]),
    )?;
    let line = ids_of_kind(&snapshot(application, &id)?, "graphic")?
        .into_iter()
        .next()
        .ok_or("the document has no line")?;
    Ok((id, image, line))
}

/// Asserts that `commands` are refused as `invalid_command` with `reason` (none when `None`), and that
/// document `id` is unchanged by the refusal.
fn assert_refused(
    application: &App,
    id: &str,
    commands: Value,
    reason: Option<&str>,
    label: &str,
) -> TestResult {
    let before = snapshot(application, id)?;
    let reply = transact(application, id, commands)?;
    assert_eq!(reply["outcome"], "error", "{label}: {reply}");
    assert_eq!(
        reply["diagnostics"][0]["code"], "invalid_command",
        "{label}: {reply}"
    );
    assert_eq!(
        reply["diagnostics"][0]["details"]["reason"],
        json!(reason),
        "{label}: {reply}"
    );
    assert_eq!(
        snapshot(application, id)?,
        before,
        "{label}: a refusal leaves the document as it was"
    );
    Ok(())
}

/// The notice that an SVG or PDF export lists for the cropped image `object`, checked field by field.
fn assert_notice(loss: &Value, object: &str, label: &str) {
    assert_eq!(loss["feature"], NOTICE, "{label}: {loss}");
    assert_eq!(
        loss["source_path"],
        format!("document.scene.objects[{object}]"),
        "{label}: {loss}"
    );
    assert_eq!(loss["disposition"], "retained", "{label}: {loss}");
    assert_eq!(loss["semantic_impact"], "document", "{label}: {loss}");
    assert!(
        loss["consent"].is_null(),
        "{label}: a loss that needs no consent has no consent key: {loss}"
    );
    assert!(
        loss["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("cropped-away pixels")),
        "{label}: the reason names the hidden pixels: {loss}"
    );
}

/// Collects every JSON object in `value`, itself included, whose `kind` is `kind`.
fn objects_with_kind<'a>(value: &'a Value, kind: &str, found: &mut Vec<&'a Value>) {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some(kind) {
                found.push(value);
            }
            for child in map.values() {
                objects_with_kind(child, kind, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                objects_with_kind(item, kind, found);
            }
        }
        _ => {}
    }
}

#[test]
fn set_image_crop_keeps_the_scale_and_the_kept_pixels_in_place_in_every_orientation() -> TestResult
{
    for orientation in Orientation::all() {
        for crop in crops() {
            let label = format!("{orientation:?} with {crop:?}");
            let directory = tempfile::tempdir()?;
            let application = app(directory.path());
            let (id, object) = document_with_image(&application)?;
            orient(&application, &id, &object, orientation)?;
            let before = image_state(&application, &id, &object)?;
            let origin = point_of(&before["origin"])?;
            let size = point_of(&before["size_pt"])?;
            let (displayed_width, displayed_height) = orientation.displayed_size();
            assert_point(
                &format!("{label}: the uncropped box is 10 pt per displayed pixel"),
                size,
                (
                    POINTS_PER_PIXEL * displayed_width,
                    POINTS_PER_PIXEL * displayed_height,
                ),
            );

            let (low, high) = displayed_bounds(orientation, crop);
            apply_ok(
                &application,
                &id,
                json!([crop_command(&object, Some(crop))]),
            )?;
            let cropped = image_state(&application, &id, &object)?;
            assert_eq!(cropped["crop"], crop.json(), "{label}: the crop is stored");
            let cropped_origin = point_of(&cropped["origin"])?;
            let cropped_size = point_of(&cropped["size_pt"])?;
            let visible = (high.0 - low.0, high.1 - low.1);
            assert_point(
                &format!("{label}: the box shows the visible region at 10 pt per pixel"),
                cropped_size,
                (POINTS_PER_PIXEL * visible.0, POINTS_PER_PIXEL * visible.1),
            );
            assert_point(
                &format!("{label}: the origin moves to the visible region's corner"),
                cropped_origin,
                page_point(origin, low),
            );
            // Each corner of the crop keeps the page point it had in the uncropped box. The scale is
            // measured from the stored cropped box, so the origin and the size are both checked.
            let scale = (cropped_size.0 / visible.0, cropped_size.1 / visible.1);
            for corner in crop.corners() {
                let displayed = orientation.displayed(corner);
                assert_point(
                    &format!("{label}: the pixel corner {corner:?} keeps its page point"),
                    (
                        cropped_origin.0 + scale.0 * (displayed.0 - low.0),
                        cropped_origin.1 + scale.1 * (displayed.1 - low.1),
                    ),
                    page_point(origin, displayed),
                );
            }

            apply_ok(&application, &id, json!([crop_command(&object, None)]))?;
            let restored = image_state(&application, &id, &object)?;
            assert_eq!(
                restored["crop"],
                Value::Null,
                "{label}: null restores the whole PNG"
            );
            assert_point(
                &format!("{label}: the origin returns to the uncropped box"),
                point_of(&restored["origin"])?,
                origin,
            );
            assert_point(
                &format!("{label}: the size returns to the uncropped box"),
                point_of(&restored["size_pt"])?,
                size,
            );
        }
    }
    Ok(())
}

#[test]
fn a_full_cover_is_stored_as_no_crop_and_a_repeated_crop_changes_nothing() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, object) = document_with_image(&application)?;
    let whole = Crop {
        x: 0,
        y: 0,
        width: PIXEL_WIDTH,
        height: PIXEL_HEIGHT,
    };
    let uncropped = snapshot(&application, &id)?;
    let reply = transact(
        &application,
        &id,
        json!([crop_command(&object, Some(whole))]),
    )?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(
        snapshot(&application, &id)?,
        uncropped,
        "a full cover of an uncropped image changes nothing, not even the revision"
    );

    let narrow = crops()[0];
    apply_ok(
        &application,
        &id,
        json!([crop_command(&object, Some(narrow))]),
    )?;
    let cropped = snapshot(&application, &id)?;
    apply_ok(
        &application,
        &id,
        json!([crop_command(&object, Some(narrow))]),
    )?;
    assert_eq!(
        snapshot(&application, &id)?,
        cropped,
        "repeating the crop changes nothing"
    );

    history(&application, &id, "history.undo")?;
    assert_eq!(
        image_state(&application, &id, &object)?["crop"],
        Value::Null,
        "undo reverts the first crop, so the repeat added no undo entry"
    );
    history(&application, &id, "history.redo")?;
    assert_eq!(
        image_state(&application, &id, &object)?["crop"],
        narrow.json(),
        "redo restores the crop"
    );

    apply_ok(
        &application,
        &id,
        json!([crop_command(&object, Some(whole))]),
    )?;
    assert_eq!(
        image_state(&application, &id, &object)?["crop"],
        Value::Null,
        "a full cover of a cropped image is stored as no crop"
    );
    Ok(())
}

#[test]
fn refused_crops_name_their_reason_and_leave_the_document_unchanged() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, object) = document_with_image(&application)?;
    apply_ok(
        &application,
        &id,
        json!([line_command((0.0, 0.0), (5.0, 5.0))]),
    )?;
    let current = snapshot(&application, &id)?;
    let instance = id_of(sole_object(&current, "instance")?)?;
    let graphic = id_of(sole_object(&current, "graphic")?)?;
    let valid = json!({"x": 0, "y": 0, "width": 1, "height": 1});
    let cases: Vec<(&str, Value, &str, Option<&str>)> = vec![
        (
            "a fractional x",
            json!({"op": "set_image_crop", "object": object, "crop": {"x": 1.5, "y": 0, "width": 2, "height": 1}}),
            "invalid_command",
            Some("image_crop_invalid"),
        ),
        (
            "a negative y",
            json!({"op": "set_image_crop", "object": object, "crop": {"x": 0, "y": -1, "width": 2, "height": 1}}),
            "invalid_command",
            Some("image_crop_invalid"),
        ),
        (
            "a zero width",
            json!({"op": "set_image_crop", "object": object, "crop": {"x": 0, "y": 0, "width": 0, "height": 1}}),
            "invalid_command",
            Some("image_crop_invalid"),
        ),
        (
            "a crop past the right edge",
            json!({"op": "set_image_crop", "object": object, "crop": {"x": 3, "y": 0, "width": 2, "height": 1}}),
            "invalid_command",
            Some("image_crop_invalid"),
        ),
        (
            "no crop key",
            json!({"op": "set_image_crop", "object": object}),
            "invalid_request",
            None,
        ),
        (
            "an extra key in the crop",
            json!({"op": "set_image_crop", "object": object, "crop": {"x": 0, "y": 0, "width": 1, "height": 1, "extra": 1}}),
            "invalid_request",
            None,
        ),
        (
            "an extra top-level key",
            json!({"op": "set_image_crop", "object": object, "crop": null, "extra": 1}),
            "invalid_request",
            None,
        ),
        (
            "a crop as text",
            json!({"op": "set_image_crop", "object": object, "crop": "0,0,1,1"}),
            "invalid_request",
            None,
        ),
        (
            "an instance",
            json!({"op": "set_image_crop", "object": instance, "crop": valid}),
            "invalid_command",
            Some("object_kind_mismatch"),
        ),
        (
            "a graphic",
            json!({"op": "set_image_crop", "object": graphic, "crop": valid}),
            "invalid_command",
            Some("object_kind_mismatch"),
        ),
        (
            "an unknown object",
            json!({"op": "set_image_crop", "object": "s999", "crop": valid}),
            "invalid_command",
            Some("object_unknown"),
        ),
    ];
    let before = snapshot(&application, &id)?;
    for (label, command, code, reason) in cases {
        let reply = transact(&application, &id, json!([command]))?;
        assert_eq!(reply["outcome"], "error", "{label}: {reply}");
        assert_eq!(reply["diagnostics"][0]["code"], code, "{label}: {reply}");
        if let Some(reason) = reason {
            assert_eq!(
                reply["diagnostics"][0]["details"]["reason"], reason,
                "{label}: {reply}"
            );
        }
        assert_eq!(
            snapshot(&application, &id)?,
            before,
            "{label}: the refusal leaves the document as it was"
        );
    }

    // The first crop is valid and the second is not: the transaction is atomic, so the first is not kept.
    let reply = transact(
        &application,
        &id,
        json!([
            crop_command(&object, Some(crops()[0])),
            crop_command(
                &object,
                Some(Crop {
                    x: 3,
                    y: 0,
                    width: 2,
                    height: 1,
                }),
            ),
        ]),
    )?;
    assert_eq!(reply["outcome"], "error", "{reply}");
    assert_eq!(
        reply["diagnostics"][0]["details"]["reason"], "image_crop_invalid",
        "{reply}"
    );
    assert_eq!(
        snapshot(&application, &id)?,
        before,
        "a refused second crop keeps the first crop out of the document"
    );
    Ok(())
}

#[test]
fn a_crop_refuses_when_the_box_leaves_the_coordinate_or_size_bounds() -> TestResult {
    // The image is one pixel wide when the crop is removed, so its box is 200000 pt per pixel and the
    // whole PNG would be 800000 pt wide: the size bound refuses it.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    apply_ok(
        &application,
        &id,
        json!([add_image_command((-100000.0, 0.0), (200000.0, 20.0))]),
    )?;
    let object = ids_of_kind(&snapshot(&application, &id)?, "image")?
        .into_iter()
        .next()
        .ok_or("the document has no image")?;
    apply_ok(
        &application,
        &id,
        json!([crop_command(
            &object,
            Some(Crop {
                x: 0,
                y: 0,
                width: 1,
                height: 2,
            })
        )]),
    )?;
    apply_ok(
        &application,
        &id,
        json!([update_geometry_command(
            &object,
            (-100000.0, 0.0),
            (200000.0, 20.0)
        )]),
    )?;
    assert_refused(
        &application,
        &id,
        json!([crop_command(&object, None)]),
        Some("image_invalid"),
        "the size of the whole PNG leaves its bound",
    )?;

    // The visible pixels 1 to 3 start at -100000 pt; restoring the whole PNG moves the box to -100010 pt.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, object) = document_with_image(&application)?;
    apply_ok(
        &application,
        &id,
        json!([crop_command(
            &object,
            Some(Crop {
                x: 1,
                y: 0,
                width: 2,
                height: 2,
            })
        )]),
    )?;
    apply_ok(
        &application,
        &id,
        json!([update_geometry_command(
            &object,
            (-100000.0, 0.0),
            (20.0, 20.0)
        )]),
    )?;
    assert_refused(
        &application,
        &id,
        json!([crop_command(&object, None)]),
        None,
        "the origin would leave -100000 pt",
    )?;

    // One pixel wide at 1000 pt per pixel from 99000 pt: restoring the whole PNG reaches 103000 pt.
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, object) = document_with_image(&application)?;
    apply_ok(
        &application,
        &id,
        json!([crop_command(
            &object,
            Some(Crop {
                x: 0,
                y: 0,
                width: 1,
                height: 2,
            })
        )]),
    )?;
    apply_ok(
        &application,
        &id,
        json!([update_geometry_command(
            &object,
            (99000.0, 0.0),
            (1000.0, 20.0)
        )]),
    )?;
    assert_refused(
        &application,
        &id,
        json!([crop_command(&object, None)]),
        Some("image_invalid"),
        "the far corner would leave 100000 pt",
    )?;
    Ok(())
}

#[test]
fn geometry_edits_and_turns_keep_the_crop_and_the_transform_plan_shape() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, object) = document_with_image(&application)?;
    let crop = crops()[0];
    apply_ok(
        &application,
        &id,
        json!([crop_command(&object, Some(crop))]),
    )?;
    apply_ok(
        &application,
        &id,
        json!([update_geometry_command(&object, (5.0, 6.0), (40.0, 20.0))]),
    )?;
    assert_eq!(
        image_state(&application, &id, &object)?["crop"],
        crop.json(),
        "a geometry edit keeps the crop"
    );

    let plan = call(
        &application,
        "document.transform_plan",
        json!({
            "document_id": id,
            "selection": {"objects": [object]},
            "pivot": {"x": 0, "y": 0},
            "transform": {"type": "rotate", "degrees": 90},
        }),
    )?;
    assert_eq!(plan["outcome"], "ok", "{plan}");
    let entries = plan["result"]["images"]
        .as_array()
        .ok_or("the plan has no image entries")?;
    let [entry] = entries.as_slice() else {
        return Err(format!("expected one planned image: {plan}").into());
    };
    let mut keys: Vec<&str> = entry
        .as_object()
        .ok_or("a planned image is not an object")?
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["after", "before", "object"],
        "the plan entry has no crop key"
    );
    for box_key in ["before", "after"] {
        let mut box_keys: Vec<&str> = entry[box_key]
            .as_object()
            .ok_or("a planned box is not an object")?
            .keys()
            .map(String::as_str)
            .collect();
        box_keys.sort_unstable();
        assert_eq!(
            box_keys,
            ["orientation", "origin", "size_pt"],
            "the {box_key} box has no crop key"
        );
    }

    // A turn, then a mirror, then a mirror of the other axis: each keeps the crop and changes the
    // orientation by the model's rule, so the turn count and the mirror flag move together.
    let turns = [
        (
            json!({"type": "rotate", "degrees": 90}),
            Orientation {
                quarter_turns: 1,
                reflected: false,
            },
        ),
        (
            json!({"type": "reflect_vertical"}),
            Orientation {
                quarter_turns: 3,
                reflected: true,
            },
        ),
        (
            json!({"type": "reflect_horizontal"}),
            Orientation {
                quarter_turns: 3,
                reflected: false,
            },
        ),
    ];
    for (transform, expected) in turns {
        let command = json!({
            "op": "transform_selection",
            "selection": {"objects": [object]},
            "pivot": {"x": 0, "y": 0},
            "transform": transform,
        });
        apply_ok(&application, &id, json!([command]))?;
        let image = image_state(&application, &id, &object)?;
        assert_eq!(image["crop"], crop.json(), "{transform} keeps the crop");
        assert_eq!(
            orientation_of(&image)?,
            expected,
            "{transform} reaches {expected:?}"
        );
    }
    Ok(())
}

#[test]
fn undo_redo_delete_group_and_save_keep_the_crop() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, object) = document_with_image(&application)?;
    let plain = image_state(&application, &id, &object)?;
    let crop = crops()[0];
    apply_ok(
        &application,
        &id,
        json!([crop_command(&object, Some(crop))]),
    )?;
    let cropped = image_state(&application, &id, &object)?;

    history(&application, &id, "history.undo")?;
    assert_eq!(
        image_state(&application, &id, &object)?,
        plain,
        "undo restores the uncropped image, box and all"
    );
    history(&application, &id, "history.redo")?;
    assert_eq!(
        image_state(&application, &id, &object)?,
        cropped,
        "redo restores the crop and its box"
    );

    apply_ok(
        &application,
        &id,
        json!([{"op": "delete_objects", "objects": [object], "mode": "object_only"}]),
    )?;
    assert!(
        ids_of_kind(&snapshot(&application, &id)?, "image")?.is_empty(),
        "the delete removes the image"
    );
    history(&application, &id, "history.undo")?;
    assert_eq!(
        image_state(&application, &id, &object)?,
        cropped,
        "undoing the delete restores the cropped image"
    );

    apply_ok(
        &application,
        &id,
        json!([line_command((0.0, 40.0), (30.0, 40.0))]),
    )?;
    let graphic = ids_of_kind(&snapshot(&application, &id)?, "graphic")?
        .into_iter()
        .next()
        .ok_or("the document has no line")?;
    apply_ok(
        &application,
        &id,
        json!([{"op": "group", "objects": [object, graphic]}]),
    )?;
    let group = id_of(sole_object(&snapshot(&application, &id)?, "group")?)?;
    apply_ok(
        &application,
        &id,
        json!([{"op": "move_objects", "objects": [group], "delta": {"x": 5, "y": 3}}]),
    )?;
    let moved = image_state(&application, &id, &object)?;
    assert_eq!(
        moved["crop"],
        crop.json(),
        "a grouped and moved image keeps its crop"
    );
    let (origin_x, origin_y) = point_of(&cropped["origin"])?;
    assert_point(
        "the group move shifts the image box by the delta",
        point_of(&moved["origin"])?,
        (origin_x + 5.0, origin_y + 3.0),
    );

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
        "the save writes version 37"
    );
    let mut states = Vec::new();
    objects_with_kind(&stored["document"], "image", &mut states);
    let [state] = states.as_slice() else {
        return Err(format!("expected one saved image state, found {}", states.len()).into());
    };
    assert_eq!(
        state["crop"],
        crop.json(),
        "the saved image state carries the crop"
    );

    drop(application);
    let reopened = app(directory.path());
    assert_eq!(
        image_state(&reopened, &id, &object)?["crop"],
        crop.json(),
        "reopening the saved document keeps the crop"
    );
    Ok(())
}

#[test]
fn the_snapshot_and_render_scene_carry_the_crop_or_null() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    apply_ok(
        &application,
        &id,
        json!([
            add_image_command((0.0, 0.0), (40.0, 20.0)),
            add_image_command((0.0, 30.0), (40.0, 20.0)),
        ]),
    )?;
    let images = ids_of_kind(&snapshot(&application, &id)?, "image")?;
    let [plain, cropped] = images.as_slice() else {
        return Err(format!("expected two images, found {}", images.len()).into());
    };
    let crop = crops()[0];
    apply_ok(
        &application,
        &id,
        json!([crop_command(cropped, Some(crop))]),
    )?;

    let current = snapshot(&application, &id)?;
    assert_eq!(
        image_in(&current, plain)?["crop"],
        Value::Null,
        "an uncropped image has a null crop in the snapshot"
    );
    assert_eq!(
        image_in(&current, cropped)?["crop"],
        crop.json(),
        "a cropped image carries its crop in the snapshot"
    );

    let scene = call(&application, "render.scene", json!({"document_id": id}))?;
    assert_eq!(scene["model_id"], SCENE_MODEL, "{scene}");
    assert_eq!(scene["result"]["model"], SCENE_MODEL, "{scene}");
    let laid_out = scene["result"]["layout"]["objects"]
        .as_array()
        .ok_or("the layout has no objects")?;
    for (object, expected) in [(plain, Value::Null), (cropped, crop.json())] {
        let entry = laid_out
            .iter()
            .find(|entry| entry["kind"] == "image" && entry["id"] == object.as_str())
            .ok_or_else(|| format!("the layout has no image {object}"))?;
        assert_eq!(
            entry["crop"], expected,
            "the layout entry of {object} carries its crop"
        );
    }
    Ok(())
}

/// The one cropped image of an SVG drawing: its viewport and view box, and the matrix of its wrapper
/// when the image is turned or mirrored.
struct Clip {
    viewport: [f64; 4],
    view_box: [f64; 4],
    matrix: Option<[f64; 6]>,
}

impl Clip {
    /// The page point where the drawn stored pixel corner `(x, y)` lands.
    fn page_point(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let [left, top, width, height] = self.viewport;
        let [view_x, view_y, view_width, view_height] = self.view_box;
        let local = (
            left + (x - view_x) * width / view_width,
            top + (y - view_y) * height / view_height,
        );
        match self.matrix {
            None => local,
            Some([a, b, c, d, e, f]) => {
                (a * local.0 + c * local.1 + e, b * local.0 + d * local.1 + f)
            }
        }
    }
}

/// The numbers of a whitespace-separated SVG attribute.
fn numbers(text: &str) -> TestResult<Vec<f64>> {
    Ok(text
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<f64>, _>>()?)
}

/// The number that attribute `name` of `node` holds.
fn attribute_number(node: roxmltree::Node, name: &str) -> TestResult<f64> {
    let text = node
        .attribute(name)
        .ok_or_else(|| format!("an element has no {name} attribute"))?;
    Ok(text.parse::<f64>()?)
}

/// The six numbers of an SVG `transform="matrix(a b c d e f)"`.
fn parse_matrix(text: &str) -> TestResult<[f64; 6]> {
    let inner = text
        .strip_prefix("matrix(")
        .and_then(|rest| rest.strip_suffix(')'))
        .ok_or_else(|| format!("the transform {text} is not a matrix"))?;
    let values = numbers(inner)?;
    Ok(<[f64; 6]>::try_from(values.as_slice())?)
}

/// The number of `svg` elements in a drawing, the root included.
fn svg_element_count(markup: &str) -> TestResult<usize> {
    let document = roxmltree::Document::parse(markup)?;
    Ok(document
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "svg")
        .count())
}

/// Reads the one cropped image of an SVG drawing. Its `svg` viewport holds the whole PNG once, at its
/// pixel size and with its bytes, and clips with `overflow="hidden"`. The viewport and the image carry
/// no `id` and no `data-` attribute, and the viewport is wrapped in one `g` exactly when the image is
/// turned or mirrored.
fn read_clip(markup: &str) -> TestResult<Clip> {
    let document = roxmltree::Document::parse(markup)?;
    let root = document.root_element();
    let nested: Vec<roxmltree::Node> = document
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "svg" && *node != root)
        .collect();
    let [viewport] = nested.as_slice() else {
        return Err(format!("expected one nested svg, found {}", nested.len()).into());
    };
    let children: Vec<roxmltree::Node> = viewport
        .children()
        .filter(|child| child.is_element())
        .collect();
    let [image] = children.as_slice() else {
        return Err("the nested svg does not hold exactly one element".into());
    };
    if image.tag_name().name() != "image" {
        return Err("the nested svg does not hold an image".into());
    }
    let href = image
        .attribute(("http://www.w3.org/1999/xlink", "href"))
        .ok_or("the image has no xlink:href")?;
    if href != format!("data:image/png;base64,{PNG}") {
        return Err("the image does not hold the stored PNG bytes unchanged".into());
    }
    for (name, expected) in [
        ("x", 0.0),
        ("y", 0.0),
        ("width", f64::from(PIXEL_WIDTH)),
        ("height", f64::from(PIXEL_HEIGHT)),
    ] {
        let actual = attribute_number(*image, name)?;
        if actual != expected {
            return Err(format!("the image {name} is {actual}, expected {expected}").into());
        }
    }
    if viewport.attribute("overflow") != Some("hidden") {
        return Err("the viewport does not clip with overflow hidden".into());
    }

    let wrapper = viewport
        .parent_element()
        .ok_or("the nested svg has no parent")?;
    let matrix = if wrapper == root {
        None
    } else if wrapper.tag_name().name() == "g" && wrapper.parent_element() == Some(root) {
        Some(parse_matrix(
            wrapper
                .attribute("transform")
                .ok_or("the wrapper group has no transform")?,
        )?)
    } else {
        return Err("the nested svg is neither at the root nor in one group".into());
    };

    let mut carriers = vec![*viewport, *image];
    if matrix.is_some() {
        carriers.push(wrapper);
    }
    for node in carriers {
        if node
            .attributes()
            .any(|attribute| attribute.name() == "id" || attribute.name().starts_with("data-"))
        {
            return Err(
                format!("a clip element carries an id or data- attribute: {node:?}").into(),
            );
        }
    }

    let view_box = numbers(
        viewport
            .attribute("viewBox")
            .ok_or("the nested svg has no viewBox")?,
    )?;
    let viewport_values = [
        attribute_number(*viewport, "x")?,
        attribute_number(*viewport, "y")?,
        attribute_number(*viewport, "width")?,
        attribute_number(*viewport, "height")?,
    ];
    Ok(Clip {
        viewport: viewport_values,
        view_box: <[f64; 4]>::try_from(view_box.as_slice())?,
        matrix,
    })
}

#[test]
fn the_svg_clips_each_crop_without_ids_and_draws_each_pixel_where_its_box_puts_it() -> TestResult {
    for orientation in Orientation::all() {
        for crop in crops() {
            let label = format!("{orientation:?} with {crop:?}");
            let directory = tempfile::tempdir()?;
            let application = app(directory.path());
            let (id, object) = document_with_image(&application)?;
            orient(&application, &id, &object, orientation)?;
            let origin = point_of(&image_state(&application, &id, &object)?["origin"])?;
            apply_ok(
                &application,
                &id,
                json!([crop_command(&object, Some(crop))]),
            )?;

            let reply = export(&application, &id, "svg", None)?;
            assert_eq!(reply["model_id"], SVG_MODEL, "{label}: {reply}");
            let clip =
                read_clip(content_of(&reply)?).map_err(|error| format!("{label}: {error}"))?;
            assert_eq!(
                clip.matrix.is_some(),
                orientation != IDENTITY,
                "{label}: only a turned or mirrored image is wrapped in a transform"
            );
            assert_eq!(
                clip.view_box,
                [
                    f64::from(crop.x),
                    f64::from(crop.y),
                    f64::from(crop.width),
                    f64::from(crop.height),
                ],
                "{label}: the view box is the crop"
            );
            for corner in crop.corners() {
                assert_point(
                    &format!("{label}: the pixel corner {corner:?} is drawn at its page point"),
                    clip.page_point(corner),
                    page_point(origin, orientation.displayed(corner)),
                );
            }
        }
    }
    Ok(())
}

#[test]
fn an_uncropped_image_exports_the_same_markup_as_before_the_crop_was_set() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, object) = document_with_image(&application)?;
    let before = export(&application, &id, "svg", None)?;
    let before_markup = content_of(&before)?.to_owned();
    assert_eq!(
        svg_element_count(&before_markup)?,
        1,
        "an uncropped image draws no nested svg"
    );

    apply_ok(
        &application,
        &id,
        json!([crop_command(&object, Some(crops()[0]))]),
    )?;
    let cropped = export(&application, &id, "svg", None)?;
    assert_ne!(
        content_of(&cropped)?,
        before_markup,
        "the crop changes the drawing"
    );

    apply_ok(&application, &id, json!([crop_command(&object, None)]))?;
    let restored = export(&application, &id, "svg", None)?;
    assert_eq!(
        content_of(&restored)?,
        before_markup,
        "removing the crop restores the markup of the uncropped image"
    );
    Ok(())
}

/// Decodes an 8-bit RGBA PNG picture, row by row.
struct Picture {
    width: usize,
    rgba: Vec<u8>,
}

impl Picture {
    /// The RGBA bytes of the pixel at (`x`, `y`).
    fn pixel(&self, x: usize, y: usize) -> TestResult<[u8; 4]> {
        let start = (y * self.width + x) * 4;
        let bytes = self
            .rgba
            .get(start..start + 4)
            .ok_or("the pixel is outside the picture")?;
        Ok(<[u8; 4]>::try_from(bytes)?)
    }

    /// Every pixel, row by row.
    fn pixels(&self) -> impl Iterator<Item = [u8; 4]> + '_ {
        self.rgba
            .chunks_exact(4)
            .map(|chunk| [chunk[0], chunk[1], chunk[2], chunk[3]])
    }
}

/// The first `count` bytes of `rest`, which then holds the bytes after them.
fn take<'a>(rest: &mut &'a [u8], count: usize) -> TestResult<&'a [u8]> {
    let (head, tail) = rest
        .split_at_checked(count)
        .ok_or("the PNG ends inside a chunk")?;
    *rest = tail;
    Ok(head)
}

/// A big-endian unsigned 32-bit integer.
fn be_u32(bytes: &[u8]) -> TestResult<u32> {
    Ok(u32::from_be_bytes(<[u8; 4]>::try_from(bytes)?))
}

/// The width and height of the header, after checking the fields that this decoder does not handle:
/// only 8-bit RGBA without interlacing is read.
fn parse_header(data: &[u8]) -> TestResult<(usize, usize)> {
    if data.len() != 13 {
        return Err("the PNG header is not 13 bytes".into());
    }
    let width = usize::try_from(be_u32(&data[0..4])?)?;
    let height = usize::try_from(be_u32(&data[4..8])?)?;
    let format = (data[8], data[9], data[10], data[11], data[12]);
    if format != (8, 6, 0, 0, 0) {
        return Err("the PNG is not 8-bit RGBA without interlacing".into());
    }
    Ok((width, height))
}

/// Decodes the PNG that a rasterizer writes: its critical chunks and its zlib stream. The chunk CRCs
/// are not checked, because the bytes come from the code under test and only the pixels matter here.
fn decode_png(bytes: &[u8]) -> TestResult<Picture> {
    let mut rest = bytes
        .strip_prefix(&PNG_SIGNATURE)
        .ok_or("the export is not a PNG")?;
    let mut header = None;
    let mut zlib = Vec::new();
    loop {
        let length = usize::try_from(be_u32(take(&mut rest, 4)?)?)?;
        let kind = take(&mut rest, 4)?;
        let data = take(&mut rest, length)?;
        take(&mut rest, 4)?;
        match kind {
            b"IHDR" => header = Some(parse_header(data)?),
            b"IDAT" => zlib.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }
    let (width, height) = header.ok_or("the PNG has no header")?;
    let deflated = zlib.get(2..).ok_or("the zlib stream is too short")?;
    let raw = inflate(deflated)?;
    let rgba = unfilter(&raw, width, height)?;
    Ok(Picture { width, rgba })
}

/// The LSB-first bit reader of a DEFLATE stream.
struct Bits<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> TestResult<u32> {
        let byte = self
            .bytes
            .get(self.position / 8)
            .ok_or("the DEFLATE data ends early")?;
        let bit = (u32::from(*byte) >> (self.position % 8)) & 1;
        self.position += 1;
        Ok(bit)
    }

    fn bits(&mut self, count: u32) -> TestResult<u32> {
        let mut value = 0;
        for index in 0..count {
            value |= self.bit()? << index;
        }
        Ok(value)
    }
}

/// A canonical Huffman code: how many codes have each length, and the symbols in code order.
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    /// The code of `lengths`, where a length of 0 means that the symbol is not coded.
    fn new(lengths: &[u8]) -> TestResult<Self> {
        let mut counts = [0_u16; 16];
        for &length in lengths {
            let count = counts
                .get_mut(usize::from(length))
                .ok_or("a code length exceeds 15")?;
            *count += 1;
        }
        let mut offsets = [0_usize; 16];
        for length in 1..15 {
            offsets[length + 1] = offsets[length] + usize::from(counts[length]);
        }
        let mut symbols = vec![0_u16; lengths.len()];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length != 0 {
                let offset = offsets
                    .get_mut(usize::from(length))
                    .ok_or("a code length exceeds 15")?;
                symbols[*offset] = u16::try_from(symbol)?;
                *offset += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    /// The next symbol of `bits`, read one bit at a time as the canonical code assigns them.
    fn decode(&self, bits: &mut Bits) -> TestResult<u16> {
        let (mut code, mut first, mut index) = (0_i32, 0_i32, 0_i32);
        for length in 1..16 {
            code |= i32::try_from(bits.bit()?)?;
            let count = i32::from(self.counts[length]);
            if code - count < first {
                let position = usize::try_from(index + code - first)?;
                let symbol = self
                    .symbols
                    .get(position)
                    .ok_or("a Huffman code names no symbol")?;
                return Ok(*symbol);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("a Huffman code is longer than 15 bits".into())
    }
}

/// The base lengths and extra bits of the length symbols 257 to 285.
const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
/// The base distances and extra bits of the distance symbols 0 to 29.
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// The literal and distance codes of a block that uses the fixed Huffman tables.
fn fixed_tables() -> TestResult<(Huffman, Huffman)> {
    let mut lengths = [0_u8; 288];
    for (symbol, length) in lengths.iter_mut().enumerate() {
        *length = match symbol {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
    Ok((Huffman::new(&lengths)?, Huffman::new(&[5_u8; 30])?))
}

/// The literal and distance codes of a block that sends its own code lengths first.
fn dynamic_tables(bits: &mut Bits) -> TestResult<(Huffman, Huffman)> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let literal_count = usize::try_from(bits.bits(5)?)? + 257;
    let distance_count = usize::try_from(bits.bits(5)?)? + 1;
    let code_count = usize::try_from(bits.bits(4)?)? + 4;
    let mut code_lengths = [0_u8; 19];
    for &symbol in ORDER.iter().take(code_count) {
        code_lengths[symbol] = u8::try_from(bits.bits(3)?)?;
    }
    let code_length_code = Huffman::new(&code_lengths)?;
    let total = literal_count + distance_count;
    let mut lengths: Vec<u8> = Vec::with_capacity(total);
    while lengths.len() < total {
        match code_length_code.decode(bits)? {
            symbol @ 0..=15 => lengths.push(u8::try_from(symbol)?),
            16 => {
                let previous = *lengths
                    .last()
                    .ok_or("a repeat code has no length before it")?;
                let repeat = 3 + usize::try_from(bits.bits(2)?)?;
                lengths.extend(std::iter::repeat_n(previous, repeat));
            }
            17 => {
                let repeat = 3 + usize::try_from(bits.bits(3)?)?;
                lengths.extend(std::iter::repeat_n(0, repeat));
            }
            18 => {
                let repeat = 11 + usize::try_from(bits.bits(7)?)?;
                lengths.extend(std::iter::repeat_n(0, repeat));
            }
            _ => return Err("a code length symbol is invalid".into()),
        }
    }
    if lengths.len() != total {
        return Err("a code length repeat runs past the tables".into());
    }
    let (literal_lengths, distance_lengths) = lengths.split_at(literal_count);
    Ok((
        Huffman::new(literal_lengths)?,
        Huffman::new(distance_lengths)?,
    ))
}

/// Reads the symbols of one compressed block into `out` until its end-of-block symbol.
fn inflate_block(
    bits: &mut Bits,
    out: &mut Vec<u8>,
    literals: &Huffman,
    distances: &Huffman,
) -> TestResult {
    loop {
        let symbol = literals.decode(bits)?;
        match symbol {
            0..=255 => out.push(u8::try_from(symbol)?),
            256 => return Ok(()),
            257..=285 => {
                let index = usize::from(symbol - 257);
                let length = usize::from(LENGTH_BASE[index])
                    + usize::try_from(bits.bits(u32::from(LENGTH_EXTRA[index]))?)?;
                let distance_symbol = usize::from(distances.decode(bits)?);
                let base = *DISTANCE_BASE
                    .get(distance_symbol)
                    .ok_or("a distance code is invalid")?;
                let distance = usize::from(base)
                    + usize::try_from(bits.bits(u32::from(DISTANCE_EXTRA[distance_symbol]))?)?;
                if distance > out.len() {
                    return Err("a back-reference reaches before the output".into());
                }
                let start = out.len() - distance;
                for offset in 0..length {
                    let byte = out[start + offset];
                    out.push(byte);
                }
            }
            _ => return Err("a literal or length code is invalid".into()),
        }
    }
}

/// Inflates a raw DEFLATE stream: stored, fixed-Huffman and dynamic-Huffman blocks.
fn inflate(deflated: &[u8]) -> TestResult<Vec<u8>> {
    let mut bits = Bits {
        bytes: deflated,
        position: 0,
    };
    let mut out = Vec::new();
    loop {
        let last = bits.bit()? == 1;
        match bits.bits(2)? {
            0 => {
                let start = bits.position.div_ceil(8);
                let header = deflated
                    .get(start..start + 4)
                    .ok_or("a stored block has no length")?;
                let length = usize::from(u16::from_le_bytes([header[0], header[1]]));
                let data_start = start + 4;
                let data = deflated
                    .get(data_start..data_start + length)
                    .ok_or("a stored block is short")?;
                out.extend_from_slice(data);
                bits.position = (data_start + length) * 8;
            }
            1 => {
                let (literals, distances) = fixed_tables()?;
                inflate_block(&mut bits, &mut out, &literals, &distances)?;
            }
            2 => {
                let (literals, distances) = dynamic_tables(&mut bits)?;
                inflate_block(&mut bits, &mut out, &literals, &distances)?;
            }
            _ => return Err("a DEFLATE block has the reserved type".into()),
        }
        if last {
            return Ok(out);
        }
    }
}

/// The Paeth predictor of the left, upper and upper-left bytes.
fn paeth(left: u8, up: u8, upper_left: u8) -> u8 {
    let estimate = i16::from(left) + i16::from(up) - i16::from(upper_left);
    let distance = |byte: u8| (estimate - i16::from(byte)).abs();
    let (to_left, to_up, to_upper_left) = (distance(left), distance(up), distance(upper_left));
    if to_left <= to_up && to_left <= to_upper_left {
        left
    } else if to_up <= to_upper_left {
        up
    } else {
        upper_left
    }
}

/// Undoes the scanline filters of `raw`, which holds `height` rows of one filter byte and `width` RGBA
/// pixels each, and returns the pixels row by row.
fn unfilter(raw: &[u8], width: usize, height: usize) -> TestResult<Vec<u8>> {
    let stride = width * 4;
    let mut rgba = Vec::with_capacity(stride * height);
    let mut previous = vec![0_u8; stride];
    for row in raw.chunks_exact(stride + 1).take(height) {
        let (&filter, line) = row.split_first().ok_or("an empty scanline")?;
        let mut current: Vec<u8> = Vec::with_capacity(stride);
        for (index, &byte) in line.iter().enumerate() {
            let left = if index >= 4 { current[index - 4] } else { 0 };
            let up = previous[index];
            let upper_left = if index >= 4 { previous[index - 4] } else { 0 };
            let value = match filter {
                0 => byte,
                1 => byte.wrapping_add(left),
                2 => byte.wrapping_add(up),
                3 => byte.wrapping_add(u8::try_from((u16::from(left) + u16::from(up)) / 2)?),
                4 => byte.wrapping_add(paeth(left, up, upper_left)),
                _ => return Err(format!("the scanline filter {filter} is unknown").into()),
            };
            current.push(value);
        }
        rgba.extend_from_slice(&current);
        previous = current;
    }
    if rgba.len() != stride * height {
        return Err("the image data is shorter than its header".into());
    }
    Ok(rgba)
}

/// Whether a pixel is visible and blue: a strong blue with little red or green.
fn is_blue([red, green, blue, alpha]: [u8; 4]) -> bool {
    alpha > 0 && blue >= 200 && red <= 100 && green <= 100
}

/// Whether a pixel is opaque and red: a strong red with little green or blue.
fn is_red([red, green, blue, alpha]: [u8; 4]) -> bool {
    alpha == 255 && red >= 200 && green <= 100 && blue <= 100
}

#[test]
fn the_png_export_draws_only_the_crop_and_keeps_the_picture_transparent_outside_the_box()
-> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (cropped_id, _, _) = scene(&application, Some(red_crop()))?;
    let cropped_reply = export(&application, &cropped_id, "png", None)?;
    assert_eq!(cropped_reply["outcome"], "ok", "{cropped_reply}");
    let cropped = decode_png(&content_bytes(&cropped_reply)?)?;
    let cropped_pixels: Vec<[u8; 4]> = cropped.pixels().collect();
    assert!(
        !cropped_pixels.iter().copied().any(is_blue),
        "the red crop draws no blue pixel"
    );
    assert!(
        cropped_pixels.iter().copied().any(is_red),
        "the red crop draws its red pixels"
    );
    let right = cropped
        .width
        .checked_sub(1)
        .ok_or("the picture has no width")?;
    assert_eq!(
        cropped.pixel(right, 0)?[3],
        0,
        "the picture is transparent outside the image box"
    );

    // The uncropped image draws its blue columns, so the blue check can see blue.
    let (plain_id, _, _) = scene(&application, None)?;
    let plain_reply = export(&application, &plain_id, "png", None)?;
    let plain = decode_png(&content_bytes(&plain_reply)?)?;
    assert!(
        plain.pixels().any(is_blue),
        "the uncropped image draws blue pixels"
    );
    Ok(())
}

/// The text that follows the first `key` in `text`, after any whitespace and one `/`, up to the first
/// character that is neither a letter nor a digit. The PDF writer puts values right after their keys,
/// as in `/Subtype/Image` and `/Width 4/Height 2`.
fn value_after(text: &str, key: &str) -> Option<String> {
    let rest = text.split_once(key)?.1.trim_start().trim_start_matches('/');
    Some(
        rest.chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect(),
    )
}

/// The subtype, width and height of each PDF object that names a subtype, in file order. Each object
/// is read from its `/Subtype` to the `endobj` after it, so a value of another object is not taken.
fn subtype_sizes(pdf: &[u8]) -> Vec<(String, String, String)> {
    let text = String::from_utf8_lossy(pdf);
    text.match_indices("/Subtype")
        .map(|(position, _)| {
            let end = text[position..]
                .find("endobj")
                .map_or(text.len(), |offset| position + offset);
            let object = &text[position..end];
            (
                value_after(object, "/Subtype").unwrap_or_default(),
                value_after(object, "/Width").unwrap_or_default(),
                value_after(object, "/Height").unwrap_or_default(),
            )
        })
        .collect()
}

#[test]
fn the_pdf_export_clips_the_crop_and_embeds_the_whole_png() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, _, _) = scene(&application, Some(red_crop()))?;
    let reply = export(&application, &id, "pdf", None)?;
    let pdf = content_bytes(&reply)?;
    let dictionaries = subtype_sizes(&pdf);
    let whole = (
        "Image".to_owned(),
        PIXEL_WIDTH.to_string(),
        PIXEL_HEIGHT.to_string(),
    );
    assert!(
        dictionaries.contains(&whole),
        "the PDF embeds the whole 4 x 2 PNG, so the notice that the hidden pixels remain is true; \
         the subtype, width and height of its objects: {dictionaries:?}"
    );
    let cropped = ("Image".to_owned(), "2".to_owned(), "2".to_owned());
    assert!(
        !dictionaries.contains(&cropped),
        "the PDF does not embed the cropped 2 x 2 region alone: {dictionaries:?}"
    );
    Ok(())
}

#[test]
fn svg_and_pdf_exports_name_the_hidden_pixels_and_png_does_not() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let (id, image, line) = scene(&application, Some(red_crop()))?;

    let svg = export(&application, &id, "svg", None)?;
    assert_eq!(svg["outcome"], "partial", "{svg}");
    assert_eq!(svg["model_id"], SVG_MODEL, "{svg}");
    assert!(svg["result"]["content"].is_string(), "{svg}");
    let svg_losses = losses_of(&svg)?;
    let last = svg_losses.last().ok_or("the SVG reply lists no loss")?;
    assert_notice(last, &image, "the SVG export");
    assert_eq!(
        svg_losses
            .iter()
            .filter(|loss| loss["feature"] == NOTICE)
            .count(),
        1,
        "the SVG export lists the notice once: {svg}"
    );

    let png = export(&application, &id, "png", None)?;
    assert!(
        losses_of(&png)?
            .iter()
            .all(|loss| loss["feature"] != NOTICE),
        "a PNG keeps only the visible pixels, so it names no hidden pixels: {png}"
    );

    let pdf = export(&application, &id, "pdf", None)?;
    assert_eq!(pdf["outcome"], "partial", "{pdf}");
    let first = losses_of(&pdf)?
        .first()
        .ok_or("the PDF reply lists no loss")?;
    assert_notice(first, &image, "the PDF export");

    let region = json!({"kind": "selection", "selection": {"objects": [line]}});
    let region_svg = export(&application, &id, "svg", Some(region))?;
    assert_eq!(region_svg["outcome"], "partial", "{region_svg}");
    let region_last = losses_of(&region_svg)?
        .last()
        .ok_or("the region reply lists no loss")?;
    assert_notice(
        region_last,
        &image,
        "an SVG of a region that excludes the image",
    );

    let (plain, _, _) = scene(&application, None)?;
    let plain_svg = export(&application, &plain, "svg", None)?;
    assert_eq!(plain_svg["outcome"], "ok", "{plain_svg}");
    assert_eq!(plain_svg["loss_report"], json!([]), "{plain_svg}");
    Ok(())
}

/// The golden drawings: the SVG and the scene layout of the eight oriented, cropped images.
#[test]
fn the_eight_orientation_cropped_drawing_matches_its_goldens() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = create(&application)?;
    let adds: Vec<Value> = (0..8_u32)
        .map(|step| add_image_command((f64::from(step) * 60.0, 0.0), (40.0, 20.0)))
        .collect();
    apply_ok(&application, &id, Value::Array(adds))?;
    let images = ids_of_kind(&snapshot(&application, &id)?, "image")?;
    let crop_commands: Vec<Value> = images
        .iter()
        .enumerate()
        .map(|(index, image)| crop_command(image, Some(crops()[index % 2])))
        .collect();
    apply_ok(&application, &id, Value::Array(crop_commands))?;
    for (image, orientation) in images.iter().zip(Orientation::all()) {
        orient(&application, &id, image, orientation)?;
    }

    let view = application.document(&id)?.document;
    let content = render_drawing(&view).content;
    let (layout, _) = layout_and_view_box(&view);
    let drawn: Vec<&ObjectLayout> = layout
        .objects
        .iter()
        .filter(|object| matches!(object, ObjectLayout::Image { .. }))
        .collect();
    let mut layout_text = serde_json::to_string_pretty(&drawn)?;
    layout_text.push('\n');
    check_goldens(&[
        ("image-crops.svg", content),
        ("image-crops-layout.json", layout_text),
    ])
}

/// The directory of the committed SVG golden drawings.
fn fixture_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svg")
}

/// Compares each named golden with its content. A blessing run writes every file and then fails, so
/// that it is never mistaken for a pass.
fn check_goldens(files: &[(&str, String)]) -> TestResult {
    let bless = std::env::var_os(BLESS).is_some();
    let directory = fixture_directory();
    let mut problems = Vec::new();
    for (name, content) in files {
        if bless {
            fs::create_dir_all(&directory)?;
            fs::write(directory.join(name), content)?;
            problems.push(format!("blessed {name}"));
            continue;
        }
        match fs::read_to_string(directory.join(name)) {
            Ok(committed) if committed == *content => {}
            Ok(_) => problems.push(format!(
                "{name} differs from the drawing; review the change, then bless with {BLESS}=1"
            )),
            Err(error) => problems.push(format!("{name} cannot be read: {error}")),
        }
    }
    if bless {
        problems.push(format!(
            "{BLESS} is set, so the files were written; this run fails by design, rerun without it"
        ));
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    Ok(())
}
