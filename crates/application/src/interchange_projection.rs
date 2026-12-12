//! Loss-accounted projection from a rich interchange tree into one editable graph.
//!
//! CDXML/CDX trees remain available separately. This projection names one page and one
//! top-level fragment; it never reuses their IDs as native IDs or treats unknown node types
//! as ordinary atoms. Source paths remain stable within the validated source tree.

mod stereo;

pub(crate) use stereo::reason_family;

use std::collections::{BTreeMap, HashMap};

use chemifree_domain::document::{
    Atom, AtomRef, BondOrder, BondRef, Command, Coordinate3d, Document as Drawing, DocumentId,
    MAX_COORDINATE_3D, NewAtomPositions, ObjectId, Point,
};
use chemifree_domain::element::Element;
use chemifree_domain::interchange::{
    Content, Document, Object, ObjectKind, PropertyKind, PropertyValue,
};
use chemifree_domain::states::{AtomKind, Radical};
use chemifree_domain::stereo::StereoMark;
use chemifree_domain::stereo_group::GroupKind;
use serde::Serialize;

use crate::contract::{DocumentResponse, DocumentView};
use crate::ct_projection::POINTS_PER_ANGSTROM;
use crate::interchange_codec::InterchangeError;
use crate::stereo_projection::{self, GroupFault, GroupInput};
use crate::{Loss, LossConsent, LossDisposition, SemanticImpact};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct SourceObject {
    pub path: String,
    pub id: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct ProjectedAtom {
    pub source: SourceObject,
    pub atomic_number: u8,
    pub position: [f64; 2],
    pub charge: i8,
    pub isotope: Option<u16>,
    pub radical: u8,
    /// The node's 3D position in angstrom (CDXML `xyz`, CDX 0x0201); absent when the file has none,
    /// and then omitted from the serialized projection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xyz: Option<[f64; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct ProjectedBond {
    pub source: SourceObject,
    /// Indices into `atoms`, not source IDs.
    pub begin: usize,
    pub end: usize,
    pub order: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Projection {
    pub document: SourceObject,
    pub page: SourceObject,
    pub fragment: SourceObject,
    pub atoms: Vec<ProjectedAtom>,
    pub bonds: Vec<ProjectedBond>,
    pub losses: Vec<Loss>,
    /// The exact transaction a preview or creation validates. Not serialized: the source it
    /// derives from is bound into the preview digest.
    #[serde(skip)]
    commands: Vec<Command>,
}

/// A selectable top-level fragment. Paths distinguish the source locations in a loss report.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Choice {
    pub page_id: u32,
    pub fragment_id: u32,
    pub page_path: String,
    pub fragment_path: String,
}

pub(crate) fn choices(document: &Document) -> Vec<Choice> {
    fn fragments(
        page_id: u32,
        page_path: &[usize],
        object: &Object,
        indices: &mut Vec<usize>,
        choices: &mut Vec<Choice>,
    ) {
        for (index, child) in object.children.iter().enumerate() {
            let Content::Object(child) = child else {
                continue;
            };
            indices.push(index);
            if child.kind == ObjectKind::Fragment {
                if let Some(fragment_id) = child.id {
                    choices.push(Choice {
                        page_id,
                        fragment_id,
                        page_path: path(page_path),
                        fragment_path: path(indices),
                    });
                }
            } else if child.kind == ObjectKind::Group {
                fragments(page_id, page_path, child, indices, choices);
            }
            indices.pop();
        }
    }

    let mut result = Vec::new();
    for (index, child) in document.root().children.iter().enumerate() {
        let Content::Object(page) = child else {
            continue;
        };
        if page.kind == ObjectKind::Page
            && let Some(page_id) = page.id
        {
            let page_path = vec![index];
            fragments(
                page_id,
                &page_path,
                page,
                &mut page_path.clone(),
                &mut result,
            );
        }
    }
    result
}

fn fail(code: &'static str, message: impl Into<String>) -> InterchangeError {
    InterchangeError {
        code,
        message: message.into(),
        line: None,
        column: None,
        offset: None,
    }
}

fn path(indices: &[usize]) -> String {
    let mut result = "root".to_owned();
    for index in indices {
        result.push_str(&format!(".children[{index}]"));
    }
    result
}

fn source(object: &Object, indices: &[usize]) -> SourceObject {
    SourceObject {
        path: path(indices),
        id: object.id,
    }
}

fn dropped(path: String, feature: &str, impact: SemanticImpact, reason: &str) -> Loss {
    Loss {
        consent: LossConsent::NotRequired,
        feature: feature.into(),
        source_path: path,
        disposition: LossDisposition::Dropped,
        reason: reason.into(),
        semantic_impact: impact,
    }
}

fn property<'a>(object: &'a Object, kind: &PropertyKind) -> Option<&'a PropertyValue> {
    object
        .properties
        .iter()
        .find(|entry| &entry.kind == kind)
        .map(|entry| &entry.value)
}

