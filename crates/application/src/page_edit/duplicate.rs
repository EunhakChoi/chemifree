//! Page duplicate: copies a page cell's member units through the existing clipboard paste paths,
//! and the geometry objects that rest on the copied atoms.

use std::collections::{BTreeMap, BTreeSet};

use chemifree_domain::clipboard::{self as graph_clipboard, FragmentError};
use chemifree_domain::document::{AtomId, AtomRef, Command, Document, ObjectId, Vector};
use chemifree_domain::scene::{
    Geometry, GeometryBasis, GeometryBasisRef, GeometryKind, GeometryState, ObjectRef,
    ReferenceTarget, SceneObject, SceneReference, Selection, SelectionRequest,
};
use chemifree_domain::scene_clipboard;

use super::PagePlan;
use crate::error::{ApplicationError, ErrorCode};
use crate::svg::{PageCell, PageUnit};

/// The commands that copy every member of `source` by `delta`, the geometry objects resting on the
/// copied atoms with remapped bases, and the selection they leave. A geometry unit is not pasted:
/// `copy_geometry` copies it with the atoms it rests on.
///
/// The chemistry is one graph paste and the graphics one scene paste, and the graph commands come
/// first. The graph paste names the atoms and bonds it creates by their index from the start of
/// the transaction, while the scene paste names its objects by the ids it predicts from the
/// document's next object serial, which no graph command allocates. The geometry commands come
/// last, so those predicted ids stay valid. An empty `source` gives no commands and no selection.
///
/// # Errors
/// Refuses what the graph or scene clipboard path refuses, with that path's reason code, such as
/// abbreviation displays, images, captions, instances or geometry objects inside groups, and
/// several instances. Returns `InvalidCommand` for a unit whose identifier does not parse.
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
                let id = object_id(object)?;
                // A geometry unit (P37 S2a2) is copied by `copy_geometry` with the atoms it rests
                // on; the scene clipboard refuses geometry.
                if !matches!(document.object(id), Some(SceneObject::Geometry(_))) {
                    objects.insert(id);
                }
            }
        }
    }
    let mut commands = Vec::new();
    let mut after = SelectionRequest::default();
    let mut atom_map: BTreeMap<AtomId, AtomId> = BTreeMap::new();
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
        atom_map = plan
            .atoms
            .iter()
            .map(|mapping| (mapping.source, mapping.target))
            .collect();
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
    if let Some(instance) = instance {
        copy_geometry(document, instance, &atom_map, &mut commands)?;
    }
    Ok(PagePlan {
        after: (!commands.is_empty()).then_some(after),
        commands,
    })
}

/// Copies each geometry object, in ascending id order, whose every atom basis is a placement of
/// `instance` on a copied atom and whose every object basis was copied before it; its bases point
/// at the copies. A plane whose 3D state is `needs_3d` is skipped, because adding it would be
/// refused (`geometry_needs_3d`), and so is everything resting on it. Copies are page roots and
/// are not added to the selection.
///
/// # Errors
/// Refuses a grouped geometry object that would be copied, with the scene clipboard's reference
/// refusal, because a page root copy cannot keep its group.
fn copy_geometry(
    document: &Document,
    instance: ObjectId,
    atoms: &BTreeMap<AtomId, AtomId>,
    commands: &mut Vec<Command>,
) -> Result<(), ApplicationError> {
    let evaluations = document
        .geometry_evaluations(None)
        .map_err(|error| ApplicationError {
            current_revision: Some(document.revision()),
            ..ApplicationError::new(ErrorCode::InvalidCommand, error.to_string())
        })?;
    let skipped: BTreeSet<ObjectId> = evaluations
        .into_iter()
        .filter(|evaluation| {
            evaluation.geometry == GeometryKind::Plane
                && evaluation.d3.state == GeometryState::Needs3d
        })
        .map(|evaluation| evaluation.object)
        .collect();
    let mut sources: Vec<(ObjectId, Option<ObjectId>, &Geometry)> = document
        .scene_objects()
        .into_iter()
        .filter_map(|(id, parent, object)| match object {
            SceneObject::Geometry(geometry) => Some((id, parent, geometry)),
            _ => None,
        })
        .collect();
    sources.sort_by_key(|(id, _, _)| *id);
    let mut copied: BTreeMap<ObjectId, usize> = BTreeMap::new();
    'objects: for (id, parent, source) in sources {
        if skipped.contains(&id) {
            continue;
        }
        let mut basis: Vec<GeometryBasisRef> = Vec::with_capacity(source.basis.len());
        for entry in &source.basis {
            basis.push(match *entry {
                GeometryBasis::Atom(key) => match atoms.get(&key.atom) {
                    Some(target) if key.instance == instance => GeometryBasisRef::Atom {
                        instance,
                        atom: AtomRef::Id(*target),
                    },
                    _ => continue 'objects,
                },
                GeometryBasis::Object(object) => match copied.get(&object) {
                    Some(command) => GeometryBasisRef::Object(ObjectRef::Created(*command)),
                    None => continue 'objects,
                },
            });
        }
        if parent.is_some() {
            return Err(grouped_refusal(document, id, source));
        }
        copied.insert(id, commands.len());
        commands.push(Command::AddGeometry {
            geometry: source.geometry,
            basis,
            value: source.value,
            color: source.color.clone(),
            parent: None,
            index: None,
        });
    }
    Ok(())
}

/// The refusal of a grouped geometry object that a page copy would make a page root. It is the scene
/// clipboard's refusal of a geometry object, which names the first basis entry.
fn grouped_refusal(document: &Document, id: ObjectId, geometry: &Geometry) -> ApplicationError {
    scene_refusal(
        document,
        scene_clipboard::SceneFragmentError::ReferenceUnsupported(SceneReference {
            source: id,
            target: geometry
                .basis
                .first()
                .map_or(ReferenceTarget::Object(id), |entry| entry.target()),
        }),
    )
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
