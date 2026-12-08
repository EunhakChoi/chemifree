//! Page duplicate: copies a page cell's member units through the existing clipboard paste paths.

use std::collections::BTreeSet;

use chemifree_domain::clipboard::{self as graph_clipboard, FragmentError};
use chemifree_domain::document::{AtomId, Document, ObjectId, Vector};
use chemifree_domain::scene::{Selection, SelectionRequest};
use chemifree_domain::scene_clipboard;

use super::PagePlan;
use crate::error::{ApplicationError, ErrorCode};
use crate::svg::{PageCell, PageUnit};

/// The commands that copy every member of `source` by `delta`, with the selection they leave.
///
/// The chemistry is one graph paste and the graphics one scene paste, and the graph commands come
/// first. The graph paste names the atoms and bonds it creates by their index from the start of
/// the transaction, while the scene paste names its objects by the ids it predicts from the
/// document's next object serial, which no graph command allocates. An empty `source` gives no
/// commands and no selection.
///
/// # Errors
/// Refuses what the graph or scene clipboard path refuses, with that path's reason code, such as
/// abbreviation displays, images, captions, instances inside groups and several instances.
/// Returns `InvalidCommand` for a unit whose identifier does not parse.
pub(super) fn commands(
    document: &Document,
    source: &PageCell,
    delta: Vector,
) -> Result<PagePlan, ApplicationError> {
    let mut instance: Option<ObjectId> = None;
    let mut atoms: BTreeSet<AtomId> = BTreeSet::new();
    let mut objects: BTreeSet<ObjectId> = BTreeSet::new();
    for unit in &source.members {
        match unit {
            PageUnit::Instance {
                instance: name,
                atoms: names,
            } => {
                let id = object_id(name)?;
                if instance.is_some_and(|first| first != id) {
                    return Err(graph_refusal(document, FragmentError::DestinationInstances));
                }
                instance = Some(id);
                for atom in names {
                    atoms.insert(atom_id(atom)?);
                }
            }
            PageUnit::Object { object } => {
                objects.insert(object_id(object)?);
            }
        }
    }
    let mut commands = Vec::new();
    let mut after = SelectionRequest::default();
    if let Some(instance) = instance {
        let copied = graph_clipboard::copy_fragment(
            document,
            &Selection {
                atoms,
                ..Selection::default()
            },
            instance,
        )
        .map_err(|error| graph_refusal(document, error))?;
        let plan = copied
            .fragment
            .paste_commands(document, delta)
            .map_err(|error| graph_refusal(document, error))?;
        commands.extend(plan.commands);
        after.atoms = plan.selection.atoms;
        after.bonds = plan.selection.bonds;
    }
    if !objects.is_empty() {
        let fragment = scene_clipboard::copy_fragment(
            document,
            &Selection {
                objects,
                ..Selection::default()
            },
        )
        .map_err(|error| scene_refusal(document, error))?;
        let plan = fragment
            .paste_commands(document, delta)
            .map_err(|error| scene_refusal(document, error))?;
        commands.extend(plan.commands);
        after.objects = plan.selection.objects;
    }
    Ok(PagePlan {
        after: (!commands.is_empty()).then_some(after),
        commands,
    })
}

/// The object identifier a page unit names. `render.scene` writes canonical identifiers only.
fn object_id(text: &str) -> Result<ObjectId, ApplicationError> {
    ObjectId::parse(text).ok_or_else(|| unparsed("object", text))
}

/// The atom identifier a page unit names. `render.scene` writes canonical identifiers only.
fn atom_id(text: &str) -> Result<AtomId, ApplicationError> {
    AtomId::parse(text).ok_or_else(|| unparsed("atom", text))
}

fn unparsed(kind: &str, text: &str) -> ApplicationError {
    ApplicationError::new(
        ErrorCode::InvalidCommand,
        format!("Page unit names an invalid {kind} identifier {text:?}"),
    )
}

/// A graph-path refusal, with the revision it was checked against.
fn graph_refusal(document: &Document, error: FragmentError) -> ApplicationError {
    ApplicationError {
        current_revision: Some(document.revision()),
        ..crate::clipboard::domain_refusal(error)
    }
}

/// A scene-path refusal, with the revision it was checked against.
fn scene_refusal(
    document: &Document,
    error: scene_clipboard::SceneFragmentError,
) -> ApplicationError {
    ApplicationError {
        current_revision: Some(document.revision()),
        ..crate::scene_clipboard::domain_refusal(error)
    }
}
