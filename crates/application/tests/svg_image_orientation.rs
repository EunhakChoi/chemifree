//! Image orientation (T3 R4, decisions 2, 3 and 5). A new image has the identity orientation in its
//! snapshot and in `render.scene`, and those replies and the SVG export name the bumped models. Each
//! of the eight orientations draws the stored PNG onto its displayed box, with each PNG corner where
//! the mirror-then-turn model puts it. An identity image keeps today's element, and the view box is
//! the union of the displayed boxes whatever the orientations are. The eight-orientation drawing and
//! its layout entries are committed. A run with `CHEMIFREE_BLESS_SVG=1` writes both fixtures and then
//! fails, as `svg_render.rs` does.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use chemifree_application::svg::{ObjectLayout, ViewBox, layout_and_view_box, render_drawing};
use chemifree_application::{Application, DocumentView, ImageOrientationView, SceneObjectView};
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec};
use serde_json::{Value, json};

#[path = "support/svg_goldens.rs"]
mod svg_goldens;

use svg_goldens::{PNG, scene_image_commands};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult = Result<(), Box<dyn Error>>;

/// The environment variable that rewrites the two fixtures; the blessing run then fails.
const BLESS: &str = "CHEMIFREE_BLESS_SVG";
/// The slack allowed when a computed coordinate is compared with a drawn one.
const EPSILON: f64 = 1e-9;
/// The model of the drawing's markup, and the model of the layout that `render.scene` returns.
const SVG_MODEL_ID: &str = "chemifree-svg-11";
const SCENE_MODEL_ID: &str = "chemifree-scene-10";
/// The identity orientation: the stored PNG is drawn as it is stored.
const IDENTITY: ImageOrientationView = ImageOrientationView {
    quarter_turns: 0,
    reflected: false,
};
/// The size of each image box in pt. The boxes are not square, so an odd quarter turn swaps the
/// sides of the drawn PNG.
const BOX_WIDTH_PT: u32 = 20;
const BOX_HEIGHT_PT: u32 = 10;
/// The distance between the origins of neighbouring boxes along x, in pt.
const BOX_STEP_PT: u32 = 30;

/// A rectangle in pt: its top-left corner and its size.
#[derive(Clone, Copy, Debug)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// The displayed box of the image at position `index` in the eight-orientation drawing.
fn displayed_box(index: u32) -> Rect {
    Rect {
        x: f64::from(BOX_STEP_PT * index),
        y: 0.0,
        width: f64::from(BOX_WIDTH_PT),
        height: f64::from(BOX_HEIGHT_PT),
    }
}

/// A corner of the stored PNG or of a displayed box.
#[derive(Clone, Copy, Debug)]
enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl Corner {
    const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomRight,
        Corner::BottomLeft,
    ];

    /// The corner in unit square coordinates: `u` to the right and `v` down, each 0 or 1.
    fn unit(self) -> (f64, f64) {
        match self {
            Corner::TopLeft => (0.0, 0.0),
            Corner::TopRight => (1.0, 0.0),
            Corner::BottomRight => (1.0, 1.0),
            Corner::BottomLeft => (0.0, 1.0),
        }
    }
}

/// The corner of the displayed box where the stored PNG's top-left corner lands, per orientation
/// (decision 2). The table is written out by hand, as the reference for `landing`.
const TOP_LEFT_LANDS_ON: [(u8, bool, Corner); 8] = [
    (0, false, Corner::TopLeft),
    (1, false, Corner::TopRight),
    (2, false, Corner::BottomRight),
    (3, false, Corner::BottomLeft),
    (0, true, Corner::TopRight),
    (1, true, Corner::BottomRight),
    (2, true, Corner::BottomLeft),
    (3, true, Corner::TopLeft),
];

/// The eight orientations: each quarter-turn count, unreflected and then reflected.
fn all_orientations() -> Vec<ImageOrientationView> {
    (0..4_u8)
        .flat_map(|quarter_turns| {
            [false, true].map(|reflected| ImageOrientationView {
                quarter_turns,
                reflected,
            })
        })
        .collect()
}

