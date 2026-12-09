//! Image transforms (T3 R4b): the orientation that a selection transform gives an image, where its
//! drawn PNG corners land on the page, the atomic refusal of off-quarter turns, and undo, redo and
//! the plan. The external PNG decoder is a fixed fake because transform rules never read pixels.
use chemifree_domain::document::{
    Command, Document, DocumentId, EditError, ObjectId, Outcome, Point,
};
use chemifree_domain::image::{
    Image, ImageOrientation, ImageSize, PngCache, PngDecoder, PngMetadata,
};
use chemifree_domain::scene::{Graphic, GraphicShape, SceneObject, Selection, SelectionTransform};
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

/// The linear part `[a, b, c, d]` of the SVG `matrix` that draws the stored PNG for each
/// orientation, indexed by `quarter_turns * 2 + reflected`. Copied from `orientation_matrix` in
/// crates/application/src/svg/writer.rs, which writes `None` for the identity.
const R4A_MATRICES: [[i8; 4]; 8] = [
    [1, 0, 0, 1],
    [-1, 0, 0, 1],
    [0, 1, -1, 0],
    [0, -1, -1, 0],
    [-1, 0, 0, -1],
    [1, 0, 0, -1],
    [0, -1, 1, 0],
    [0, 1, 1, 0],
];

/// The corners of the stored PNG in its own frame, each component `±1`.
const CORNERS: [(f64, f64); 4] = [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)];

/// A page transform written out from its documented formula about a pivot `(px, py)`. The
/// expectations use these formulas, not the production matrices they check.
#[derive(Clone, Copy)]
enum PageMap {
    /// `(x, y)`.
    Same,
    /// A clockwise quarter turn: `(px + py - y, py - px + x)`. It swaps the displayed box.
    QuarterTurn,
    /// A half turn: `(2px - x, 2py - y)`.
    HalfTurn,
    /// A clockwise 270-degree turn: `(px - py + y, py + px - x)`. It swaps the displayed box.
    ThreeQuarterTurn,
    /// The mirror across `y = py`: `(x, 2py - y)`.
    Horizontal,
    /// The mirror across `x = px`: `(2px - x, y)`.
    Vertical,
}

impl PageMap {
    fn apply(self, (px, py): (f64, f64), (x, y): (f64, f64)) -> (f64, f64) {
        match self {
            Self::Same => (x, y),
            Self::QuarterTurn => (px + py - y, py - px + x),
            Self::HalfTurn => (2. * px - x, 2. * py - y),
            Self::ThreeQuarterTurn => (px - py + y, py + px - x),
            Self::Horizontal => (x, 2. * py - y),
            Self::Vertical => (2. * px - x, y),
        }
    }

    fn swaps_box(self) -> bool {
        matches!(self, Self::QuarterTurn | Self::ThreeQuarterTurn)
    }
}

/// The transforms that the drawing cases apply, each with its page map.
const PAGE_CASES: [(SelectionTransform, PageMap); 7] = [
    (SelectionTransform::Rotate { degrees: 0. }, PageMap::Same),
    (
        SelectionTransform::Rotate { degrees: 90. },
        PageMap::QuarterTurn,
    ),
    (
        SelectionTransform::Rotate { degrees: 180. },
        PageMap::HalfTurn,
    ),
    (
        SelectionTransform::Rotate { degrees: 270. },
        PageMap::ThreeQuarterTurn,
    ),
    (
        SelectionTransform::Rotate { degrees: -90. },
        PageMap::ThreeQuarterTurn,
    ),
    (SelectionTransform::ReflectHorizontal, PageMap::Horizontal),
    (SelectionTransform::ReflectVertical, PageMap::Vertical),
];

/// Stands in for the external PNG decoder port with a valid 1 x 1 PNG.
struct FixedPng;

impl PngDecoder for FixedPng {
    fn validate(&self, _data_base64: &str) -> Result<PngMetadata, String> {
        Ok(PngMetadata {
            width: 1,
            height: 1,
            compressed_bytes: 69,
        })
    }
}

/// All eight valid orientations: quarter turns 0..=3, with and without the left-right mirror.
fn all_orientations() -> impl Iterator<Item = ImageOrientation> {
    (0..=3u8).flat_map(|quarter_turns| {
        [false, true].map(move |reflected| ImageOrientation {
            quarter_turns,
            reflected,
        })
    })
}

fn new_document() -> Result<Document, Box<dyn Error>> {
    let id = DocumentId::parse("image").ok_or("document id must be valid")?;
    Ok(Document::new(id, "Image")?)
}

fn object(serial: u32) -> Result<ObjectId, Box<dyn Error>> {
    Ok(ObjectId::from_serial(serial).ok_or("object serial must be positive")?)
}

