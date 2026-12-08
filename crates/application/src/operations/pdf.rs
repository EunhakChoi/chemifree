//! The PDF export (P40 S4a) as `document.export` with `format: "pdf"`: the SVG drawing of the same
//! snapshot written by the connected PDF writer (`crate::pdf`), with one page per page cell of the
//! page setup, or one page sized to the drawing without one. Export only; it changes neither the
//! document nor its history.

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::Map;

use super::interchange::export_consent_refusal;
use super::png::{reply_size, reply_too_large};
use super::png_losses::raster_losses;
use super::{
    Diagnostic, DocumentResult, Known, Loss, LossConsent, LossDisposition, OperationResponse,
    OperationResult, Outcome, SemanticImpact, converted, diagnostic, failure,
};
use crate::pdf::{MAX_PAGE_SIDE_PT, PDF_MODEL, PdfError, PdfPage, PdfRequest};
use crate::raster::MAX_REPLY_BYTES;
use crate::svg::{self, PageUnit, ScenePages, ViewBox, drawn_text, id_list};
use crate::{Application, CapabilityCatalog, DocumentRepository, transport_base64};

/// The `document.export` parameters for `format: "pdf"`. The pages come from the document's page
/// setup, so the export takes no option of its own.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PdfExportParameters {
    format: String,
    document_id: String,
    /// The `loss_digest` of the refusal that showed what the PDF does not draw.
    #[serde(default)]
    accepted_losses: Option<String>,
}

/// The size of one page of a PDF export, in pt.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PdfPageSize {
    /// The row-major index of the page cell that the page is, or 0 for the one page of a drawing
    /// without a page setup.
    pub index: usize,
    /// The width of the page, in pt.
    pub width_pt: f64,
    /// The height of the page, in pt.
    pub height_pt: f64,
}

/// A PDF of the document's drawing, with the working copy it was drawn from. Its losses are those
/// of the SVG drawing, except the page setup, which the pages lay out, plus the page losses and the
/// raster losses of the bundled fonts.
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
    /// The bundled fonts that drew the text, as the PDF writer names them.
    pub font_bundle: &'static str,
    /// The working copy the PDF was drawn from.
    pub snapshot: DocumentResult,
}

impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R> {
    /// Writes the PDF from the document view taken under the session lock, so the lock is not held
    /// while the PDF is written. A drawing that no page can hold is refused before any page is
    /// written. The reply is checked against the reply limit as a whole, with its snapshot and
    /// losses, and the losses are checked for consent against the PDF bytes before the reply is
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
        let snapshot = match self.documents.get(&p.document_id) {
            Ok(response) => response,
            Err(error) => {
                return known.reply(
                    Outcome::Error,
                    error.current_revision,
                    None,
                    vec![failure(&error)],
                );
            }
        };
        // The layout is taken once: the SVG text, the pages and the drawn text all come from it.
        let (layout, view_box) = svg::layout_and_view_box(&snapshot.document);
        let scene_pages = svg::page_units(&snapshot.document, &layout);
        let pages = match pdf_pages(scene_pages.as_ref(), view_box) {
            Ok(pages) => pages,
            Err(refusal) => return known.invalid(refusal),
        };
        let sizes = page_sizes(&pages);
        let svg_text = svg::write_document(&snapshot.document, &layout, view_box);
        let texts = drawn_text(&snapshot.document, &layout);
        // The page setup is not a loss here: the pages lay it out, so the PDF shows its cells.
        let mut losses: Vec<Loss> = svg::svg_losses(&snapshot.document)
            .into_iter()
            .filter(|loss| loss.feature != "page_setup")
            .collect();
        losses.extend(page_losses(scene_pages.as_ref()));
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
            source_path: off_grid_path(&pages.off_grid),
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

/// The units in the order given, as the losses name them: an object by its ID, and an instance
/// component by its instance's ID and its atoms, such as `i1[a1, a2]`.
fn unit_list(units: &[PageUnit]) -> String {
    let shown: Vec<String> = units
        .iter()
        .map(|unit| match unit {
            PageUnit::Object { object } => object.clone(),
            PageUnit::Instance { instance, atoms } => format!("{instance}[{}]", atoms.join(", ")),
        })
        .collect();
    shown.join(", ")
}

/// The source path of the units on no cell: the atoms of their instance components, then their
/// objects, each bracketed in ID order, as the raster losses name theirs.
fn off_grid_path(units: &[PageUnit]) -> String {
    let mut atom_ids: BTreeSet<&str> = BTreeSet::new();
    let mut object_ids: BTreeSet<&str> = BTreeSet::new();
    for unit in units {
        match unit {
            PageUnit::Object { object } => {
                object_ids.insert(object.as_str());
            }
            PageUnit::Instance { atoms, .. } => {
                atom_ids.extend(atoms.iter().map(String::as_str));
            }
        }
    }
    let mut parts: Vec<String> = Vec::new();
    let atoms: Vec<&str> = atom_ids.into_iter().collect();
    if let Some(list) = id_list(atoms) {
        parts.push(format!("document.atoms{list}"));
    }
    let objects: Vec<&str> = object_ids.into_iter().collect();
    if let Some(list) = id_list(objects) {
        parts.push(format!("document.scene.objects{list}"));
    }
    parts.join(" / ")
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