/// Where the stored PNG's corner `point` (unit square coordinates) lands in the displayed box. It is
/// mirrored left-right when `reflected`, then turned clockwise `quarter_turns` times about the centre
/// (decision 2). One clockwise quarter turn on screen, with y down, maps (u, v) to (1 - v, u).
fn landing(point: (f64, f64), orientation: ImageOrientationView) -> (f64, f64) {
    let (u, v) = point;
    let mut landed = if orientation.reflected {
        (1.0 - u, v)
    } else {
        (u, v)
    };
    for _ in 0..orientation.quarter_turns {
        landed = (1.0 - landed.1, landed.0);
    }
    landed
}

/// The point of `displayed` at the unit square coordinates `(u, v)`.
fn point_in(displayed: Rect, (u, v): (f64, f64)) -> (f64, f64) {
    (
        displayed.x + u * displayed.width,
        displayed.y + v * displayed.height,
    )
}

/// The corner that the stored PNG's top-left corner lands on under `orientation`, from the table.
fn top_left_lands_on(orientation: ImageOrientationView) -> Result<Corner, Box<dyn Error>> {
    TOP_LEFT_LANDS_ON
        .iter()
        .find(|(quarter_turns, reflected, _)| {
            *quarter_turns == orientation.quarter_turns && *reflected == orientation.reflected
        })
        .map(|(_, _, corner)| *corner)
        .ok_or_else(|| format!("the table has no landing for {orientation:?}").into())
}

/// The matrix of an SVG `transform="matrix(a b c d e f)"`, as `[a, b, c, d, e, f]`.
fn parse_matrix(value: &str) -> Result<[f64; 6], Box<dyn Error>> {
    let inner = value
        .strip_prefix("matrix(")
        .and_then(|rest| rest.strip_suffix(')'))
        .ok_or_else(|| format!("the transform {value} is not a matrix(...)"))?;
    let numbers = inner
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<f64>, _>>()?;
    let count = numbers.len();
    <[f64; 6]>::try_from(numbers)
        .map_err(|_| format!("a matrix has six numbers, {value} has {count}").into())
}

/// Where `matrix` puts the point `(x, y)`.
fn apply(matrix: [f64; 6], x: f64, y: f64) -> (f64, f64) {
    let [a, b, c, d, e, f] = matrix;
    (a * x + c * y + e, b * x + d * y + f)
}

/// The number that attribute `name` of `node` holds.
fn attribute_number(node: roxmltree::Node, name: &str) -> Result<f64, Box<dyn Error>> {
    let value = node
        .attribute(name)
        .ok_or_else(|| format!("an <image> has no {name} attribute"))?;
    Ok(value.parse::<f64>()?)
}

/// One `<image>` of a drawing, read into numbers: its rectangle, and its transform when it has one.
#[derive(Debug)]
struct DrawnImage {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    transform: Option<[f64; 6]>,
}

/// Reads one `<image>` element.
fn read_image(node: roxmltree::Node) -> Result<DrawnImage, Box<dyn Error>> {
    let transform = node.attribute("transform").map(parse_matrix).transpose()?;
    Ok(DrawnImage {
        x: attribute_number(node, "x")?,
        y: attribute_number(node, "y")?,
        width: attribute_number(node, "width")?,
        height: attribute_number(node, "height")?,
        transform,
    })
}

/// The `<image>` elements of `content`, in document order.
fn drawn_images(content: &str) -> Result<Vec<DrawnImage>, Box<dyn Error>> {
    let document = roxmltree::Document::parse(content)?;
    let images = document
        .descendants()
        .filter(|node| node.tag_name().name() == "image")
        .map(read_image)
        .collect::<Result<Vec<DrawnImage>, Box<dyn Error>>>()?;
    Ok(images)
}

/// Whether two numbers agree to within `EPSILON`.
fn close(left: f64, right: f64) -> bool {
    (left - right).abs() < EPSILON
}

/// Asserts that `actual`, the number `name` of `label`, agrees with `expected`.
fn assert_close(label: &str, name: &str, actual: f64, expected: f64) {
    assert!(
        close(actual, expected),
        "{label}: {name} is {actual}, expected {expected}"
    );
}

