//! The PNG picture export (P39 S1) as `document.export` with `format: "png"`: the SVG drawing of
//! the same snapshot (`operations/svg.rs`) rasterized by the connected rasterizer
//! (`crate::raster`). The picture is of the region the request names, as the SVG export draws it
//! (`operations/region.rs`). Export only; it changes neither the document nor its history.

use serde::Serialize;
use serde_json::Map;

use super::interchange::export_consent_refusal;
use super::png_losses::raster_losses;
use super::region::{ExportRegion, region_losses, region_view_box};
use super::{
    Diagnostic, DocumentResult, Known, OperationResponse, OperationResult, Outcome, converted,
    diagnostic, failure,
};
use crate::raster::{
    self, Background, DEFAULT_DPI, MAX_DPI, MAX_EDGE_PX, MAX_PIXELS, MAX_REPLY_BYTES, MIN_DPI,
    PNG_MODEL, RasterError, RasterRequest, SizeRefusal,
};
use crate::svg::{self, ADVANCE_TABLE_ID, ViewBox, drawn_text};
use crate::{Application, CapabilityCatalog, DocumentRepository, transport_base64};

/// The `document.export` parameters for `format: "png"`. `dpi` is a finite number from 72 to 600,
/// and `background` is `transparent` or `white`.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PngExportParameters {
    format: String,
    document_id: String,
    /// The part of the drawing to draw. Absent means the whole drawing.
    #[serde(default)]
    region: Option<ExportRegion>,
    /// The pixels per inch of the picture, from 72 to 600. Absent means 96.
    #[serde(default)]
    dpi: Option<f64>,
    /// The background of the picture. Absent means transparent.
    #[serde(default)]
    background: Option<Background>,
    /// The `loss_digest` of the refusal that showed what the picture does not draw.
    #[serde(default)]
    accepted_losses: Option<String>,
}

/// A PNG picture of the document's drawing, or of the region the request named, with the working
/// copy it was drawn from. Its losses are the losses of the SVG drawing and the raster losses of
/// the bundled fonts.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PngExportResult {
    /// The PNG file in canonical base64.
    pub content: String,
    /// Always `image/png`.
    pub media_type: &'static str,
    /// The `viewBox` drawn, in pt: the drawing's, or the region's.
    pub view_box: ViewBox,
    /// The region the export drew, as the request named it: `{ "kind": "drawing" }` when it named
    /// none.
    pub region: ExportRegion,
    /// The label advance table that the drawing's label widths were measured with.
    pub font_table: &'static str,
    /// The width of the picture, in pixels.
    pub width_px: u32,
    /// The height of the picture, in pixels.
    pub height_px: u32,
    /// The DPI the picture was drawn at: one pt is `dpi / 72` pixels.
    pub dpi: f64,
    /// The background the picture was drawn on.
    pub background: Background,
    /// The bundled fonts that drew the text, as the rasterizer names them.
    pub font_bundle: &'static str,
    /// The working copy the picture was drawn from.
    pub snapshot: DocumentResult,
}

impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R> {
    /// Draws the picture of the requested region, or of the whole drawing, from the document view
    /// taken under the session lock, so the lock is not held while the picture is drawn. A size the
    /// resource policy refuses is refused before any picture is allocated. The reply is checked
    /// against the reply limit as a whole, with its snapshot and losses, and the losses are checked
    /// for consent against the PNG bytes before the reply is returned.
    pub(super) fn png_export(&self, known: &Known, p: PngExportParameters) -> OperationResponse {
        debug_assert_eq!(p.format, "png", "the dispatcher routes only PNG here");
        let dpi = p.dpi.unwrap_or(DEFAULT_DPI);
        if !dpi.is_finite() || !(MIN_DPI..=MAX_DPI).contains(&dpi) {
            let mut refusal = diagnostic(
                "invalid_request",
                "dpi must be a finite number from 72 to 600.",
                Map::new(),
            );
            refusal.path = Some("parameters.dpi".into());
            return known.invalid(refusal);
        }
        let background = p.background.unwrap_or_default();
        let Some(rasterizer) = &self.rasterizer else {
            return known.unsupported(diagnostic(
                "png_rasterizer_unavailable",
                "No PNG rasterizer is connected. No picture was drawn.",
                Map::new(),
            ));
        };
        let (snapshot, geometry, measurements) = match self
            .documents
            .geometry_and_measurement_inspection(&p.document_id, None)
        {
            Ok(captured) => captured,
            Err(error) => {
                return known.reply(
                    Outcome::Error,
                    error.current_revision,
                    None,
                    vec![failure(&error)],
                );
            }
        };
        let region = p.region.unwrap_or_default();
        // The layout is taken once: the region, the SVG text and the drawn text all come from it.
        let (layout, drawing_box) =
            svg::layout_with_evaluations(&snapshot.document, &geometry, &measurements);
        let (drawn, view_box) =
            match region_view_box(&region, &snapshot.document, &layout, drawing_box) {
                Ok(resolved) => resolved,
                Err(refusal) => return known.invalid(refusal),
            };
        let (width_px, height_px) = match raster::pixel_size(view_box.width, view_box.height, dpi) {
            Ok(size) => size,
            Err(refusal) => return known.invalid(size_refusal(refusal)),
        };
        let svg_text = svg::write_document(&snapshot.document, &layout, view_box);
        let texts = drawn_text(&snapshot.document, &layout);
        let mut losses = region_losses(&snapshot.document, drawn.as_ref());
        losses.extend(raster_losses(&texts, rasterizer.as_ref()));
        let png = match rasterizer.rasterize(&RasterRequest {
            svg: &svg_text,
            width_px,
            height_px,
            scale: (dpi / 72.0) as f32,
            background,
        }) {
            Ok(png) => png,
            Err(error) => return known.invalid(raster_failure(error)),
        };
        // A picture whose base64 text alone is over the limit is refused before the text is built,
        // because no reply could hold it.
        let content_bytes = transport_base64::encoded_len(png.len());
        if content_bytes > MAX_REPLY_BYTES {
            return known.invalid(reply_too_large("png_too_large", "PNG", content_bytes, None));
        }
        let revision = snapshot.document.revision;
        let result = PngExportResult {
            // Filled in below, once the reply is known to fit, so the size check does not
            // serialize the picture.
            content: String::new(),
            media_type: "image/png",
            view_box,
            region,
            font_table: ADVANCE_TABLE_ID,
            width_px,
            height_px,
            dpi,
            background,
            font_bundle: rasterizer.font_bundle(),
            snapshot: snapshot.into(),
        };
        let mut response = converted(
            known,
            Some(revision),
            OperationResult::PngExport(Box::new(result)),
            losses,
        );
        response.model_id = Some(PNG_MODEL.into());
        // The limit is on the whole reply, which also holds the snapshot and the losses.
        let reply_bytes = reply_size(&response, content_bytes);
        if reply_bytes > MAX_REPLY_BYTES {
            return known.invalid(reply_too_large(
                "png_too_large",
                "PNG",
                content_bytes,
                Some(reply_bytes),
            ));
        }
        if let Some(refusal) =
            export_consent_refusal(&response.loss_report, &png, p.accepted_losses.as_deref())
        {
            return known.invalid(refusal);
        }
        let Some(OperationResult::PngExport(result)) = response.result.as_mut() else {
            unreachable!("the reply was built with the PNG result");
        };
        result.content = transport_base64::encode(&png);
        response
    }
}