/// The identifier that the next object added to `document` receives.
fn next_object_id(document: &Document) -> Result<ObjectId, Box<dyn Error>> {
    object(document.numbering().next_object)
}

/// The 10 x 20 pt image at (1, 2) that `Image::new` builds, drawn with `orientation`.
fn oriented_image(orientation: ImageOrientation) -> Result<Image, Box<dyn Error>> {
    let asset = PngCache::default().decode("AAAA", &FixedPng)?;
    Ok(
        Image::new(asset, Point::new(1., 2.)?, ImageSize::new(10., 20.)?)?
            .with_orientation(orientation)?,
    )
}

/// Adds `image` at the root and returns the identifier it received.
fn add_image(document: &mut Document, image: Image) -> Result<ObjectId, Box<dyn Error>> {
    let id = next_object_id(document)?;
    document.apply(&[Command::AddImage {
        image,
        parent: None,
        index: None,
    }])?;
    Ok(id)
}

/// Adds `graphic` at the root and returns the identifier it received.
fn add_graphic(document: &mut Document, graphic: Graphic) -> Result<ObjectId, Box<dyn Error>> {
    let id = next_object_id(document)?;
    document.apply(&[Command::AddGraphic {
        graphic,
        parent: None,
        index: None,
    }])?;
    Ok(id)
}

fn selection_of(objects: &[ObjectId]) -> Selection {
    Selection {
        objects: objects.iter().copied().collect(),
        ..Selection::default()
    }
}

fn transform_command(
    selection: &Selection,
    pivot: Point,
    transform: SelectionTransform,
) -> Command {
    Command::TransformSelection {
        selection: selection.clone(),
        instance: None,
        pivot,
        transform,
    }
}

fn stored_image(document: &Document, id: ObjectId) -> Result<Image, Box<dyn Error>> {
    match document.object(id) {
        Some(SceneObject::Image(image)) => Ok(image.clone()),
        _ => Err("object must be a stored image".into()),
    }
}

/// The R4a linear part of the drawing of `orientation`.
fn r4a_matrix(orientation: ImageOrientation) -> Result<[i8; 4], Box<dyn Error>> {
    let index = usize::from(orientation.quarter_turns) * 2 + usize::from(orientation.reflected);
    Ok(*R4A_MATRICES
        .get(index)
        .ok_or("R4a draws no matrix for this orientation")?)
}

/// Where the PNG corner `corner` lands on the page once `image` is drawn. The stored PNG fills a
/// frame centered on the box, whose width and height swap for an odd quarter turn, and the
/// orientation's linear part maps the frame offset `(lx, ly)` to `(a*lx + c*ly, b*lx + d*ly)`.
fn drawn_corner(image: &Image, (u, v): (f64, f64)) -> Result<(f64, f64), Box<dyn Error>> {
    let (box_width, box_height) = (image.size_pt.x(), image.size_pt.y());
    let (frame_width, frame_height) = if image.orientation.quarter_turns % 2 == 1 {
        (box_height, box_width)
    } else {
        (box_width, box_height)
    };
    let center_x = image.origin.x() + box_width / 2.;
    let center_y = image.origin.y() + box_height / 2.;
    let [a, b, c, d] = r4a_matrix(image.orientation)?;
    let (lx, ly) = (u * frame_width / 2., v * frame_height / 2.);
    Ok((
        center_x + f64::from(a) * lx + f64::from(c) * ly,
        center_y + f64::from(b) * lx + f64::from(d) * ly,
    ))
}

#[test]
fn image_orientation_matches_the_r4a_matrix_table_for_every_orientation_and_transform() -> TestResult
{
    let transforms: [(SelectionTransform, [i8; 4]); 12] = [
        (SelectionTransform::Rotate { degrees: 0. }, [1, 0, 0, 1]),
        (SelectionTransform::Rotate { degrees: 360. }, [1, 0, 0, 1]),
        (SelectionTransform::Rotate { degrees: -720. }, [1, 0, 0, 1]),
        (SelectionTransform::Rotate { degrees: 90. }, [0, 1, -1, 0]),
        (SelectionTransform::Rotate { degrees: -270. }, [0, 1, -1, 0]),
        (SelectionTransform::Rotate { degrees: 450. }, [0, 1, -1, 0]),
        (SelectionTransform::Rotate { degrees: 180. }, [-1, 0, 0, -1]),
        (
            SelectionTransform::Rotate { degrees: -180. },
            [-1, 0, 0, -1],
        ),
        (SelectionTransform::Rotate { degrees: 270. }, [0, -1, 1, 0]),
        (SelectionTransform::Rotate { degrees: -90. }, [0, -1, 1, 0]),
        (SelectionTransform::ReflectHorizontal, [1, 0, 0, -1]),
        (SelectionTransform::ReflectVertical, [-1, 0, 0, 1]),
    ];
    for (transform, [ta, tb, tc, td]) in transforms {
        for before in all_orientations() {
            let after = transform
                .image_orientation(before)?
                .ok_or("a quarter-turn or mirror transform must orient every image")?;
            assert!(
                after.quarter_turns <= 3,
                "{transform:?} gave quarter_turns {} for {before:?}",
                after.quarter_turns
            );
            let [ma, mb, mc, md] = r4a_matrix(before)?;
            // T * M: the transform's linear part times the orientation's, by [a, b, c, d].
            let expected = [
                ta * ma + tc * mb,
                tb * ma + td * mb,
                ta * mc + tc * md,
                tb * mc + td * md,
            ];
            assert_eq!(
                r4a_matrix(after)?,
                expected,
                "{transform:?} applied to {before:?} must draw as the page transform does"
            );
        }
    }
    Ok(())
}