fn integer(object: &Object, kind: &PropertyKind, default: i64) -> Result<i64, InterchangeError> {
    match property(object, kind) {
        None => Ok(default),
        Some(PropertyValue::Integer(value)) => Ok(*value),
        _ => Err(fail(
            "invalid_document",
            format!("Property {kind:?} has the wrong type."),
        )),
    }
}

fn reference(object: &Object, kind: &PropertyKind) -> Result<u32, InterchangeError> {
    match property(object, kind) {
        Some(PropertyValue::ObjectReference(value)) => Ok(*value),
        _ => Err(fail(
            "invalid_document",
            format!("Bond lacks a valid {kind:?} reference."),
        )),
    }
}

fn has_opaque_property(object: &Object) -> bool {
    object.properties.iter().any(|property| {
        matches!(
            property.kind,
            PropertyKind::UnknownXml(_) | PropertyKind::UnknownBinary(_)
        )
    })
}

/// Finds a selected page and a top-level fragment below that page or one of its groups.
fn selection(
    document: &Document,
    page_id: u32,
    fragment_id: u32,
) -> Result<(Vec<usize>, Vec<usize>), InterchangeError> {
    let root = document.root();
    let page_index = root.children.iter().position(|child| matches!(child, Content::Object(object) if object.kind == ObjectKind::Page && object.id == Some(page_id)))
        .ok_or_else(|| fail("page_not_found", "No page has the requested ID."))?;
    let Content::Object(page) = &root.children[page_index] else {
        unreachable!("matched object")
    };
    fn visit(object: &Object, indices: &mut Vec<usize>, id: u32) -> Option<Vec<usize>> {
        for (index, child) in object.children.iter().enumerate() {
            let Content::Object(child) = child else {
                continue;
            };
            indices.push(index);
            if child.kind == ObjectKind::Fragment && child.id == Some(id) {
                return Some(indices.clone());
            }
            if child.kind == ObjectKind::Group
                && let Some(found) = visit(child, indices, id)
            {
                return Some(found);
            }
            indices.pop();
        }
        None
    }
    let page_path = vec![page_index];
    let fragment_path = visit(page, &mut page_path.clone(), fragment_id).ok_or_else(|| {
        fail(
            "fragment_not_found",
            "No top-level fragment on this page has the requested ID.",
        )
    })?;
    Ok((page_path, fragment_path))
}

fn at<'a>(root: &'a Object, indices: &[usize]) -> &'a Object {
    indices.iter().fold(root, |object, index| {
        let Content::Object(child) = &object.children[*index] else {
            unreachable!("selection paths name objects")
        };
        child
    })
}

/// CDXML `xyz` and CDX 0x0201 state a node's 3D position in points, 20 per angstrom, with y and z
/// negated relative to the stored angstrom coordinates. The orientation is from the REA analysis
/// and unverified against a real node sample. A zero is stored and written as +0.0.
fn angstrom_from_points(point: [f64; 3]) -> [f64; 3] {
    scale_flipped(point, |value| value / POINTS_PER_ANGSTROM)
}

/// The inverse of [`angstrom_from_points`]: a stored angstrom coordinate in points.
pub(crate) fn points_from_angstrom(point: [f64; 3]) -> [f64; 3] {
    scale_flipped(point, |value| value * POINTS_PER_ANGSTROM)
}

fn scale_flipped([x, y, z]: [f64; 3], scale: impl Fn(f64) -> f64) -> [f64; 3] {
    [scale(x), -scale(y), -scale(z)].map(positive_zero)
}

fn positive_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn atom(object: &Object, indices: &[usize]) -> Result<ProjectedAtom, InterchangeError> {
    if stereo::has_unread_property(object) {
        return Err(fail(
            "unsupported_node",
            format!(
                "{} has an uninterpreted attribute that may affect chemistry.",
                path(indices)
            ),
        ));
    }
    if object
        .children
        .iter()
        .any(|child| matches!(child, Content::Object(_) | Content::Text(_)))
    {
        return Err(fail(
            "unsupported_node",
            format!(
                "{} has a label or child object whose chemical interpretation is not established.",
                path(indices)
            ),
        ));
    }
    let node_type = integer(object, &PropertyKind::NodeType, 1)?;
    if node_type != 1 {
        return Err(fail(
            "unsupported_node",
            format!("{} is not an element node.", path(indices)),
        ));
    }
    let atomic_number = u8::try_from(integer(object, &PropertyKind::AtomicNumber, 6)?)
        .ok()
        .and_then(Element::from_atomic_number)
        .ok_or_else(|| {
            fail(
                "unsupported_element",
                format!("{} has an invalid element.", path(indices)),
            )
        })?
        .atomic_number();
    let charge = i8::try_from(integer(object, &PropertyKind::Charge, 0)?).map_err(|_| {
        fail(
            "unsupported_charge",
            format!("{} has an invalid charge.", path(indices)),
        )
    })?;
    let mass = integer(object, &PropertyKind::Isotope, 0)?;
    let isotope = if mass == 0 {
        None
    } else {
        Some(u16::try_from(mass).map_err(|_| {
            fail(
                "unsupported_isotope",
                "Isotope is outside the editor range.",
            )
        })?)
    };
    let radical = u8::try_from(integer(object, &PropertyKind::Radical, 0)?)
        .ok()
        .filter(|value| *value <= 3)
        .ok_or_else(|| {
            fail(
                "unsupported_radical",
                format!("{} has an unknown radical.", path(indices)),
            )
        })?;
    let position = match property(object, &PropertyKind::Position) {
        Some(PropertyValue::Point { x, y }) => [*x, *y],
        None => {
            return Err(fail(
                "missing_position",
                format!(
                    "{} has no position for the editor projection.",
                    path(indices)
                ),
            ));
        }
        _ => return Err(fail("invalid_document", "Node position is not a point.")),
    };
    Point::new(position[0], position[1]).map_err(|_| {
        fail(
            "coordinate_out_of_range",
            format!("{} cannot be placed in the editor.", path(indices)),
        )
    })?;
    let xyz = match property(object, &PropertyKind::Position3d) {
        None => None,
        Some(PropertyValue::Point3d { x, y, z }) => Some(angstrom_from_points([*x, *y, *z])),
        Some(_) => return Err(fail("invalid_document", "Node 3D position is not a point.")),
    };
    Ok(ProjectedAtom {
        source: source(object, indices),
        atomic_number,
        position,
        charge,
        isotope,
        radical,
        xyz,
    })
}