/// The refusal of a picture size that the resource policy does not draw.
fn size_refusal(refusal: SizeRefusal) -> Diagnostic {
    match refusal {
        SizeRefusal::Empty => diagnostic(
            "png_empty_drawing",
            "The drawing is empty: there is nothing to rasterize.",
            Map::new(),
        ),
        SizeRefusal::TooLarge {
            width_px,
            height_px,
        } => {
            let mut details = Map::new();
            details.insert("width_px".into(), width_px.into());
            details.insert("height_px".into(), height_px.into());
            details.insert("max_edge_px".into(), MAX_EDGE_PX.into());
            details.insert("max_pixels".into(), MAX_PIXELS.into());
            diagnostic(
                "png_too_large",
                format!(
                    "The picture would be {width_px} x {height_px} px; at most {MAX_EDGE_PX} px \
                     a side and {MAX_PIXELS} px in all are drawn."
                ),
                details,
            )
        }
    }
}

/// The refusal of a base64 picture or document, `noun` (`PNG` or `PDF`), over the reply limit, under
/// `code`. `reply_bytes` is `None` when the base64 text alone is over the limit, so no reply could
/// hold it. Otherwise it is the whole reply as an adapter writes it, and `content_bytes` is the
/// base64 text within it.
pub(super) fn reply_too_large(
    code: &'static str,
    noun: &str,
    content_bytes: usize,
    reply_bytes: Option<usize>,
) -> Diagnostic {
    let mut details = Map::new();
    details.insert("content_bytes".into(), content_bytes.into());
    if let Some(reply_bytes) = reply_bytes {
        details.insert("reply_bytes".into(), reply_bytes.into());
    }
    details.insert("max_reply_bytes".into(), MAX_REPLY_BYTES.into());
    let message = match reply_bytes {
        None => format!(
            "The {noun} is {content_bytes} bytes of base64, over the {MAX_REPLY_BYTES}-byte reply \
             limit."
        ),
        Some(reply_bytes) => format!(
            "The reply would be {reply_bytes} bytes, with the {noun} as {content_bytes} bytes of \
             base64; at most {MAX_REPLY_BYTES} bytes are returned."
        ),
    };
    diagnostic(code, message, details)
}

/// The bytes of a reply as an adapter writes it, compact JSON, when its base64 `content` (a PNG
/// or PDF) holds `content_bytes` of base64. The reply is serialized with `content` empty and the
/// text's length is added: base64 has no character that JSON escapes, so the two measures are
/// equal. The reply types serialize without error, so a failure is a bug.
pub(super) fn reply_size(reply: &impl Serialize, content_bytes: usize) -> usize {
    serde_json::to_vec(reply)
        .expect("an operation reply serializes to JSON")
        .len()
        + content_bytes
}

/// The refusal of a rasterizer that could not draw or encode the picture.
fn raster_failure(error: RasterError) -> Diagnostic {
    let message = match error {
        RasterError::InvalidSvg(message) => {
            format!("The drawing could not be read for rasterizing: {message}")
        }
        RasterError::Allocation => "The pixel buffer could not be allocated.".into(),
        RasterError::Encoding(message) => format!("The PNG could not be encoded: {message}"),
    };
    diagnostic("png_render_failed", message, Map::new())
}

#[cfg(test)]
mod tests {
    use serde::Serialize;

    use super::reply_size;

    /// A reply shaped like a PNG reply: a base64 `content` among a few short fields.
    #[derive(Serialize)]
    struct SmallReply {
        content: String,
        media_type: &'static str,
        losses: Vec<&'static str>,
    }

    #[test]
    fn the_size_without_content_plus_its_bytes_is_the_size_of_the_whole_reply() {
        // Base64 has no character that JSON escapes, so the `/` and `+` here are written as they are.
        let content = "iVBORw0KGgo/+AAAA==".to_owned();
        let full = SmallReply {
            content: content.clone(),
            media_type: "image/png",
            losses: vec!["raster_glyph_missing"],
        };
        let without_content = SmallReply {
            content: String::new(),
            media_type: "image/png",
            losses: vec!["raster_glyph_missing"],
        };
        let whole = serde_json::to_vec(&full)
            .expect("a small reply serializes to JSON")
            .len();
        assert_eq!(reply_size(&without_content, content.len()), whole);
    }
}
