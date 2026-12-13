//! Plans the commands of the page move and page duplicate operations. The page cells come from
//! `svg::page_units`, the function that `render.scene` lists them with. The operations apply a
//! plan in one transaction through `Application::execute`; no adapter calls this module directly.

use chemifree_domain::document::{AtomId, Command, Document, EditError, ObjectId, Vector};
use chemifree_domain::scene::SelectionRequest;

use crate::contract::DocumentResponse;
use crate::error::{ApplicationError, ErrorCode};
use crate::svg::{self, PageUnit};

mod duplicate;

/// The document has no page setup, so it has no page cells.
pub(crate) const PAGE_SETUP_MISSING: &str = "page_setup_missing";
/// `from` or `to` is not a row-major index of the page grid.
pub(crate) const PAGE_INDEX_OUT_OF_RANGE: &str = "page_index_out_of_range";
/// `from` and `to` name the same page cell.
pub(crate) const PAGE_SAME_CELL: &str = "page_same_cell";
/// A unit whose ink crosses its cell's printable rectangle blocks a move from either cell, and
/// blocks a duplicate from its source cell.
pub(crate) const PAGE_CROSSING_UNIT: &str = "page_crossing_unit";
/// A duplicate's target cell holds a unit, or a unit that crosses it.
pub(crate) const PAGE_TARGET_NOT_EMPTY: &str = "page_target_not_empty";
/// A moved coordinate would leave the document's coordinate limits.
pub(crate) const PAGE_COORDINATE_LIMIT: &str = "page_coordinate_limit";

/// The two page edits. They share the setup and index checks of `plan`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PageEdit {
    Move,
    Duplicate,
}

/// The commands of one page edit and the selection they leave (`None` keeps the selection).
/// No commands means the edit changes nothing.
pub(crate) struct PagePlan {
    pub(crate) commands: Vec<Command>,
    pub(crate) after: Option<SelectionRequest>,
}

/// An invalid-command refusal with a page reason code, judged at `revision`.
pub(crate) fn refusal(
    reason: &'static str,
    message: impl Into<String>,
    revision: u64,
) -> ApplicationError {
    ApplicationError {
        current_revision: Some(revision),
        invalid_reason: Some(reason),
        ..ApplicationError::new(ErrorCode::InvalidCommand, message)
    }
}

/// The refusal for a document without a page setup, which has no page cells.
fn no_page_setup(revision: u64) -> ApplicationError {
    refusal(
        PAGE_SETUP_MISSING,
        "The document has no page setup",
        revision,
    )
}

/// Plans `kind` from page cell `from` to page cell `to`, both row-major indices, on `document`.
/// The checks run in a fixed order and the first failure is the refusal: the page setup, the two
/// indices, the same cell, then the checks of the edit itself.
pub(crate) fn plan(
    document: &Document,
    kind: PageEdit,
    from: u64,
    to: u64,
) -> Result<PagePlan, ApplicationError> {
    let revision = document.revision();
    let view = DocumentResponse::new(document, 0, None).document;
    let (geometry, measurements) = document
        .geometry_and_measurement_evaluations(None)
        .map_err(|error| ApplicationError {
            current_revision: Some(revision),
            ..ApplicationError::new(ErrorCode::InvalidCommand, error.to_string())
        })?;
    // The units are those render.scene lists, geometry objects and measurements included
    // (P37 S2a2, S3b).
    let (layout, _) = svg::layout_with_evaluations(&view, &geometry, &measurements);
    let Some(pages) = svg::page_units(&view, &layout) else {
        return Err(no_page_setup(revision));
    };
    let source = cell_at(&pages.cells, from, "from", revision)?;
    let target = cell_at(&pages.cells, to, "to", revision)?;
    if from == to {
        return Err(refusal(
            PAGE_SAME_CELL,
            format!("from and to both name page cell {from}"),
            revision,
        ));
    }
    let Some((dx, dy)) = svg::page_delta(&view, source.index, target.index) else {
        return Err(no_page_setup(revision));
    };
    let delta = Vector { dx, dy };
    match kind {
        PageEdit::Move => {
            for cell in [source, target] {
                if !cell.crossing.is_empty() {
                    return Err(crossing_refusal(cell, revision));
                }
            }
            let mut commands = translate(&source.members, delta)?;
            commands.extend(translate(&target.members, Vector { dx: -dx, dy: -dy })?);
            check_limits(document, &commands, revision)?;
            Ok(PagePlan {
                commands,
                after: None,
            })
        }
        PageEdit::Duplicate => {
            if !source.crossing.is_empty() {
                return Err(crossing_refusal(source, revision));
            }
            if !target.members.is_empty() || !target.crossing.is_empty() {
                return Err(refusal(
                    PAGE_TARGET_NOT_EMPTY,
                    format!("page cell {} is not empty", target.index),
                    revision,
                ));
            }
            duplicate::commands(document, source, delta)
        }
    }
}