fn bond(
    object: &Object,
    indices: &[usize],
    ids: &HashMap<u32, usize>,
    losses: &mut Vec<Loss>,
) -> Result<(ProjectedBond, Option<StereoMark>), InterchangeError> {
    if stereo::has_unread_property(object) {
        return Err(fail(
            "unsupported_bond",
            format!(
                "{} has an uninterpreted attribute that may affect chemistry.",
                path(indices)
            ),
        ));
    }
    if object
        .children
        .iter()
        .any(|child| matches!(child, Content::Object(_) | Content::Text(_)))
    {
        return Err(fail(
            "unsupported_bond",
            format!(
                "{} has child content whose chemical interpretation is not established.",
                path(indices)
            ),
        ));
    }
    let begin = reference(object, &PropertyKind::BondBegin)?;
    let end = reference(object, &PropertyKind::BondEnd)?;
    let begin = *ids.get(&begin).ok_or_else(|| {
        fail(
            "invalid_reference",
            "Bond begins outside the selected fragment.",
        )
    })?;
    let end = *ids.get(&end).ok_or_else(|| {
        fail(
            "invalid_reference",
            "Bond ends outside the selected fragment.",
        )
    })?;
    let order = integer(object, &PropertyKind::BondOrder, 1)?;
    if order == 4096 {
        return Err(fail(
            "unsupported_bond",
            format!(
                "{} has a dative bond whose positive endpoint cannot be mapped confidently to the editor's donor endpoint.",
                path(indices)
            ),
        ));
    }
    if ![1, 2, 4, 128].contains(&order) {
        return Err(fail(
            "unsupported_bond",
            format!(
                "{} has a bond order or query outside the editor projection.",
                path(indices)
            ),
        ));
    }
    let mark = stereo::read_bond(object, &path(indices), order, losses)?;
    let projected = ProjectedBond {
        source: source(object, indices),
        begin,
        end,
        order: u16::try_from(order).expect("checked order"),
    };
    Ok((projected, mark))
}

/// A subtree-level rendering or document loss must not hide chemistry, references, or opaque
/// data inside it. Opaque objects are reported as a whole because their contents are unknown.
fn nested_semantic_losses(
    object: &Object,
    indices: &mut Vec<usize>,
    is_subtree_root: bool,
    losses: &mut Vec<Loss>,
) {
    if object.kind.is_opaque() {
        if !is_subtree_root {
            losses.push(dropped(
                path(indices),
                "opaque_object",
                SemanticImpact::Unknown,
                "This uninterpreted object and its contents are not stored in the editor.",
            ));
        }
        return;
    }
    if !is_subtree_root && object.kind == ObjectKind::Fragment {
        losses.push(dropped(
            path(indices),
            "unselected_fragment",
            SemanticImpact::Chemistry,
            "This molecular fragment is not included in the editor projection.",
        ));
    }
    if object.kind == ObjectKind::Represents {
        let description = match (
            property(object, &PropertyKind::RepresentObject),
            property(object, &PropertyKind::RepresentAttribute),
        ) {
            (
                Some(PropertyValue::ObjectReference(target)),
                Some(PropertyValue::Text(attribute)),
            ) => {
                format!(
                    "The represented-property reference to object {target}, attribute {attribute:?}, is not stored in the editor."
                )
            }
            _ => "The represented-property reference is not stored in the editor.".to_owned(),
        };
        losses.push(dropped(
            path(indices),
            "reference",
            SemanticImpact::Document,
            &description,
        ));
    }
    for (index, item) in object.properties.iter().enumerate() {
        if matches!(
            item.kind,
            PropertyKind::UnknownXml(_) | PropertyKind::UnknownBinary(_)
        ) {
            losses.push(dropped(
                format!("{}.properties[{index}]", path(indices)),
                "unprojected_property",
                SemanticImpact::Unknown,
                "This uninterpreted property is not stored in the editor.",
            ));
        }
    }
    for (index, child) in object.children.iter().enumerate() {
        if let Content::Object(child) = child {
            indices.push(index);
            nested_semantic_losses(child, indices, false, losses);
            indices.pop();
        }
    }
}

