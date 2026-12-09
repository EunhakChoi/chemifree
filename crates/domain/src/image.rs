//! Embedded PNG values and geometry. Decoding is an inner-owned port implemented by providers.
use crate::document::{EditError, Point, Vector};
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Weak};

pub const MAX_PNG_BYTES: usize = 128 * 1024;
pub const MAX_IMAGE_EDGE: u32 = 2048;
pub const MAX_IMAGE_PIXELS: u64 = 1_048_576;
pub const MAX_CURRENT_IMAGE_PIXELS: u64 = 4_194_304;
pub const MAX_HISTORY_IMAGE_PIXELS: u64 = 67_108_864;
pub const MAX_BASE64_BYTES: usize = MAX_PNG_BYTES.div_ceil(3) * 4;

/// A decoder must verify canonical base64, every chunk/CRC, the complete supported PNG
/// stream and IEND/EOF before returning. It must not retain decoded raster pixels.
pub trait PngDecoder: Send + Sync {
    fn validate(&self, data_base64: &str) -> Result<PngMetadata, String>;
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PngMetadata {
    pub width: u32,
    pub height: u32,
    pub compressed_bytes: usize,
}
#[derive(Debug, Eq, PartialEq)]
struct PngData {
    base64: Arc<str>,
    metadata: PngMetadata,
}
/// Immutable verified source data. Clones, geometry changes and undo never re-decode it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmbeddedPng(Arc<PngData>);
impl EmbeddedPng {
    pub fn data_base64(&self) -> &str {
        &self.0.base64
    }
    pub fn width(&self) -> u32 {
        self.0.metadata.width
    }
    pub fn height(&self) -> u32 {
        self.0.metadata.height
    }
    pub fn pixels(&self) -> u64 {
        u64::from(self.width()) * u64::from(self.height())
    }
}
/// Weak interning avoids repeated decode while any current/history state holds the asset.
/// The cache does not keep expired images alive; stale keys are removed before insertion.
#[derive(Default)]
pub struct PngCache {
    assets: HashMap<Arc<str>, Weak<PngData>>,
}
impl PngCache {
    pub fn decode(&mut self, text: &str, decoder: &dyn PngDecoder) -> Result<EmbeddedPng, String> {
        if let Some(asset) = self.assets.get(text).and_then(Weak::upgrade) {
            return Ok(EmbeddedPng(asset));
        }
        if text.is_empty() || text.len() > MAX_BASE64_BYTES {
            return Err("PNG source exceeds the 128 KiB compressed-byte policy".into());
        }
        let metadata = decoder.validate(text)?;
        if metadata.width == 0
            || metadata.height == 0
            || metadata.width > MAX_IMAGE_EDGE
            || metadata.height > MAX_IMAGE_EDGE
            || u64::from(metadata.width) * u64::from(metadata.height) > MAX_IMAGE_PIXELS
            || metadata.compressed_bytes > MAX_PNG_BYTES
        {
            return Err(
                "PNG dimensions or compressed bytes exceed the embedded-image policy".into(),
            );
        }
        self.assets.retain(|_, value| value.strong_count() > 0);
        let base64: Arc<str> = text.into();
        let asset = Arc::new(PngData {
            base64: base64.clone(),
            metadata,
        });
        self.assets.insert(base64, Arc::downgrade(&asset));
        Ok(EmbeddedPng(asset))
    }
    pub fn live_pixels(&self) -> u64 {
        self.assets
            .values()
            .filter_map(Weak::upgrade)
            .map(|data| u64::from(data.metadata.width) * u64::from(data.metadata.height))
            .sum()
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageSize {
    x: f64,
    y: f64,
}
impl ImageSize {
    pub fn new(x: f64, y: f64) -> Result<Self, EditError> {
        if !x.is_finite() || !y.is_finite() || x <= 0. || y <= 0. || x > 200_000. || y > 200_000. {
            return Err(EditError::ImageInvalid);
        }
        Ok(Self { x, y })
    }
    pub fn x(self) -> f64 {
        self.x
    }
    pub fn y(self) -> f64 {
        self.y
    }
}
/// How the stored PNG is drawn in the image's displayed box, in the image's own frame about the
/// box center: first mirrored left-right when `reflected`, then turned `quarter_turns` x 90 degrees
/// clockwise (x right, y down). `origin` and `size_pt` stay the displayed axis-aligned box.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ImageOrientation {
    /// Clockwise quarter turns, 0..=3.
    pub quarter_turns: u8,
    /// Mirror left-right before the turn.
    pub reflected: bool,
}
impl ImageOrientation {
    /// The stored PNG as it is: no turn and no mirror.
    pub const IDENTITY: Self = Self {
        quarter_turns: 0,
        reflected: false,
    };
}
/// A rectangle of the stored PNG in its pixel coordinates before orientation (x right, y down):
/// the part an image shows (P36 S5a). The whole PNG is `None`, never a rectangle that covers it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImageCrop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
impl ImageCrop {
    /// The rectangle covering the whole `width` x `height` PNG.
    fn whole(width: u32, height: u32) -> Self {
        Self {
            x: 0,
            y: 0,
            width,
            height,
        }
    }
    /// A positive size inside a `width` x `height` PNG.
    fn fits(self, width: u32, height: u32) -> bool {
        self.width >= 1
            && self.height >= 1
            && u64::from(self.x) + u64::from(self.width) <= u64::from(width)
            && u64::from(self.y) + u64::from(self.height) <= u64::from(height)
    }
    /// The whole `width` x `height` PNG.
    fn covers(self, width: u32, height: u32) -> bool {
        self == Self::whole(width, height)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub asset: EmbeddedPng,
    pub origin: Point,
    pub size_pt: ImageSize,
    /// How the stored PNG is drawn in the displayed box.
    pub orientation: ImageOrientation,
    /// The part of the stored PNG drawn in the box, before orientation; `None` draws the whole PNG. Never a rectangle covering the whole PNG.
    pub crop: Option<ImageCrop>,
}
impl Image {
    pub fn new(asset: EmbeddedPng, origin: Point, size_pt: ImageSize) -> Result<Self, EditError> {
        let image = Self {
            asset,
            origin,
            size_pt,
            orientation: ImageOrientation::IDENTITY,
            crop: None,
        };
        image.validate()?;
        Ok(image)
    }
    /// The same image drawn with `orientation`, checked like `new`.
    pub fn with_orientation(self, orientation: ImageOrientation) -> Result<Self, EditError> {
        let image = Self {
            orientation,
            ..self
        };
        image.validate()?;
        Ok(image)
    }
    /// The same image with `crop` as stored and its box unchanged, checked like `new`: a stored crop
    /// must already be canonical, so a rectangle that covers the whole PNG is refused.
    pub fn with_crop(self, crop: Option<ImageCrop>) -> Result<Self, EditError> {
        let image = Self { crop, ..self };
        image.validate()?;
        Ok(image)
    }
    /// The image showing `crop` (`set_image_crop`): a rectangle covering the whole PNG becomes `None`.
    /// The per-axis pt per displayed pixel of the current box is kept, and the pixels both regions
    /// show stay where they are drawn: the box moves by the margin added or removed on the displayed
    /// left and top. The same canonical crop returns the image unchanged. Refused: a crop that does
    /// not fit (`ImageCropInvalid`), an origin beyond +-100000 pt (`CoordinateOutOfRange`), then a
    /// size beyond its bound or a far corner beyond +-100000 pt (`ImageInvalid`).
    pub fn recropped(&self, crop: Option<ImageCrop>) -> Result<Self, EditError> {
        let (width, height) = (self.asset.width(), self.asset.height());
        if crop.is_some_and(|crop| !crop.fits(width, height)) {
            return Err(EditError::ImageCropInvalid);
        }
        let crop = crop.filter(|crop| !crop.covers(width, height));
        if crop == self.crop {
            return Ok(self.clone());
        }
        let (old_left, old_top, old_width, old_height) = self.displayed_region(self.crop);
        let (new_left, new_top, new_width, new_height) = self.displayed_region(crop);
        let origin = Point::new(
            self.origin.x() + self.size_pt.x() * (new_left - old_left) / old_width,
            self.origin.y() + self.size_pt.y() * (new_top - old_top) / old_height,
        )?;
        let size_pt = ImageSize::new(
            self.size_pt.x() * new_width / old_width,
            self.size_pt.y() * new_height / old_height,
        )?;
        let image = Self {
            origin,
            size_pt,
            crop,
            ..self.clone()
        };
        image.validate()?;
        Ok(image)
    }
    /// The region `crop` shows (the whole PNG for `None`) as displayed: its left, top, width and
    /// height in pixels of the whole PNG after the mirror and the turn of `orientation`.
    fn displayed_region(&self, crop: Option<ImageCrop>) -> (f64, f64, f64, f64) {
        let (mut full_width, mut full_height) = (
            f64::from(self.asset.width()),
            f64::from(self.asset.height()),
        );
        let region = crop.unwrap_or(ImageCrop::whole(self.asset.width(), self.asset.height()));
        let (mut left, mut top, mut width, mut height) = (
            f64::from(region.x),
            f64::from(region.y),
            f64::from(region.width),
            f64::from(region.height),
        );
        if self.orientation.reflected {
            left = full_width - left - width;
        }
        for _ in 0..self.orientation.quarter_turns % 4 {
            // A clockwise quarter turn maps the point (x, y) of a full_width x full_height image to
            // (full_height - y, x), so the corners of the region follow the same map.
            (left, top, width, height) = (full_height - top - height, left, height, width);
            (full_width, full_height) = (full_height, full_width);
        }
        (left, top, width, height)
    }
    pub(crate) fn validate(&self) -> Result<(), EditError> {
        if self.orientation.quarter_turns > 3 {
            return Err(EditError::ImageInvalid);
        }
        if let Some(crop) = self.crop {
            let (width, height) = (self.asset.width(), self.asset.height());
            if !crop.fits(width, height) || crop.covers(width, height) {
                return Err(EditError::ImageCropInvalid);
            }
        }
        self.end()?;
        Ok(())
    }
    pub fn end(&self) -> Result<Point, EditError> {
        Point::new(
            self.origin.x() + self.size_pt.x,
            self.origin.y() + self.size_pt.y,
        )
        .map_err(|_| EditError::ImageInvalid)
    }
    pub(crate) fn translated(&self, delta: Vector) -> Result<Self, EditError> {
        let image = Self {
            origin: self.origin.translated(delta)?,
            ..self.clone()
        };
        image.validate()?;
        Ok(image)
    }
}
impl fmt::Display for ImageSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}×{} pt", self.x, self.y)
    }
}
