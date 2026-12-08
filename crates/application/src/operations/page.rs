//! Page move and page duplicate (P40 S2): `document.page_move_plan` and `document.page_move`
//! exchange the content of two page cells, or move it into an empty one, and
//! `document.page_duplicate_plan` and `document.page_duplicate` copy one cell into an empty cell.
//! Each plan and its commit share one closed input and one reply shape.

use serde::{Deserialize, Serialize};

use super::{DocumentResult, Known, OperationResponse, OperationResult, Outcome};
use crate::contract::SelectionDto;
use crate::page_edit::PageEdit;
use crate::{Application, CapabilityCatalog, DocumentRepository};

/// The closed input of all four page operations; `from` and `to` are row-major page cell indices.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PageParameters {
    pub document_id: String,
    pub expected_revision: u64,
    pub from: u64,
    pub to: u64,
    #[serde(default)]
    pub selection_before: Option<SelectionDto>,
}

/// The translation that carries cell `from`'s content onto cell `to`, in pt: the origin of `to`
/// minus the origin of `from`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PageDelta {
    pub dx: f64,
    pub dy: f64,
}

/// A page move or duplicate: the candidate (plan) or the committed snapshot, and, in a plan only,
/// the unchanged source snapshot it was planned against.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PageEditResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<DocumentResult>,
    pub snapshot: DocumentResult,
    pub from: u64,
    pub to: u64,
    pub delta: PageDelta,
}

impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R> {
    /// Answers a page plan (`preview`) or commits a page edit with the same reply shape.
    pub(super) fn resolve_page_edit(
        &self,
        known: &Known,
        parameters: PageParameters,
        kind: PageEdit,
        preview: bool,
    ) -> OperationResponse {
        let resolved = if preview {
            self.documents
                .page_edit_plan(&parameters, kind)
                .map(|(source, after)| (Some(source), after))
        } else {
            self.documents
                .page_edit(&known.request_id, &parameters, kind)
                .map(|after| (None, after))
        };
        let (source, snapshot) = match resolved {
            Ok(pair) => pair,
            Err(error) => {
                return known.reply(
                    Outcome::Error,
                    error.current_revision,
                    None,
                    vec![super::failure(&error)],
                );
            }
        };
        let delta = usize::try_from(parameters.from)
            .ok()
            .zip(usize::try_from(parameters.to).ok())
            .and_then(|(from, to)| crate::svg::page_delta(&snapshot.document, from, to));
        // Unreachable for a reply these operations build: the plan already refused a missing page
        // setup and out-of-range cells, and page edits never change the setup. The refusal keeps
        // a violated invariant typed rather than panicking inside a request.
        let Some((dx, dy)) = delta else {
            let error = crate::page_edit::refusal(
                crate::page_edit::PAGE_SETUP_MISSING,
                "The document has no page setup",
                snapshot.document.revision,
            );
            return known.reply(
                Outcome::Error,
                error.current_revision,
                None,
                vec![super::failure(&error)],
            );
        };
        let revision = source
            .as_ref()
            .map_or(snapshot.document.revision, |source| {
                source.document.revision
            });
        let result = PageEditResult {
            source: source.map(Into::into),
            snapshot: snapshot.into(),
            from: parameters.from,
            to: parameters.to,
            delta: PageDelta { dx, dy },
        };
        known.reply(
            Outcome::Ok,
            Some(revision),
            Some(OperationResult::PageEdit(Box::new(result))),
            Vec::new(),
        )
    }
}