/// Reports unprojected subtrees and their material nested semantics, plus properties on the
/// selected objects.
fn losses_for_tree(
    object: &Object,
    indices: &mut Vec<usize>,
    page: &[usize],
    fragment: &[usize],
    losses: &mut Vec<Loss>,
) {
    let selected_container =
        indices.is_empty() || indices.as_slice() == page || indices.as_slice() == fragment;
    let selected_graph_item = indices.len() == fragment.len() + 1
        && indices.starts_with(fragment)
        && matches!(object.kind, ObjectKind::Node | ObjectKind::Bond);
    let ancestor = fragment.starts_with(indices) || page.starts_with(indices);
    if !selected_container && !selected_graph_item && !ancestor {
        let (feature, impact) = match &object.kind {
            ObjectKind::Page => ("unselected_page", SemanticImpact::Document),
            ObjectKind::Fragment => ("unselected_fragment", SemanticImpact::Chemistry),
            ObjectKind::Text | ObjectKind::StyleRun => ("styled_text", SemanticImpact::Rendering),
            ObjectKind::FontTable
            | ObjectKind::ColorTable
            | ObjectKind::Font
            | ObjectKind::Color => ("style_table", SemanticImpact::Rendering),
            ObjectKind::Graphic => ("graphic", SemanticImpact::Rendering),
            ObjectKind::Represents => ("reference", SemanticImpact::Document),
            ObjectKind::UnknownXml(_) | ObjectKind::UnknownBinary(_) => {
                ("opaque_object", SemanticImpact::Unknown)
            }
            _ => ("unprojected_object", SemanticImpact::Document),
        };
        if object.kind != ObjectKind::Represents {
            losses.push(dropped(
                path(indices),
                feature,
                impact,
                "This object and its contents are not represented in the editor projection.",
            ));
        }
        nested_semantic_losses(object, indices, true, losses);
        return;
    }
    if object.kind == ObjectKind::Group {
        losses.push(dropped(
            path(indices),
            "group",
            SemanticImpact::Document,
            "The selected graph is projected without its source group.",
        ));
    }
    for (index, item) in object.properties.iter().enumerate() {
        let consumed = selected_graph_item && stereo::is_carrier(&object.kind, &item.kind)
            || match &object.kind {
                ObjectKind::Node if selected_graph_item => matches!(
                    item.kind,
                    PropertyKind::Position
                        | PropertyKind::Position3d
                        | PropertyKind::NodeType
                        | PropertyKind::AtomicNumber
                        | PropertyKind::Charge
                        | PropertyKind::Isotope
                        | PropertyKind::Radical
                ),
                ObjectKind::Bond if selected_graph_item => matches!(
                    item.kind,
                    PropertyKind::BondBegin | PropertyKind::BondEnd | PropertyKind::BondOrder
                ),
                _ => false,
            };
        if !consumed {
            let impact = if matches!(
                item.kind,
                PropertyKind::UnknownXml(_) | PropertyKind::UnknownBinary(_)
            ) {
                SemanticImpact::Unknown
            } else {
                SemanticImpact::Document
            };
            losses.push(dropped(
                format!("{}.properties[{index}]", path(indices)),
                "unprojected_property",
                impact,
                "This source property is not stored in the editor.",
            ));
        }
    }
    for (index, child) in object.children.iter().enumerate() {
        indices.push(index);
        match child {
            Content::Object(child) => losses_for_tree(child, indices, page, fragment, losses),
            Content::Text(_) | Content::Comment(_) | Content::ProcessingInstruction { .. } => {
                losses.push(dropped(
                    path(indices),
                    "source_text",
                    SemanticImpact::Document,
                    "This source text or markup is not stored in the editor.",
                ))
            }
        }
        indices.pop();
    }
}

