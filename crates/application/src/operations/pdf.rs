//! The PDF export (P40 S4a, region P40 S5) as `document.export` with `format: "pdf"`: the SVG
//! drawing of the same snapshot, written by the connected PDF writer (`crate::pdf`), with one page
//! per page cell of the page setup, or one page sized to the drawing without one. A page or
//! selection `region` is one page of its rectangle. Export only; it changes neither the document
//! nor its history.

use serde::Serialize;
use serde_json::Map;

use super::interchange::export_consent_refusal;
use super::png::{reply_size, reply_too_large};
use super::png_losses::raster_losses;
use super::region::{
    ExportRegion, image_crop_notice, markup_export_losses, resolve_region, unit_list, units_path,
};
use super::{
    Diagnostic, DocumentResult, Known, Loss, LossConsent, LossDisposition, OperationResponse,
    OperationResult, Outcome, SemanticImpact, converted, diagnostic, failure,
};
use crate::pdf::{MAX_PAGE_SIDE_PT, PDF_MODEL, PdfError, PdfPage, PdfRequest};
use crate::raster::MAX_REPLY_BYTES;
use crate::svg::{self, DrawnRegion, ScenePages, ViewBox, drawn_text};
use crate::{Application, CapabilityCatalog, DocumentRepository, transport_base64};

/// The `document.export` parameters for `format: "pdf"`. The pages come from the document's page
/// setup, or are the one page of `region`.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PdfExportParameters {
    format: String,
    document_id: String,
    /// The part of the drawing to write. Absent means the whole drawing.
    #[serde(default)]
    region: Option<ExportRegion>,
    /// The `loss_digest` of the refusal that showed what the PDF does not draw.
    #[serde(default)]
    accepted_losses: Option<String>,
}

/// The size of one page of a PDF export, in pt.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PdfPageSize {
    /// The row-major index of the page cell that the page is, also for a page region, or 0 for the
    /// one page of a drawing without a page setup or of a selection region.
    pub index: usize,
    /// The width of the page, in pt.
    pub width_pt: f64,
    /// The height of the page, in pt.
    pub height_pt: f64,
}

/// A PDF of the document's drawing, or of one page of a region, with the working copy it was drawn
/// from. Its losses are those of the SVG drawing, except the page setup, which the pages lay out,
/// plus the page losses (or, for a region, its crossing loss), the notice of each cropped
/// image, and the raster losses of the bundled fonts.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PdfExportResult {
    /// The PDF file in canonical base64.
    pub content: String,
    /// Always `application/pdf`.
    pub media_type: &'static str,
    /// The number of pages: one per page cell of the page setup, empty cells included, or one.
    pub page_count: usize,
    /// The size of each page, in page order.
    pub pages: Vec<PdfPageSize>,
    /// The region the PDF was written for, as the request named it: `{ "kind": "drawing" }` when it
    /// named none.
    pub region: ExportRegion,
    /// The bundled fonts that drew the text, as the PDF writer names them.
    pub font_bundle: &'static str,
    /// The working copy the PDF was drawn from.
    pub snapshot: DocumentResult,
}

impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R> {
    /// Writes the PDF from the document view taken under the session lock, so the lock is not held
    /// while the PDF is written. A drawing or region that no page can hold is refused before any
    /// page is written. The reply is checked against the reply limit as a whole, with its snapshot
    /// and losses, and the losses are checked for consent against the PDF bytes before the reply is
    /// returned.
    pub(super) fn pdf_export(&self, known: &Known, p: PdfExportParameters) -> OperationResponse {
        debug_assert_eq!(p.format, "pdf", "the dispatcher routes only PDF here");
        let Some(writer) = &self.pdf_writer else {
            return known.unsupported(diagnostic(
                "pdf_writer_unavailable",
                "No PDF writer is connected. No PDF was written.",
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
        // The layout is taken once: the region, the SVG text, the pages and the drawn text all come
        // from it.
        let (layout, view_box) =
            svg::layout_with_evaluations(&snapshot.document, &geometry, &measurements);
        let drawn = match resolve_region(&region, &snapshot.document, &layout) {
            Ok(drawn) => drawn,
            Err(refusal) => return known.invalid(refusal),
        };
        let (pages, sizes, mut losses) = match drawn.as_ref() {
            None => {
                let scene_pages = svg::page_units(&snapshot.document, &layout);
                let pages = match pdf_pages(scene_pages.as_ref(), view_box) {
                    Ok(pages) => pages,
                    Err(refusal) => return known.invalid(refusal),
                };
                let sizes = page_sizes(&pages);
                // The page setup is not a loss here: the pages lay it out, so the PDF shows
                // its cells.
                let mut losses: Vec<Loss> = svg::svg_losses(&snapshot.document)
                    .into_iter()
                    .filter(|loss| loss.feature != "page_setup")
                    .collect();
                losses.extend(page_losses(scene_pages.as_ref()));
                losses.extend(image_crop_notice(&snapshot.document));
                (pages, sizes, losses)
            }
            Some(drawn) => {
                // A page or selection region is one page of the drawing: the cell and off-grid
                // losses of the pages do not apply to it.
                let pages = match region_page(drawn) {
                    Ok(pages) => pages,
                    Err(refusal) => return known.invalid(refusal),
                };
                let sizes = vec![PdfPageSize {
                    index: drawn.cell.unwrap_or(0),
                    width_pt: drawn.view_box.width,
                    height_pt: drawn.view_box.height,
                }];
                (
                    pages,
                    sizes,
                    markup_export_losses(&snapshot.document, Some(drawn)),
                )
            }
        };
        // The SVG is always the whole drawing's; each page shows its rectangle (`PdfRequest`).
        let svg_text = svg::write_document(&snapshot.document, &layout, view_box);
        let texts = drawn_text(&snapshot.document, &layout);
        losses.extend(raster_losses(&texts, writer.as_ref()));
        let pdf = match writer.write(&PdfRequest {
            svg: &svg_text,
            view_box,
            pages: &pages,
        }) {
            Ok(pdf) => pdf,
            Err(error) => return known.invalid(write_failure(error)),
        };
        // A PDF whose base64 text alone is over the limit is refused before the text is built,
        // because no reply could hold it.
        let content_bytes = transport_base64::encoded_len(pdf.len());
        if content_bytes > MAX_REPLY_BYTES {
            return known.invalid(reply_too_large("pdf_too_large", "PDF", content_bytes, None));
        }
        let revision = snapshot.document.revision;
        let page_count = sizes.len();
        let result = PdfExportResult {
            // Filled in below, once the reply is known to fit, so the size check does not
            // serialize the PDF.
            content: String::new(),
            media_type: "application/pdf",
            page_count,
            pages: sizes,
            region,
            font_bundle: writer.font_bundle(),
            snapshot: snapshot.into(),
        };
        let mut response = converted(
            known,
            Some(revision),
            OperationResult::PdfExport(Box::new(result)),
            losses,
        );
        response.model_id = Some(PDF_MODEL.into());
        // The limit is on the whole reply, which also holds the snapshot and the losses.
        let reply_bytes = reply_size(&response, content_bytes);
        if reply_bytes > MAX_REPLY_BYTES {
            return known.invalid(reply_too_large(
                "pdf_too_large",
                "PDF",
                content_bytes,
                Some(reply_bytes),
            ));
        }
        if let Some(refusal) =
            export_consent_refusal(&response.loss_report, &pdf, p.accepted_losses.as_deref())
        {
            return known.invalid(refusal);
        }
        let Some(OperationResult::PdfExport(result)) = response.result.as_mut() else {
            unreachable!("the reply was built with the PDF result");
        };
        result.content = transport_base64::encode(&pdf);
        response
    }
}

/// The pages of the PDF, in page order. With a page setup, one page per cell in row-major order,
/// empty cells included, each the size of its cell. Without one, the single page of the drawing.
fn pdf_pages(
    scene_pages: Option<&ScenePages>,
    view_box: ViewBox,
) -> Result<Vec<PdfPage>, Diagnostic> {
    let Some(scene_pages) = scene_pages else {
        return drawing_page(view_box);
    };
    Ok(scene_pages
        .cells
        .iter()
        .map(|cell| {
            let rect = &cell.rect_pt;
            PdfPage {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            }
        })
        .collect())
}

/// The size of each page, in page order. The index is the page's position, which is the row-major
/// index of its cell because the cells are listed in that order, or 0 for the one page of a drawing
/// without a page setup.
fn page_sizes(pages: &[PdfPage]) -> Vec<PdfPageSize> {
    pages
        .iter()
        .enumerate()
        .map(|(index, page)| PdfPageSize {
            index,
            width_pt: page.width,
            height_pt: page.height,
        })
        .collect()
}

/// The one page of a drawing without a page setup: the drawing's `viewBox`, as the SVG and PNG
/// exports draw it. A drawing with nothing drawn is refused, and so is a side over the longest page
/// a PDF holds. The negated comparison also refuses NaN.
fn drawing_page(view_box: ViewBox) -> Result<Vec<PdfPage>, Diagnostic> {
    if !(view_box.width > 0.0 && view_box.height > 0.0) {
        return Err(diagnostic(
            "pdf_empty_drawing",
            "The drawing is empty and has no page setup: there is nothing to write.",
            Map::new(),
        ));
    }
    if view_box.width > MAX_PAGE_SIDE_PT || view_box.height > MAX_PAGE_SIDE_PT {
        let mut details = Map::new();
        details.insert("width_pt".into(), view_box.width.into());
        details.insert("height_pt".into(), view_box.height.into());
        details.insert("max_page_side_pt".into(), MAX_PAGE_SIDE_PT.into());
        return Err(diagnostic(
            "pdf_too_large",
            format!(
                "The page would be {} x {} pt; at most {MAX_PAGE_SIDE_PT} pt a side is written.",
                view_box.width, view_box.height
            ),
            details,
        ));
    }
    Ok(vec![PdfPage {
        x: view_box.x,
        y: view_box.y,
        width: view_box.width,
        height: view_box.height,
    }])
}

/// The one page of a page or selection region: the region's rectangle of the drawing. A page
/// cell is within the page side limit that a page setup keeps. A selection region is checked as
/// a drawing without a page setup is (`drawing_page`), so a side over the longest page a PDF
/// holds is refused as `pdf_too_large`.
fn region_page(drawn: &DrawnRegion) -> Result<Vec<PdfPage>, Diagnostic> {
    if drawn.cell.is_some() {
        let rect = drawn.view_box;
        return Ok(vec![PdfPage {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }]);
    }
    drawing_page(drawn.view_box)
}

/// The losses of the page cells, in feature order: `pdf_page_crossing` for the units whose ink
/// crosses their cell's printable area, which the PDF may cut at the page edge, then `pdf_off_grid`
/// for the units on no cell, which the PDF does not print. A drawing without a page setup has none.
fn page_losses(pages: Option<&ScenePages>) -> Vec<Loss> {
    let Some(pages) = pages else {
        return Vec::new();
    };
    let mut losses: Vec<Loss> = Vec::new();
    let mut cell_indices: Vec<String> = Vec::new();
    let mut entries: Vec<String> = Vec::new();
    for cell in &pages.cells {
        if !cell.crossing.is_empty() {
            cell_indices.push(cell.index.to_string());
            entries.push(format!(
                "cell {}: {}",
                cell.index,
                unit_list(&cell.crossing)
            ));
        }
    }
    if !entries.is_empty() {
        losses.push(Loss {
            feature: "pdf_page_crossing".into(),
            source_path: format!("document.page_setup.cells[{}]", cell_indices.join(", ")),
            disposition: LossDisposition::Dropped,
            reason: format!(
                "These units cross the printable area of their page cell, so their ink may be cut \
                 at the page edge: {}.",
                entries.join("; ")
            ),
            semantic_impact: SemanticImpact::Rendering,
            consent: LossConsent::Required,
        });
    }
    if !pages.off_grid.is_empty() {
        losses.push(Loss {
            feature: "pdf_off_grid".into(),
            source_path: units_path(&pages.off_grid),
            disposition: LossDisposition::Dropped,
            reason: format!(
                "These units lie on no page cell and are not printed: {}.",
                unit_list(&pages.off_grid)
            ),
            semantic_impact: SemanticImpact::Rendering,
            consent: LossConsent::Required,
        });
    }
    losses
}

/// The refusal of a PDF writer that could not read the drawing or could not write the PDF.
fn write_failure(error: PdfError) -> Diagnostic {
    let message = match error {
        PdfError::InvalidSvg(message) => {
            format!("The drawing could not be read for the PDF: {message}")
        }
        PdfError::Writing(message) => format!("The PDF could not be written: {message}"),
    };
    diagnostic("pdf_render_failed", message, Map::new())
}