/// The page cell at row-major `index`, or a refusal that names `which` (`from` or `to`) when the
/// grid has no such cell.
fn cell_at<'a>(
    cells: &'a [svg::PageCell],
    index: u64,
    which: &str,
    revision: u64,
) -> Result<&'a svg::PageCell, ApplicationError> {
    let count = cells.len();
    usize::try_from(index)
        .ok()
        .and_then(|found| cells.get(found))
        .ok_or_else(|| {
            refusal(
                PAGE_INDEX_OUT_OF_RANGE,
                format!("{which} {index} is not a page cell index; the grid has {count} cells"),
                revision,
            )
        })
}

/// The refusal for a unit whose ink crosses the printable rectangle of `cell`.
fn crossing_refusal(cell: &svg::PageCell, revision: u64) -> ApplicationError {
    refusal(
        PAGE_CROSSING_UNIT,
        format!(
            "page cell {} has a unit that crosses its printable rectangle",
            cell.index
        ),
        revision,
    )
}

/// The move commands that translate `units` by `delta`: one `MoveObjects` for the object units
/// when there are any, which comes first, then one `MoveAtoms` per instance unit, each naming its
/// instance.
fn translate(units: &[PageUnit], delta: Vector) -> Result<Vec<Command>, ApplicationError> {
    let mut objects: Vec<ObjectId> = Vec::new();
    let mut atom_moves: Vec<Command> = Vec::new();
    for unit in units {
        match unit {
            PageUnit::Object { object } => objects.push(parse_id(object, ObjectId::parse)?),
            PageUnit::Instance { instance, atoms } => atom_moves.push(Command::MoveAtoms {
                atoms: parse_ids(atoms, AtomId::parse)?,
                delta,
                instance: Some(parse_id(instance, ObjectId::parse)?),
            }),
        }
    }
    let mut commands = Vec::with_capacity(atom_moves.len() + 1);
    if !objects.is_empty() {
        commands.push(Command::MoveObjects { objects, delta });
    }
    commands.extend(atom_moves);
    Ok(commands)
}

/// Parses one identifier of a page unit. The identifiers come from the document's own view, so a
/// failure is an ordinary invalid command rather than a page refusal.
fn parse_id<T>(id: &str, parse: fn(&str) -> Option<T>) -> Result<T, ApplicationError> {
    parse(id).ok_or_else(|| {
        ApplicationError::new(
            ErrorCode::InvalidCommand,
            format!("unreadable identifier {id}"),
        )
    })
}

/// Parses the identifiers of one page unit, in order.
fn parse_ids<T>(ids: &[String], parse: fn(&str) -> Option<T>) -> Result<Vec<T>, ApplicationError> {
    ids.iter().map(|id| parse_id(id, parse)).collect()
}

/// Refuses a move whose translated coordinates would leave the document's coordinate limits. The
/// probe applies `commands` to a copy of `document`. Any other refusal is left to the real
/// transaction, which reports it.
fn check_limits(
    document: &Document,
    commands: &[Command],
    revision: u64,
) -> Result<(), ApplicationError> {
    if commands.is_empty() {
        return Ok(());
    }
    let mut probe = document.clone();
    match probe.apply(commands) {
        Err(error) if matches!(error.error, EditError::CoordinateOutOfRange) => Err(refusal(
            PAGE_COORDINATE_LIMIT,
            "a moved coordinate would leave the document coordinate limits",
            revision,
        )),
        _ => Ok(()),
    }
}