pub(crate) fn project(
    document: &Document,
    page_id: u32,
    fragment_id: u32,
) -> Result<Projection, InterchangeError> {
    document
        .validate()
        .map_err(|error| fail("invalid_document", error.to_string()))?;
    let (page_path, fragment_path) = selection(document, page_id, fragment_id)?;
    let root = document.root();
    let selected = at(root, &fragment_path);
    if has_opaque_property(selected)
        || selected.children.iter().any(|child| {
            matches!(child,
        Content::Object(child) if child.kind.is_opaque())
        })
    {
        return Err(fail(
            "unsupported_fragment",
            format!(
                "{} has unrecognized molecular attributes or child objects.",
                path(&fragment_path)
            ),
        ));
    }
    let mut losses = Vec::new();
    let mut atoms = Vec::new();
    let mut ids = HashMap::new();
    let mut memberships = Vec::new();
    for (index, child) in selected.children.iter().enumerate() {
        let Content::Object(node) = child else {
            continue;
        };
        if node.kind != ObjectKind::Node {
            continue;
        }
        let mut indices = fragment_path.clone();
        indices.push(index);
        let item = atom(node, &indices)?;
        if let Some(membership) = stereo::read_node(node, &path(&indices), &mut losses)? {
            memberships.push((atoms.len(), membership));
        }
        if let Some(id) = node.id {
            ids.insert(id, atoms.len());
        }
        atoms.push(item);
    }
    let mut bonds = Vec::new();
    let mut marks = Vec::new();
    for (index, child) in selected.children.iter().enumerate() {
        let Content::Object(item) = child else {
            continue;
        };
        if item.kind != ObjectKind::Bond {
            continue;
        }
        let mut indices = fragment_path.clone();
        indices.push(index);
        let (projected, mark) = bond(item, &indices, &ids, &mut losses)?;
        if let Some(mark) = mark {
            marks.push((bonds.len(), mark));
        }
        if projected.order == 2 {
            losses.push(Loss {
                consent: LossConsent::NotRequired,
                feature: "double_bond_stereo".into(),
                source_path: path(&indices),
                disposition: LossDisposition::Unknown,
                reason: "The editor does not interpret double-bond stereochemistry that another reader may derive from the drawing.".into(),
                semantic_impact: SemanticImpact::Stereo,
            });
        }
        bonds.push(projected);
    }
    losses_for_tree(
        root,
        &mut Vec::new(),
        &page_path,
        &fragment_path,
        &mut losses,
    );
    if !atoms.is_empty() {
        losses.push(Loss {
            consent: LossConsent::NotRequired,
            feature: "implicit_hydrogen_interpretation".into(),
            source_path: path(&fragment_path),
            disposition: LossDisposition::Unknown,
            reason: "The editor records inferred hydrogen states; its bounded valence inspection may differ from the source reader's implicit-hydrogen policy.".into(),
            semantic_impact: SemanticImpact::Chemistry,
        });
    }
    let with_xyz = atoms.iter().filter(|atom| atom.xyz.is_some()).count();
    if with_xyz > 0 && with_xyz < atoms.len() {
        losses.push(Loss {
            consent: LossConsent::NotRequired,
            feature: "coordinates_3d_partial".into(),
            source_path: path(&fragment_path),
            disposition: LossDisposition::Retained,
            reason: format!(
                "{with_xyz} of {} atoms have a stored 3D position in the file; the other atoms are imported without 3D coordinates.",
                atoms.len()
            ),
            semantic_impact: SemanticImpact::Geometry,
        });
    }
    let commands = import_commands(
        &atoms,
        &bonds,
        &marks,
        &memberships,
        &path(&fragment_path),
        &mut losses,
    )?;
    Ok(Projection {
        document: source(root, &[]),
        page: source(at(root, &page_path), &page_path),
        fragment: source(selected, &fragment_path),
        atoms,
        bonds,
        losses,
        commands,
    })
}