/// Checks that `image` draws the stored PNG with `orientation` onto `displayed`. The identity keeps
/// the box and writes no transform. Any other orientation draws the PNG at the origin of its own
/// rectangle, with the sides of an odd turn swapped, and its matrix puts each PNG corner where
/// `landing` puts it. The top-left corner must also land where `TOP_LEFT_LANDS_ON` says.
fn check_drawn_image(
    label: &str,
    image: &DrawnImage,
    displayed: Rect,
    orientation: ImageOrientationView,
) -> TestResult {
    if orientation == IDENTITY {
        assert!(
            image.transform.is_none(),
            "{label}: the identity writes no transform, got {:?}",
            image.transform
        );
        assert_close(label, "x", image.x, displayed.x);
        assert_close(label, "y", image.y, displayed.y);
        assert_close(label, "width", image.width, displayed.width);
        assert_close(label, "height", image.height, displayed.height);
        return Ok(());
    }
    let (drawn_width, drawn_height) = if orientation.quarter_turns % 2 == 1 {
        (displayed.height, displayed.width)
    } else {
        (displayed.width, displayed.height)
    };
    assert_close(label, "x", image.x, 0.0);
    assert_close(label, "y", image.y, 0.0);
    assert_close(label, "width", image.width, drawn_width);
    assert_close(label, "height", image.height, drawn_height);
    let matrix = image
        .transform
        .ok_or_else(|| format!("{label}: a non-identity image writes no transform"))?;
    let (landed_x, landed_y) = apply(matrix, 0.0, 0.0);
    let (expected_x, expected_y) = point_in(displayed, top_left_lands_on(orientation)?.unit());
    assert_close(label, "top-left landing x", landed_x, expected_x);
    assert_close(label, "top-left landing y", landed_y, expected_y);
    for corner in Corner::ALL {
        let (u, v) = corner.unit();
        let (x, y) = apply(matrix, u * drawn_width, v * drawn_height);
        let (expected_x, expected_y) = point_in(displayed, landing(corner.unit(), orientation));
        assert_close(label, &format!("{corner:?} corner x"), x, expected_x);
        assert_close(label, &format!("{corner:?} corner y"), y, expected_y);
    }
    Ok(())
}

/// An application with the PNG decoder that the image commands need.
fn app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
        .with_image_decoder(EmbeddedPngDecoder)
}

/// `app` with the SMILES codec connected, which makes `document.export` executable (as in
/// `render_scene.rs`).
fn exporting_app(directory: &Path) -> App {
    app(directory).with_smiles_codec(OpenSmilesCodec)
}

