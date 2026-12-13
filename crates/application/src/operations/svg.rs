//! The bounded SVG drawing export (P38a) as `document.export` with `format: "svg"`. It reads one
//! document and changes neither the document nor its history. SVG is export only: it cannot be
//! imported.
//!
//! The export draws atoms, bonds, scene graphics, geometry objects, PNG images and captions in the
//! bounded character set. A caption is drawn without its underline, which is reported as a loss.
//! Other captions and scene content are reported as losses. A `region` draws one page cell or one
//! selection's units as the root `viewBox`, instead of the whole drawing (`operations/region.rs`).

use serde::Serialize;

use super::interchange::export_consent_refusal;
use super::region::{ExportRegion, markup_export_losses, region_view_box};
use super::{
    DocumentResult, Known, OperationResponse, OperationResult, Outcome, converted, failure,
};
use crate::svg::{self, ADVANCE_TABLE_ID, SVG_MODEL, ViewBox};
use crate::{Application, CapabilityCatalog, DocumentRepository};

/// The `document.export` parameters for `format: "svg"`.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SvgExportParameters {
    format: String,
    document_id: String,
    /// The part of the drawing to draw. Absent means the whole drawing.
    #[serde(default)]
    region: Option<ExportRegion>,
    /// The `loss_digest` of the refusal that showed what the drawing does not draw.
    #[serde(default)]
    accepted_losses: Option<String>,
}

/// A bounded SVG drawing of the document's atoms, bonds, scene graphics, PNG images and captions
/// in the bounded character set, with the working copy it was written from. A caption in that set
/// is drawn without its underline, which is reported as a loss; other captions and scene content
/// are reported as losses. The drawing is the whole drawing or the region the request named.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SvgExportResult {
    pub content: String,
    /// Always `image/svg+xml`.
    pub media_type: &'static str,
    /// The `viewBox` drawn, in pt: the drawing's, or the region's.
    pub view_box: ViewBox,
    /// The region the export drew, as the request named it: `{ "kind": "drawing" }` when it named
    /// none.
    pub region: ExportRegion,
    /// The label advance table that the drawing's label widths were measured with.
    pub font_table: &'static str,
    /// The working copy the drawing was written from.
    pub snapshot: DocumentResult,
}

impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R> {
    /// Writes the drawing of the requested region, or of the whole drawing, from the document view
    /// taken under the session lock, so the lock is not held while the drawing is written. The
    /// losses the drawing leaves out are checked for consent before the content is returned.
    pub(super) fn svg_export(&self, known: &Known, p: SvgExportParameters) -> OperationResponse {
        debug_assert_eq!(p.format, "svg", "the dispatcher routes only SVG here");
        // The geometry and measurement evaluations are taken under the same session lock as the
        // snapshot.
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
        // The layout is taken once: the region and the SVG text both come from it.
        let (layout, drawing_box) =
            svg::layout_with_evaluations(&snapshot.document, &geometry, &measurements);
        let (drawn, view_box) =
            match region_view_box(&region, &snapshot.document, &layout, drawing_box) {
                Ok(resolved) => resolved,
                Err(refusal) => return known.invalid(refusal),
            };
        let content = svg::write_document(&snapshot.document, &layout, view_box);
        let losses = markup_export_losses(&snapshot.document, drawn.as_ref());
        if let Some(refusal) =
            export_consent_refusal(&losses, content.as_bytes(), p.accepted_losses.as_deref())
        {
            return known.invalid(refusal);
        }
        let revision = snapshot.document.revision;
        let result = SvgExportResult {
            content,
            media_type: "image/svg+xml",
            view_box,
            region,
            font_table: ADVANCE_TABLE_ID,
            snapshot: snapshot.into(),
        };
        let mut response = converted(
            known,
            Some(revision),
            OperationResult::SvgExport(Box::new(result)),
            losses,
        );
        response.model_id = Some(SVG_MODEL.into());
        response
    }
}