/// The transaction that creates the drawing: the atoms and bonds, the marks the file states,
/// the configurations those marks and positions derive (the same derivation as a MOL import),
/// the file's enhanced stereo groups and the stored 3D coordinates of the atoms that have them.
/// A group member that is not a derived tetrahedral center refuses the whole fragment, because
/// dropping it would change which centers the file says belong together.
fn import_commands(
    atoms: &[ProjectedAtom],
    bonds: &[ProjectedBond],
    marks: &[(usize, StereoMark)],
    memberships: &[(usize, stereo::Membership)],
    fragment_path: &str,
    losses: &mut Vec<Loss>,
) -> Result<Vec<Command>, InterchangeError> {
    let mut commands = graph_commands(atoms, bonds)?;
    for (bond, mark) in marks {
        commands.push(Command::SetBondMark {
            bond: BondRef::Created(atoms.len() + bond),
            mark: Some(*mark),
        });
    }
    let site = |site: Option<usize>| match site {
        Some(position) => atoms[position].source.path.clone(),
        None => fragment_path.to_owned(),
    };
    let tetrahedral = if marks.is_empty() {
        Some(std::collections::HashSet::new())
    } else {
        let (command, centers) =
            stereo_projection::derived_configurations_at(&commands, site, losses);
        commands.extend(command);
        centers
    };
    // Ordered by kind (absolute, and, or), then by number.
    let mut grouped: BTreeMap<(GroupKind, i32), Vec<usize>> = BTreeMap::new();
    for (atom, membership) in memberships {
        grouped
            .entry((membership.kind, membership.number))
            .or_default()
            .push(*atom);
    }
    let groups: Vec<GroupInput> = grouped
        .into_iter()
        .map(|((kind, number), atoms)| GroupInput {
            kind,
            number: match kind {
                GroupKind::Absolute => None,
                GroupKind::And | GroupKind::Or => Some(number),
            },
            atoms,
        })
        .collect();
    let view = empty_view()?;
    let group_commands = stereo_projection::group_commands(
        &groups,
        &view,
        tetrahedral.as_ref(),
        |k| atoms[groups[k].atoms[0]].source.path.clone(),
        losses,
    )
    .map_err(|fault| match fault {
        GroupFault::DrawingUnreadable => fail(
            "stereo_group_drawing_unreadable",
            "The drawn marks of this fragment could not be read into configurations, so its stereo groups cannot be mapped; nothing was imported.",
        ),
        GroupFault::MemberNotStereocenter { atom, .. } if marks.is_empty() => fail(
            "stereo_group_member_not_stereocenter",
            format!(
                "{} states an enhanced stereo group but the fragment draws no stereo marks, so no configuration can be derived for it; nothing was imported.",
                atoms[atom].source.path
            ),
        ),
        GroupFault::MemberNotStereocenter { atom, .. } => fail(
            "stereo_group_member_not_stereocenter",
            format!(
                "{} states an enhanced stereo group but its drawn marks give it no stored tetrahedral configuration; nothing was imported.",
                atoms[atom].source.path
            ),
        ),
        GroupFault::NoFreeNumber => fail("resource_limit", "No free group number is left."),
    })?;
    commands.extend(group_commands);
    // Atom commands come first, so `AtomRef::Created(i)` names atom `i`; this command is appended
    // last and leaves every other index unchanged.
    let stored = atoms
        .iter()
        .enumerate()
        .filter_map(|(i, atom)| atom.xyz.map(|xyz| (i, xyz)))
        .map(|(i, [x, y, z])| {
            Coordinate3d::new(x, y, z)
                .map(|xyz| (AtomRef::Created(i), Some(xyz)))
                .map_err(|_| {
                    fail(
                        "coordinates_3d_invalid",
                        format!(
                            "{} has a 3D coordinate beyond ±{MAX_COORDINATE_3D} Å.",
                            atoms[i].source.path
                        ),
                    )
                })
        })
        .collect::<Result<Vec<_>, InterchangeError>>()?;
    if !stored.is_empty() {
        let instance = view
            .scene
            .instances
            .first()
            .and_then(|instance| ObjectId::parse(&instance.id))
            .ok_or_else(|| {
                fail(
                    "invalid_document",
                    "The new drawing has no molecule placement.",
                )
            })?;
        commands.push(Command::SetAtomCoordinates3d {
            instance,
            atoms: stored,
        });
    }
    Ok(commands)
}

/// The view of a drawing with nothing in it: an interchange import always creates a new
/// drawing, so no group number or absolute group can collide.
fn empty_view() -> Result<DocumentView, InterchangeError> {
    let id = DocumentId::parse("interchange").expect("fixed identifier is valid");
    let drawing = Drawing::new(id, "interchange")
        .map_err(|cause| fail("invalid_document", cause.to_string()))?;
    Ok(DocumentResponse::new(&drawing, 0, None).document)
}

fn graph_commands(
    atoms: &[ProjectedAtom],
    bonds: &[ProjectedBond],
) -> Result<Vec<Command>, InterchangeError> {
    let mut commands = Vec::with_capacity(atoms.len() + bonds.len());
    for item in atoms {
        let element = Element::from_atomic_number(item.atomic_number)
            .ok_or_else(|| fail("unsupported_element", "Element is invalid."))?;
        let mut atom = Atom::new(AtomKind::Element(element));
        atom.charge = item.charge;
        atom.isotope = item.isotope;
        atom.radical = match item.radical {
            0 => Radical::None,
            1 => Radical::Singlet,
            2 => Radical::Doublet,
            3 => Radical::Triplet,
            _ => return Err(fail("unsupported_radical", "Radical is invalid.")),
        };
        let point = Point::new(item.position[0], item.position[1]).map_err(|_| {
            fail(
                "coordinate_out_of_range",
                "Position is outside the editor range.",
            )
        })?;
        commands.push(Command::AddAtom {
            atom,
            positions: NewAtomPositions::Single(point),
            bond_to: None,
        });
    }
    for item in bonds {
        let order = match item.order {
            1 => BondOrder::Single,
            2 => BondOrder::Double,
            4 => BondOrder::Triple,
            128 => BondOrder::Aromatic,
            _ => return Err(fail("unsupported_bond", "Bond order is invalid.")),
        };
        commands.push(Command::AddBond {
            begin: AtomRef::Created(item.begin),
            end: AtomRef::Created(item.end),
            order,
        });
    }
    Ok(commands)
}