/// Sends one request and returns its reply as JSON. A request id holds only letters, digits, `-`
/// and `_`, so it is the operation name with its dots replaced.
fn call(application: &App, operation: &str, parameters: Value) -> Result<Value, Box<dyn Error>> {
    let request = json!({
        "contract": 1,
        "request_id": operation.replace('.', "-"),
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    Ok(serde_json::to_value(
        application.execute(request.to_string().as_bytes()),
    )?)
}

/// Creates a document, applies `commands` to it in one transaction, and returns its id.
fn build(application: &App, commands: Value) -> Result<String, Box<dyn Error>> {
    let created = call(application, "document.create", json!({}))?;
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or_else(|| format!("document.create replied without a document id: {created}"))?
        .to_owned();
    let reply = call(
        application,
        "document.transaction",
        json!({"document_id": id, "expected_revision": 0, "commands": commands}),
    )?;
    if reply["outcome"] != "ok" {
        return Err(format!("the transaction was refused: {reply}").into());
    }
    Ok(id)
}

/// The working copy of document `id`, as the application reads it.
fn view_of(application: &App, id: &str) -> Result<DocumentView, Box<dyn Error>> {
    Ok(application.document(id)?.document)
}

/// An `add_image` command for a PNG box of `BOX_WIDTH_PT` by `BOX_HEIGHT_PT` pt at (`x`, `y`).
fn image_at(x: u32, y: u32) -> Value {
    json!({
        "op": "add_image",
        "mime_type": "image/png",
        "data_base64": PNG,
        "origin": {"x": x, "y": y},
        "size_pt": {"x": BOX_WIDTH_PT, "y": BOX_HEIGHT_PT},
    })
}

/// `count` image boxes in a row: box `i` is `displayed_box(i)`. `add_image` gives each the identity.
fn box_commands(count: u32) -> Value {
    let commands: Vec<Value> = (0..count)
        .map(|index| image_at(BOX_STEP_PT * index, 0))
        .collect();
    Value::Array(commands)
}

/// Sets the orientation of the image objects of `view`, in scene order, to `orientations`. The
/// orientations are set on the view itself, so the drawing is checked for every orientation without
/// going through a selection transform.
fn set_orientations(view: &mut DocumentView, orientations: &[ImageOrientationView]) -> TestResult {
    let mut slots = view
        .scene
        .objects
        .iter_mut()
        .filter_map(|object| match object {
            SceneObjectView::Image { orientation, .. } => Some(orientation),
            _ => None,
        });
    for orientation in orientations {
        let slot = slots
            .next()
            .ok_or("the view holds fewer images than orientations")?;
        *slot = *orientation;
    }
    if slots.next().is_some() {
        return Err("the view holds more images than orientations".into());
    }
    Ok(())
}

/// A document of one image box per entry of `orientations`, as a view whose i-th image has the i-th
/// orientation.
fn oriented_view(orientations: &[ImageOrientationView]) -> Result<DocumentView, Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let count = u32::try_from(orientations.len())?;
    let id = build(&application, box_commands(count))?;
    let mut view = view_of(&application, &id)?;
    set_orientations(&mut view, orientations)?;
    Ok(view)
}

/// The orientation of each image object of `view`, in scene order.
fn view_orientations(view: &DocumentView) -> Vec<ImageOrientationView> {
    view.scene
        .objects
        .iter()
        .filter_map(|object| match object {
            SceneObjectView::Image { orientation, .. } => Some(*orientation),
            _ => None,
        })
        .collect()
}

/// The orientation of each image entry of a layout, in paint order.
fn layout_orientations(objects: &[ObjectLayout]) -> Vec<ImageOrientationView> {
    objects
        .iter()
        .filter_map(|object| match object {
            ObjectLayout::Image { orientation, .. } => Some(*orientation),
            _ => None,
        })
        .collect()
}

/// `objects` with each image's orientation replaced by the identity, so that only the geometry is
/// compared.
fn without_orientations(objects: &[ObjectLayout]) -> Vec<ObjectLayout> {
    objects
        .iter()
        .map(|object| match object {
            ObjectLayout::Image {
                id,
                x,
                y,
                width,
                height,
                crop,
                ..
            } => ObjectLayout::Image {
                id: id.clone(),
                x: *x,
                y: *y,
                width: *width,
                height: *height,
                orientation: IDENTITY,
                crop: *crop,
            },
            other => other.clone(),
        })
        .collect()
}

/// The entries of `entries`, a JSON array, whose `kind` is `kind`.
fn entries_of_kind<'a>(entries: &'a Value, kind: &str) -> Result<Vec<&'a Value>, Box<dyn Error>> {
    let array = entries
        .as_array()
        .ok_or("the entries are not a JSON array")?;
    Ok(array.iter().filter(|entry| entry["kind"] == kind).collect())
}

/// The only entry of `entries`, a JSON array, whose `kind` is `kind`.
fn sole_entry<'a>(entries: &'a Value, kind: &str) -> Result<&'a Value, Box<dyn Error>> {
    let found = entries_of_kind(entries, kind)?;
    match found.as_slice() {
        [entry] => Ok(*entry),
        _ => Err(format!("expected one {kind} entry, found {}", found.len()).into()),
    }
}

/// The directory of the committed SVG fixtures.
fn fixture_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svg")
}

/// Compares each named fixture with its content. A blessing run writes every file and then fails.
fn check_fixtures(files: &[(&str, String)]) -> TestResult {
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

#[test]
fn image_snapshot_and_render_scene_carry_the_identity_orientation() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = build(&application, json!([image_at(0, 0)]))?;
    let identity = json!({"quarter_turns": 0, "reflected": false});

    let snapshot = call(
        &application,
        "document.snapshot",
        json!({"document_id": id}),
    )?;
    let snapshot_image = sole_entry(&snapshot["result"]["document"]["scene"]["objects"], "image")?;
    assert_eq!(
        snapshot_image["orientation"], identity,
        "the snapshot's image object: {snapshot_image}"
    );

    let scene = call(&application, "render.scene", json!({"document_id": id}))?;
    assert_eq!(scene["model_id"], SCENE_MODEL_ID, "{scene}");
    assert_eq!(scene["result"]["model"], SCENE_MODEL_ID, "{scene}");
    let laid_out = sole_entry(&scene["result"]["layout"]["objects"], "image")?;
    assert_eq!(
        laid_out["orientation"], identity,
        "the layout's image entry: {laid_out}"
    );

    let export = call(
        &application,
        "document.export",
        json!({"format": "svg", "document_id": id}),
    )?;
    assert_eq!(export["outcome"], "ok", "{export}");
    assert_eq!(export["model_id"], SVG_MODEL_ID, "{export}");
    Ok(())
}

