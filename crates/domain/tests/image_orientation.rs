//! Image orientation (T3 R4): the identity default, the quarter-turn bound, and that moves,
//! geometry edits, undo and redo keep the orientation. The external PNG decoder is a fixed fake
//! because orientation rules never read pixels.
use chemifree_domain::document::{
    Command, Document, DocumentId, EditError, ObjectId, Point, Vector,
};
use chemifree_domain::image::{
    Image, ImageOrientation, ImageSize, PngCache, PngDecoder, PngMetadata,
};
use chemifree_domain::scene::{SceneObject, Selection};
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

/// Quarter-turn counts that the field can hold but the orientation bound refuses.
const OUT_OF_RANGE_QUARTER_TURNS: [u8; 3] = [4, 5, 255];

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

/// The 10 x 20 pt image at (1, 2) that `Image::new` builds, with the identity orientation.
fn new_image() -> Result<Image, Box<dyn Error>> {
    let asset = PngCache::default().decode("AAAA", &FixedPng)?;
    Ok(Image::new(
        asset,
        Point::new(1., 2.)?,
        ImageSize::new(10., 20.)?,
    )?)
}

fn oriented_image(orientation: ImageOrientation) -> Result<Image, Box<dyn Error>> {
    Ok(new_image()?.with_orientation(orientation)?)
}

fn add_command(image: Image) -> Command {
    Command::AddImage {
        image,
        parent: None,
        index: None,
    }
}

/// Applies an `AddImage` of `image` and returns the id the new object received.
fn add_image(document: &mut Document, image: Image) -> Result<ObjectId, Box<dyn Error>> {
    let id = object(document.numbering().next_object)?;
    document.apply(&[add_command(image)])?;
    Ok(id)
}

/// Moves the object by (5, -1) pt through `MoveSelection`.
fn move_command(id: ObjectId) -> Command {
    Command::MoveSelection {
        selection: Selection {
            objects: [id].into(),
            ..Selection::default()
        },
        instance: None,
        delta: Vector { dx: 5., dy: -1. },
    }
}

fn stored_image(document: &Document, id: ObjectId) -> Result<Image, Box<dyn Error>> {
    match document.object(id) {
        Some(SceneObject::Image(image)) => Ok(image.clone()),
        _ => Err("object must be a stored image".into()),
    }
}

#[test]
fn new_image_has_the_identity_orientation() -> TestResult {
    let image = new_image()?;
    assert_eq!(image.orientation, ImageOrientation::IDENTITY);
    assert_eq!(ImageOrientation::IDENTITY, ImageOrientation::default());
    Ok(())
}

#[test]
fn every_valid_orientation_is_accepted() -> TestResult {
    let base = new_image()?;
    for orientation in all_orientations() {
        let oriented = base.clone().with_orientation(orientation)?;
        assert_eq!(
            oriented,
            Image {
                orientation,
                ..base.clone()
            },
            "with_orientation must keep origin, size and asset for {orientation:?}"
        );
    }
    Ok(())
}

#[test]
fn an_orientation_above_three_quarter_turns_is_image_invalid() -> TestResult {
    for quarter_turns in OUT_OF_RANGE_QUARTER_TURNS {
        for reflected in [false, true] {
            let orientation = ImageOrientation {
                quarter_turns,
                reflected,
            };
            assert_eq!(
                new_image()?.with_orientation(orientation),
                Err(EditError::ImageInvalid),
                "with_orientation must refuse quarter_turns {quarter_turns}, reflected {reflected}"
            );
        }
        let mut document = new_document()?;
        let before = document.clone();
        let mut image = new_image()?;
        image.orientation.quarter_turns = quarter_turns;
        let outcome = document.apply(&[add_command(image)]);
        assert_eq!(
            outcome.err().map(|refusal| refusal.error),
            Some(EditError::ImageInvalid),
            "AddImage must refuse quarter_turns {quarter_turns} set on the public field"
        );
        assert_eq!(
            document, before,
            "a refused AddImage must leave the document unchanged"
        );
    }
    Ok(())
}

#[test]
fn moves_and_geometry_edits_keep_the_orientation() -> TestResult {
    for orientation in all_orientations() {
        let mut document = new_document()?;
        let added = oriented_image(orientation)?;
        let id = add_image(&mut document, added.clone())?;
        document.apply(&[move_command(id)])?;
        let moved = Image {
            origin: Point::new(6., 1.)?,
            ..added.clone()
        };
        assert_eq!(
            stored_image(&document, id)?,
            moved,
            "a move must keep {orientation:?}"
        );
        document.apply(&[Command::UpdateImageGeometry {
            object: id,
            origin: Point::new(3., 4.)?,
            size_pt: ImageSize::new(5., 8.)?,
        }])?;
        let resized = Image {
            origin: Point::new(3., 4.)?,
            size_pt: ImageSize::new(5., 8.)?,
            ..added
        };
        assert_eq!(
            stored_image(&document, id)?,
            resized,
            "a geometry edit must keep {orientation:?}"
        );
    }
    Ok(())
}

#[test]
fn undo_and_redo_restore_the_orientation() -> TestResult {
    for orientation in all_orientations() {
        let mut document = new_document()?;
        let added = oriented_image(orientation)?;
        let id = add_image(&mut document, added.clone())?;
        let moved = Image {
            origin: Point::new(6., 1.)?,
            ..added.clone()
        };
        document.apply(&[move_command(id)])?;
        assert_eq!(
            stored_image(&document, id)?,
            moved,
            "the move must apply before undo for {orientation:?}"
        );
        document.undo()?;
        assert_eq!(
            stored_image(&document, id)?,
            added,
            "undo must restore {orientation:?}"
        );
        document.redo()?;
        assert_eq!(
            stored_image(&document, id)?,
            moved,
            "redo must re-apply {orientation:?}"
        );
    }
    Ok(())
}