impl Projection {
    /// The exact transaction that a preview or creation validates.
    pub(crate) fn commands(&self) -> &[Command] {
        &self.commands
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifree_domain::interchange::{Property, XmlName};

    fn object(
        kind: ObjectKind,
        id: Option<u32>,
        properties: Vec<Property>,
        children: Vec<Content>,
    ) -> Content {
        Content::Object(Object {
            kind,
            id,
            properties,
            children,
        })
    }
    fn item(kind: PropertyKind, value: PropertyValue) -> Property {
        Property { kind, value }
    }
    fn fixture(missing_position: bool, unknown_type: bool) -> Document {
        let mut carbon = vec![];
        if !missing_position {
            carbon.push(item(
                PropertyKind::Position,
                PropertyValue::Point { x: 1., y: 2. },
            ));
        }
        if unknown_type {
            carbon.push(item(
                PropertyKind::UnknownXml(XmlName {
                    namespace: None,
                    local: "NodeType".into(),
                }),
                PropertyValue::Text("FutureType".into()),
            ));
        }
        let oxygen = vec![
            item(
                PropertyKind::Position,
                PropertyValue::Point { x: 3., y: 4. },
            ),
            item(PropertyKind::AtomicNumber, PropertyValue::Integer(8)),
            item(PropertyKind::Charge, PropertyValue::Integer(-1)),
            item(PropertyKind::Isotope, PropertyValue::Integer(18)),
        ];
        let bond = vec![
            item(PropertyKind::BondBegin, PropertyValue::ObjectReference(3)),
            item(PropertyKind::BondEnd, PropertyValue::ObjectReference(4)),
            item(PropertyKind::BondOrder, PropertyValue::Integer(2)),
        ];
        let root = Object {
            kind: ObjectKind::Document,
            id: None,
            properties: vec![],
            children: vec![
                object(
                    ObjectKind::Page,
                    Some(1),
                    vec![],
                    vec![
                        object(
                            ObjectKind::Fragment,
                            Some(2),
                            vec![],
                            vec![
                                object(ObjectKind::Node, Some(3), carbon, vec![]),
                                object(ObjectKind::Node, Some(4), oxygen, vec![]),
                                object(ObjectKind::Bond, Some(5), bond, vec![]),
                            ],
                        ),
                        object(
                            ObjectKind::Text,
                            Some(6),
                            vec![],
                            vec![object(
                                ObjectKind::StyleRun,
                                None,
                                vec![],
                                vec![Content::Text("α & β".into())],
                            )],
                        ),
                    ],
                ),
                object(
                    ObjectKind::Page,
                    Some(7),
                    vec![],
                    vec![object(
                        ObjectKind::Fragment,
                        Some(8),
                        vec![],
                        vec![object(ObjectKind::Node, Some(9), vec![], vec![])],
                    )],
                ),
            ],
        };
        Document::new(root).unwrap()
    }

    #[test]
    fn selected_graph_is_mapped_and_only_unrepresented_features_are_lost() {
        let projection = project(&fixture(false, false), 1, 2).unwrap();
        assert_eq!(
            (
                projection.document.id,
                projection.page.id,
                projection.fragment.id
            ),
            (None, Some(1), Some(2))
        );
        assert_eq!(
            projection
                .atoms
                .iter()
                .map(|atom| (
                    atom.source.id,
                    atom.atomic_number,
                    atom.charge,
                    atom.isotope,
                    atom.position
                ))
                .collect::<Vec<_>>(),
            [
                (Some(3), 6, 0, None, [1., 2.]),
                (Some(4), 8, -1, Some(18), [3., 4.])
            ]
        );
        assert_eq!(
            (
                projection.bonds[0].source.id,
                projection.bonds[0].begin,
                projection.bonds[0].end,
                projection.bonds[0].order
            ),
            (Some(5), 0, 1, 2)
        );
        assert_eq!(
            projection
                .losses
                .iter()
                .map(|loss| loss.feature.as_str())
                .collect::<Vec<_>>(),
            [
                "double_bond_stereo",
                "styled_text",
                "unselected_page",
                "unselected_fragment",
                "implicit_hydrogen_interpretation"
            ]
        );
        assert_eq!(projection.commands().len(), 3);
    }

    #[test]
    fn missing_positions_and_unknown_node_types_are_refused() {
        assert_eq!(
            project(&fixture(true, false), 1, 2).unwrap_err().code,
            "missing_position"
        );
        assert_eq!(
            project(&fixture(false, true), 1, 2).unwrap_err().code,
            "unsupported_node"
        );
    }

    #[test]
    fn discarded_graphic_does_not_hide_binary_extensions() {
        let mut document = fixture(false, false);
        document
            .edit(|root| {
                let Content::Object(page) = &mut root.children[0] else {
                    unreachable!()
                };
                page.children.push(object(
                    ObjectKind::Graphic,
                    Some(10),
                    vec![
                        item(
                            PropertyKind::BoundingBox,
                            PropertyValue::Rectangle {
                                left: 0.,
                                top: 0.,
                                right: 1.,
                                bottom: 1.,
                            },
                        ),
                        item(
                            PropertyKind::UnknownBinary(0x7000),
                            PropertyValue::Bytes(vec![1, 2]),
                        ),
                    ],
                    vec![object(
                        ObjectKind::UnknownBinary(0x8fff),
                        Some(11),
                        vec![],
                        vec![],
                    )],
                ));
            })
            .unwrap();
        let projection = project(&document, 1, 2).unwrap();
        assert!(projection.losses.iter().any(|loss| {
            loss.feature == "graphic" && loss.semantic_impact == SemanticImpact::Rendering
        }));
        assert!(projection.losses.iter().any(|loss| {
            loss.feature == "unprojected_property"
                && loss.semantic_impact == SemanticImpact::Unknown
        }));
        assert!(projection.losses.iter().any(|loss| {
            loss.feature == "opaque_object" && loss.semantic_impact == SemanticImpact::Unknown
        }));
    }

    /// Three wedge fans (a carbon with F, Cl and Br, a wedge on the Cl bond from the carbon)
    /// whose carbons carry `extra[i]`, as a rich tree. The bond display is a text property, as
    /// CDXML gives it; the group tags are the binary ones.
    fn fans(extra: Vec<Vec<Property>>) -> Document {
        let xml = |name: &str, value: &str| {
            item(
                PropertyKind::UnknownXml(XmlName {
                    namespace: None,
                    local: name.into(),
                }),
                PropertyValue::Text(value.into()),
            )
        };
        let mut children = Vec::new();
        for (fan, carbon_extra) in extra.into_iter().enumerate() {
            let id = 10 * (fan as u32 + 1);
            let x = 200.0 * fan as f64;
            let at = |x, y| item(PropertyKind::Position, PropertyValue::Point { x, y });
            let mut carbon = vec![at(x + 100., 100.)];
            carbon.extend(carbon_extra);
            for (offset, props) in [
                (0, carbon),
                (
                    1,
                    vec![
                        at(x + 100., 70.),
                        item(PropertyKind::AtomicNumber, PropertyValue::Integer(9)),
                    ],
                ),
                (
                    2,
                    vec![
                        at(x + 126., 115.),
                        item(PropertyKind::AtomicNumber, PropertyValue::Integer(17)),
                    ],
                ),
                (
                    3,
                    vec![
                        at(x + 74., 115.),
                        item(PropertyKind::AtomicNumber, PropertyValue::Integer(35)),
                    ],
                ),
            ] {
                children.push(object(ObjectKind::Node, Some(id + offset), props, vec![]));
            }
            for (offset, display) in [(1, None), (2, Some("WedgeBegin")), (3, None)] {
                let mut props = vec![
                    item(PropertyKind::BondBegin, PropertyValue::ObjectReference(id)),
                    item(
                        PropertyKind::BondEnd,
                        PropertyValue::ObjectReference(id + offset),
                    ),
                ];
                props.extend(display.map(|value| xml("Display", value)));
                children.push(object(
                    ObjectKind::Bond,
                    Some(id + 100 + offset),
                    props,
                    vec![],
                ));
            }
        }
        let root = Object {
            kind: ObjectKind::Document,
            id: None,
            properties: vec![],
            children: vec![object(
                ObjectKind::Page,
                Some(1),
                vec![],
                vec![object(ObjectKind::Fragment, Some(2), vec![], children)],
            )],
        };
        Document::new(root).unwrap()
    }

    fn binary_group(kind: u8, number: [u8; 2]) -> Vec<Property> {
        vec![
            item(
                PropertyKind::UnknownBinary(0x0446),
                PropertyValue::Bytes(vec![kind]),
            ),
            item(
                PropertyKind::UnknownBinary(0x0447),
                PropertyValue::Bytes(number.to_vec()),
            ),
        ]
    }

    #[test]
    fn binary_group_numbers_reach_the_groups_unsigned_and_distinct() {
        // Or 2, Or 258 and Or 128: another reader folds 258 into 2 and reads 128 as -128.
        let document = fans(vec![
            binary_group(3, [0x02, 0x00]),
            binary_group(3, [0x02, 0x01]),
            binary_group(3, [0x80, 0x00]),
        ]);
        let projection = project(&document, 1, 2).unwrap();
        let commands = projection.commands();
        let mut numbers: Vec<_> = commands
            .iter()
            .filter_map(|command| match command {
                Command::CreateStereoGroup {
                    kind,
                    number,
                    atoms,
                } => Some((*kind, *number, atoms.len())),
                _ => None,
            })
            .collect();
        numbers.sort_by_key(|(_, number, _)| *number);
        assert_eq!(
            numbers,
            [
                (GroupKind::Or, Some(2), 1),
                (GroupKind::Or, Some(128), 1),
                (GroupKind::Or, Some(258), 1),
            ]
        );
    }

    #[test]
    fn marks_and_configurations_come_before_the_groups_in_one_transaction() {
        let document = fans(vec![binary_group(2, [0, 0])]);
        let projection = project(&document, 1, 2).unwrap();
        let commands = projection.commands();
        let position = |wanted: fn(&Command) -> bool| commands.iter().position(wanted).unwrap();
        let mark = position(|c| matches!(c, Command::SetBondMark { .. }));
        let configuration = position(|c| matches!(c, Command::SetConfigurationFromDrawing { .. }));
        let group = position(|c| matches!(c, Command::CreateStereoGroup { .. }));
        assert!(
            mark < configuration && configuration < group,
            "{commands:?}"
        );
    }
}