#[test]
fn every_orientation_maps_the_png_onto_its_displayed_box() -> TestResult {
    let orientations = all_orientations();
    let view = oriented_view(&orientations)?;
    let drawing = render_drawing(&view);
    let images = drawn_images(&drawing.content)?;
    assert_eq!(
        images.len(),
        orientations.len(),
        "the drawing holds one <image> per image object"
    );
    for (position, (image, orientation)) in images.iter().zip(&orientations).enumerate() {
        let index = u32::try_from(position)?;
        let label = format!("image {index} with {orientation:?}");
        check_drawn_image(&label, image, displayed_box(index), *orientation)?;
    }

    let json = serde_json::to_value(&view)?;
    let entries = entries_of_kind(&json["scene"]["objects"], "image")?;
    assert_eq!(
        entries.len(),
        orientations.len(),
        "the snapshot holds one image object per orientation"
    );
    for (entry, orientation) in entries.iter().zip(&orientations) {
        assert_eq!(
            entry["orientation"],
            json!({"quarter_turns": orientation.quarter_turns, "reflected": orientation.reflected}),
            "the snapshot's image object carries its orientation"
        );
    }
    Ok(())
}

#[test]
fn identity_orientation_keeps_todays_image_bytes() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = build(&application, scene_image_commands())?;
    let content = render_drawing(&view_of(&application, &id)?).content;
    let expected = format!(
        r#"<image x="0" y="30" width="20" height="10" preserveAspectRatio="none" xlink:href="data:image/png;base64,{PNG}"/>"#
    );
    let image_lines: Vec<&str> = content
        .lines()
        .filter(|line| line.starts_with("<image "))
        .collect();
    assert_eq!(
        image_lines,
        [expected.as_str()],
        "the identity image writes today's element, with no transform"
    );
    Ok(())
}

#[test]
fn orientation_does_not_change_the_view_box() -> TestResult {
    let orientations = all_orientations();
    let oriented = oriented_view(&orientations)?;
    let identity_orientations: Vec<ImageOrientationView> =
        orientations.iter().map(|_| IDENTITY).collect();
    let identity = oriented_view(&identity_orientations)?;

    let (oriented_layout, oriented_box) = layout_and_view_box(&oriented);
    let (identity_layout, identity_box) = layout_and_view_box(&identity);
    assert_eq!(
        oriented_box, identity_box,
        "the view box does not depend on the orientations"
    );
    assert_eq!(
        oriented_box,
        ViewBox {
            x: 0.0,
            y: 0.0,
            width: 230.0,
            height: 10.0,
        },
        "the view box is the union of the eight displayed boxes: x 0 to 230, y 0 to 10"
    );

    assert_eq!(
        layout_orientations(&oriented_layout.objects),
        view_orientations(&oriented),
        "each layout image entry carries the orientation of its view object"
    );
    let mut geometry = oriented_layout;
    geometry.objects = without_orientations(&geometry.objects);
    assert_eq!(
        geometry, identity_layout,
        "the two layouts differ only in the image orientations"
    );
    Ok(())
}

#[test]
fn eight_orientation_golden_matches() -> TestResult {
    let view = oriented_view(&all_orientations())?;
    let content = render_drawing(&view).content;
    let (layout, _) = layout_and_view_box(&view);
    let images: Vec<&ObjectLayout> = layout
        .objects
        .iter()
        .filter(|object| matches!(object, ObjectLayout::Image { .. }))
        .collect();
    let mut layout_text = serde_json::to_string_pretty(&images)?;
    layout_text.push('\n');
    check_fixtures(&[
        ("image-orientations.svg", content),
        ("image-orientations-layout.json", layout_text),
    ])
}
