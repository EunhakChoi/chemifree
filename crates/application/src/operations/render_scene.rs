//! `render.scene` (P38, track T3 step 1): the layout that the SVG export draws, returned as data
//! for a painter. It reads the document's current working copy, unsaved edits included, as
//! `document.export` does, and changes neither the document, its revision nor its history. It
//! paints nothing and asks no consent: what the layout does not draw is listed in
//! `not_laid_out`, for information only. With a page setup, `pages` places the drawn units on the
//! page cells from the same laid-out ink, so the page grid is not listed in `not_laid_out`.

use serde::{Deserialize, Serialize};

use super::{Known, OperationResponse, OperationResult, Outcome, failure};
use crate::svg::{self, ADVANCE_TABLE_ID, DrawingLayout, SCENE_MODEL, ScenePages, ViewBox};
use crate::{Application, CapabilityCatalog, DocumentRepository};

/// The `render.scene` parameters: the whole document, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RenderSceneParameters {
    document_id: String,
}

/// The working copy a scene was laid out from: deliberately its id and revision only, not the
/// whole document that `document.export` echoes, since the layout already describes the drawing.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SceneSnapshot {
    pub document_id: String,
    pub revision: u64,
}

/// The layout of a whole document as `render_drawing` draws it, and its view box.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RenderSceneResult {
    /// Always `SCENE_MODEL`.
    pub model: &'static str,
    /// The label advance table that the layout's text was measured with.
    pub font_table: &'static str,
    /// The rectangle the layout occupies, in pt: the SVG export's `viewBox`.
    pub view_box: ViewBox,
    pub snapshot: SceneSnapshot,
    /// In pt, exactly as the SVG export lays it out (bond stroke ends and view box edges are
    /// rounded to the hundredth there; the reply adds no rounding).
    pub layout: DrawingLayout,
    /// The page cells of the page setup and the units on and off them, from the laid-out ink;
    /// null without a page setup.
    pub pages: Option<ScenePages>,
    /// The codes of this document's SVG losses that the layout does not draw either, in the loss
    /// table's order. Information only: nothing needs consent. The page grid is in `pages`, so
    /// `page_setup` is never listed here.
    pub not_laid_out: Vec<String>,
}

impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R> {
    /// Lays out the document view taken under the session lock; the lock is not held while the
    /// layout is computed.
    pub(super) fn render_scene(
        &self,
        known: &Known,
        p: RenderSceneParameters,
    ) -> OperationResponse {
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
        let view = &snapshot.document;
        let (layout, view_box) = svg::layout_with_evaluations(view, &geometry, &measurements);
        let pages = svg::page_units(view, &layout);
        // The page grid is laid out in `pages`, so it is not listed here. The SVG and PNG exports
        // draw no pages and still report it.
        let not_laid_out: Vec<String> = svg::layout_gaps(view)
            .into_iter()
            .filter(|loss| loss.feature != "page_setup")
            .map(|loss| loss.feature)
            .collect();
        let revision = view.revision;
        let result = RenderSceneResult {
            model: SCENE_MODEL,
            font_table: ADVANCE_TABLE_ID,
            view_box,
            snapshot: SceneSnapshot {
                document_id: view.id.clone(),
                revision,
            },
            layout,
            pages,
            not_laid_out,
        };
        let mut response = known.reply(
            Outcome::Ok,
            Some(revision),
            Some(OperationResult::RenderScene(Box::new(result))),
            Vec::new(),
        );
        response.model_id = Some(SCENE_MODEL.into());
        response
    }
}
