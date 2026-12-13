//! Page duplicate: copies a page cell's member units through the existing clipboard paste paths,
//! then the geometry and then the measurement objects that rest on the copied atoms.

use std::collections::{BTreeMap, BTreeSet};

use chemifree_domain::clipboard::{self as graph_clipboard, FragmentError};
use chemifree_domain::document::{AtomId, AtomRef, Command, Document, EditError, ObjectId, Vector};
use chemifree_domain::scene::{
    Geometry, GeometryBasis, GeometryBasisRef, GeometryKind, GeometryState, Measurement, ObjectRef,
    ReferenceTarget, SceneObject, SceneReference, Selection, SelectionRequest,
};
use chemifree_domain::scene_clipboard;

use super::PagePlan;
use crate::error::{ApplicationError, ErrorCode};
use crate::svg::{PageCell, PageUnit};

/// The commands that copy every member of `source` by `delta`, the geometry and measurement
/// objects resting on the copied atoms with remapped bases, and the selection they leave. A
/// geometry or measurement unit is not pasted: `copy_geometry` and `copy_measurements` copy it
/// with the atoms it rests on.
///
/// The chemistry is one graph paste and the graphics one scene paste, and the graph commands come
/// first. The graph paste names the atoms and bonds it creates by their index from the start of
/// the transaction, while the scene paste names its objects by the ids it predicts from the
/// document's next object serial, which no graph command allocates. The geometry and measurement
/// commands come last, so those predicted ids stay valid. An empty `source` gives no commands and
/// no selection.
///
/// # Errors
/// Refuses what the graph or scene clipboard path refuses, with that path's reason code, such as
/// abbreviation displays, images, captions, instances and several instances. Refuses a grouped
/// geometry or measurement object that would be copied, with the scene clipboard's reference
/// refusal. Returns `InvalidCommand` for a unit whose identifier does not parse.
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
                // on; the scene clipboard refuses geometry. A measurement is never a unit either,
                // so it is excluded here as a precaution and copied by `copy_measurements`.
                if !matches!(
                    document.object(id),
                    Some(SceneObject::Geometry(_) | SceneObject::Measurement(_))
                ) {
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
        let copied = copy_geometry(document, instance, &atom_map, &mut commands)?;
        copy_measurements(document, instance, &atom_map, &copied, &mut commands)?;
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
/// Returns the command index of each copy, keyed by the geometry object it copies, so that the
/// measurements can rest on the copies.
///
/// # Errors
/// Refuses a grouped geometry object that would be copied, with the scene clipboard's reference
/// refusal, because a page root copy cannot keep its group.
fn copy_geometry(
    document: &Document,
    instance: ObjectId,
    atoms: &BTreeMap<AtomId, AtomId>,
    commands: &mut Vec<Command>,
) -> Result<BTreeMap<ObjectId, usize>, ApplicationError> {
    let evaluations = document
        .geometry_evaluations(None)
        .map_err(|error| evaluation_refusal(document, error))?;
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
    for (id, parent, source) in sources {
        if skipped.contains(&id) {
            continue;
        }
        let Some(basis) = remap_basis(&source.basis, instance, atoms, &copied) else {
            continue;
        };
        if parent.is_some() {
            return Err(grouped_refusal(document, id, &source.basis));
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
    Ok(copied)
}

/// Copies each measurement object, in ascending id order, whose every atom basis is a placement of
/// `instance` on a copied atom and whose every object basis is a geometry object that was copied
/// into `geometry`. A measurement whose 2D state is `not_applicable` and whose 3D state is
/// `needs_3d` is skipped, because `add_measurement` would refuse it (`geometry_needs_3d`). Copies
/// are page roots and are not added to the selection.
///
/// # Errors
/// Refuses a grouped measurement object that would be copied, with the scene clipboard's reference
/// refusal, because a page root copy cannot keep its group.
fn copy_measurements(
    document: &Document,
    instance: ObjectId,
    atoms: &BTreeMap<AtomId, AtomId>,
    geometry: &BTreeMap<ObjectId, usize>,
    commands: &mut Vec<Command>,
) -> Result<(), ApplicationError> {
    let (_, evaluations) = document
        .geometry_and_measurement_evaluations(None)
        .map_err(|error| evaluation_refusal(document, error))?;
    let skipped: BTreeSet<ObjectId> = evaluations
        .into_iter()
        .filter(|evaluation| {
            evaluation.d2.state == GeometryState::NotApplicable
                && evaluation.d3.state == GeometryState::Needs3d
        })
        .map(|evaluation| evaluation.object)
        .collect();
    let mut sources: Vec<(ObjectId, Option<ObjectId>, &Measurement)> = document
        .scene_objects()
        .into_iter()
        .filter_map(|(id, parent, object)| match object {
            SceneObject::Measurement(measurement) => Some((id, parent, measurement)),
            _ => None,
        })
        .collect();
    sources.sort_by_key(|(id, _, _)| *id);
    for (id, parent, source) in sources {
        if skipped.contains(&id) {
            continue;
        }
        let Some(basis) = remap_basis(&source.basis, instance, atoms, geometry) else {
            continue;
        };
        if parent.is_some() {
            return Err(grouped_refusal(document, id, &source.basis));
        }
        commands.push(Command::AddMeasurement {
            measurement: source.measurement,
            basis,
            label_offset: source.label_offset,
            color: source.color.clone(),
            parent: None,
            index: None,
        });
    }
    Ok(())
}

/// The bases of a copy: each atom basis becomes a placement of `instance` on its copied atom, and
/// each object basis points at the copy of its geometry object, through the command index that
/// `copied` records. Returns `None` when an entry was not copied, which leaves its object out of
/// the page copy.
fn remap_basis(
    basis: &[GeometryBasis],
    instance: ObjectId,
    atoms: &BTreeMap<AtomId, AtomId>,
    copied: &BTreeMap<ObjectId, usize>,
) -> Option<Vec<GeometryBasisRef>> {
    let mut remapped: Vec<GeometryBasisRef> = Vec::with_capacity(basis.len());
    for entry in basis {
        remapped.push(match *entry {
            GeometryBasis::Atom(key) => match atoms.get(&key.atom) {
                Some(target) if key.instance == instance => GeometryBasisRef::Atom {
                    instance,
                    atom: AtomRef::Id(*target),
                },
                _ => return None,
            },
            GeometryBasis::Object(object) => match copied.get(&object) {
                Some(command) => GeometryBasisRef::Object(ObjectRef::Created(*command)),
                None => return None,
            },
        });
    }
    Some(remapped)
}

/// The refusal of a grouped geometry or measurement object that a page copy would make a page
/// root. It is the scene clipboard's refusal of such an object, which names the first basis entry.
fn grouped_refusal(document: &Document, id: ObjectId, basis: &[GeometryBasis]) -> ApplicationError {
    scene_refusal(
        document,
        scene_clipboard::SceneFragmentError::ReferenceUnsupported(SceneReference {
            source: id,
            target: basis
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

/// A refusal of a live evaluation the domain could not make, with the revision it was checked
/// against.
fn evaluation_refusal(document: &Document, error: EditError) -> ApplicationError {
    ApplicationError {
        current_revision: Some(document.revision()),
        ..ApplicationError::new(ErrorCode::InvalidCommand, error.to_string())
    }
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