#[test]
fn image_orientation_is_none_off_quarter_turns_and_refuses_non_finite_angles() -> TestResult {
    for degrees in [45., -30., 90.5, 1e-9] {
        for before in all_orientations() {
            assert_eq!(
                SelectionTransform::Rotate { degrees }.image_orientation(before)?,
                None,
                "{degrees} degrees is not a quarter turn, so {before:?} has no orientation"
            );
        }
    }
    for degrees in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for before in all_orientations() {
            assert_eq!(
                SelectionTransform::Rotate { degrees }.image_orientation(before),
                Err(EditError::TransformInvalidAngle),
                "{degrees} degrees must be refused as an invalid angle for {before:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn transformed_images_keep_every_drawn_png_corner_under_the_page_transform() -> TestResult {
    let pivot = Point::new(3., -4.)?;
    let pivot_xy = (pivot.x(), pivot.y());
    for orientation in all_orientations() {
        for (transform, page) in PAGE_CASES {
            let mut document = new_document()?;
            let id = add_image(&mut document, oriented_image(orientation)?)?;
            let before = stored_image(&document, id)?;
            document.apply(&[transform_command(&selection_of(&[id]), pivot, transform)])?;
            let after = stored_image(&document, id)?;

            assert_eq!(
                after.asset, before.asset,
                "{transform:?} must keep the PNG source"
            );
            let (x, y) = (before.origin.x(), before.origin.y());
            let (width, height) = (before.size_pt.x(), before.size_pt.y());
            let start = page.apply(pivot_xy, (x, y));
            let end = page.apply(pivot_xy, (x + width, y + height));
            assert_eq!(
                (after.origin.x(), after.origin.y()),
                (start.0.min(end.0), start.1.min(end.1)),
                "{transform:?} on {orientation:?} must place the box at the componentwise minimum \
                 of its mapped corners"
            );
            let expected_size = if page.swaps_box() {
                (height, width)
            } else {
                (width, height)
            };
            assert_eq!(
                (after.size_pt.x(), after.size_pt.y()),
                expected_size,
                "{transform:?} on {orientation:?} must swap the box exactly for an odd quarter turn"
            );
            for corner in CORNERS {
                let drawn_before = drawn_corner(&before, corner)?;
                let drawn_after = drawn_corner(&after, corner)?;
                assert_eq!(
                    page.apply(pivot_xy, drawn_before),
                    drawn_after,
                    "{transform:?} on {orientation:?} must draw corner {corner:?} where the page \
                     transform sends it"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn zero_and_full_turn_rotations_of_images_are_unchanged() -> TestResult {
    let pivot = Point::new(3., -4.)?;
    let turned = ImageOrientation {
        quarter_turns: 1,
        reflected: true,
    };
    for degrees in [0., 360., -720.] {
        let mut document = new_document()?;
        let id = add_image(&mut document, oriented_image(turned)?)?;
        let before = document.clone();
        let transform = SelectionTransform::Rotate { degrees };
        assert_eq!(
            document.apply(&[transform_command(&selection_of(&[id]), pivot, transform)])?,
            Outcome::Unchanged,
            "{degrees} degrees must change no image"
        );
        assert_eq!(
            document, before,
            "{degrees} degrees must leave the document equal"
        );
    }
    Ok(())
}

#[test]
fn undo_and_redo_restore_image_box_and_orientation() -> TestResult {
    let pivot = Point::new(3., -4.)?;
    let mut document = new_document()?;
    let original = oriented_image(ImageOrientation {
        quarter_turns: 3,
        reflected: false,
    })?;
    let id = add_image(&mut document, original.clone())?;
    let selection = selection_of(&[id]);
    document.apply(&[transform_command(
        &selection,
        pivot,
        SelectionTransform::Rotate { degrees: 90. },
    )])?;
    let turned = stored_image(&document, id)?;
    document.apply(&[transform_command(
        &selection,
        pivot,
        SelectionTransform::ReflectVertical,
    )])?;
    let reflected = stored_image(&document, id)?;
    assert_ne!(
        turned, original,
        "the quarter turn must change the stored image"
    );
    assert_ne!(
        reflected, turned,
        "the reflection must change the stored image"
    );
    document.undo()?;
    assert_eq!(
        stored_image(&document, id)?,
        turned,
        "one undo must restore the state before the reflection"
    );
    document.undo()?;
    assert_eq!(
        stored_image(&document, id)?,
        original,
        "two undos must restore the box and orientation exactly"
    );
    document.redo()?;
    assert_eq!(
        stored_image(&document, id)?,
        turned,
        "one redo must reapply the quarter turn"
    );
    document.redo()?;
    assert_eq!(
        stored_image(&document, id)?,
        reflected,
        "two redos must reapply the reflection"
    );
    Ok(())
}

#[test]
fn plan_lists_images_by_id_with_their_applied_state() -> TestResult {
    let pivot = Point::new(3., -4.)?;
    let mut document = new_document()?;
    let first = add_image(
        &mut document,
        oriented_image(ImageOrientation {
            quarter_turns: 1,
            reflected: false,
        })?,
    )?;
    let second = add_image(
        &mut document,
        oriented_image(ImageOrientation {
            quarter_turns: 2,
            reflected: true,
        })?,
    )?;
    let line = add_graphic(
        &mut document,
        Graphic {
            line_width_pt: None,
            arrow: None,
            style: None,
            shape: GraphicShape::Line,
            points: vec![Point::new(0., 0.)?, Point::new(7., 9.)?],
        },
    )?;
    let group = next_object_id(&document)?;
    document.apply(&[Command::Group {
        objects: vec![first, second, line],
    }])?;
    let selection = selection_of(&[group]);
    let transform = SelectionTransform::ReflectHorizontal;
    let plan = document.selection_transform(&selection, None, pivot, transform)?;

    let planned: Vec<ObjectId> = plan.images.iter().map(|image| image.object).collect();
    assert_eq!(
        planned,
        [first, second],
        "the plan must list the group's images by ID"
    );
    for image in &plan.images {
        let id = image.object;
        assert_eq!(
            stored_image(&document, id)?,
            image.before,
            "the plan's before state of {id:?} must be the stored image"
        );
    }
    let planned_graphics: Vec<ObjectId> =
        plan.graphics.iter().map(|graphic| graphic.object).collect();
    assert_eq!(
        planned_graphics,
        [line],
        "the plan must hold the line graphic"
    );
    assert!(
        !plan.drawing_stereo_may_change,
        "no atom moves, so the drawing's stereo cannot change"
    );

    document.apply(&[transform_command(&selection, pivot, transform)])?;
    for image in &plan.images {
        let id = image.object;
        assert_eq!(
            stored_image(&document, id)?,
            image.after,
            "applying the transform must store the planned state of {id:?}"
        );
    }
    Ok(())
}

#[test]
fn off_quarter_rotation_refuses_whole_transaction_before_rectangles() -> TestResult {
    let pivot = Point::new(3., -4.)?;
    let mut document = new_document()?;
    let rectangle = add_graphic(
        &mut document,
        Graphic {
            line_width_pt: None,
            arrow: None,
            style: None,
            shape: GraphicShape::Rectangle,
            points: vec![Point::new(0., 0.)?, Point::new(4., 3.)?],
        },
    )?;
    let image = add_image(&mut document, oriented_image(ImageOrientation::IDENTITY)?)?;
    let selection = selection_of(&[rectangle, image]);
    let before = document.clone();
    for degrees in [45., -30., 90.5] {
        let transform = SelectionTransform::Rotate { degrees };
        let refusal = document
            .apply(&[
                Command::Rename {
                    title: "rollback".into(),
                },
                transform_command(&selection, pivot, transform),
            ])
            .err()
            .ok_or("an off-quarter rotation must refuse the transaction")?;
        assert_eq!(
            refusal.error,
            EditError::ImageUnsupported(image),
            "{degrees} degrees must refuse the image, ahead of the rectangle"
        );
        assert_eq!(
            document, before,
            "a refused {degrees}-degree transaction must change nothing"
        );
        assert_eq!(
            document.selection_transform(&selection, None, pivot, transform),
            Err(EditError::ImageUnsupported(image)),
            "the plan must refuse the same image for {degrees} degrees"
        );
    }
    Ok(())
}
