//! Projection between a CTfile record and the editor's single graph and page.

use std::collections::{HashMap, HashSet};

use chemifree_domain::document::{
    Atom, AtomRef, BondOrder, BondRef, Command, Coordinate3d, Document, MAX_COORDINATE_3D,
    NewAtomPositions, ObjectId, Point,
};
use chemifree_domain::element::Element;
use chemifree_domain::states::{AtomKind, Radical};
use chemifree_domain::stereo::{BondEnd, StereoMark};
use chemifree_domain::stereo_group::GroupKind;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::contract::{
    AtomConfigurationDto, AtomKindView, BondEndDto, BondOrderDto, DocumentView, HydrogensDto,
    MarkDto, RadicalDto, SceneObjectView,
};
use crate::ctfile::{
    CtAtom, CtBond, CtBondStereo, CtCollection, CtCollectionKind, CtError, CtField, CtRadical,
    CtRecord, CtTab, written_coordinate,
};
use crate::stereo_projection::{self, GroupFault, GroupInput};
use crate::{Loss, LossConsent, LossDisposition, SemanticImpact};

/// V2000 coordinates are in angstroms; the editor's positions are points with y increasing down.
pub(crate) const POINTS_PER_ANGSTROM: f64 = 20.0;

fn projection_error(record: usize, code: &'static str, message: impl Into<String>) -> CtError {
    CtError {
        code,
        message: message.into(),
        record,
        line: None,
    }
}

fn loss(record: usize, path: &str, feature: &str, impact: SemanticImpact, reason: &str) -> Loss {
    Loss {
        consent: LossConsent::NotRequired,
        feature: feature.into(),
        source_path: format!("records[{record}]{path}"),
        disposition: LossDisposition::Dropped,
        reason: reason.into(),
        semantic_impact: impact,
    }
}

fn implicit_hydrogen_uncertainty(record: usize, tab: CtTab) -> Loss {
    let reason = match tab {
        CtTab::V2000 => {
            "Default V2000 hydrogen and valence fields do not establish the same implicit hydrogen count in every reader. Chemifree records an inferred state, and its separate bounded valence inspection may differ from the source or destination reader."
        }
        CtTab::V3000 => {
            "The V3000 file states no hydrogen count for its atoms. Chemifree records an inferred state, and its separate bounded valence inspection may differ from the source or destination reader."
        }
    };
    Loss {
        consent: LossConsent::NotRequired,
        feature: "default_hydrogen_interpretation".into(),
        source_path: format!("records[{record}].atoms"),
        disposition: LossDisposition::Unknown,
        reason: reason.into(),
        semantic_impact: SemanticImpact::Chemistry,
    }
}

/// The editor atom of a record atom: its element, charge, isotope and radical.
pub(crate) fn ct_atom(source: &CtAtom, index: usize) -> Result<Atom, CtError> {
    let element = Element::from_symbol(&source.element).ok_or_else(|| {
        projection_error(index, "unsupported_atom", "Invalid element from codec.")
    })?;
    let mut atom = Atom::new(AtomKind::Element(element));
    atom.charge = source.charge;
    atom.isotope = source.isotope;
    atom.radical = match source.radical {
        CtRadical::None => Radical::None,
        CtRadical::Singlet => Radical::Singlet,
        CtRadical::Doublet => Radical::Doublet,
        CtRadical::Triplet => Radical::Triplet,
    };
    Ok(atom)
}

/// The editor bond order of a record order: 1, 2, 3 and 4 are single, double, triple and aromatic.
#[must_use]
pub(crate) fn ct_bond_order(order: u8) -> Option<BondOrder> {
    match order {
        1 => Some(BondOrder::Single),
        2 => Some(BondOrder::Double),
        3 => Some(BondOrder::Triple),
        4 => Some(BondOrder::Aromatic),
        _ => None,
    }
}

/// Header line 2 of a 3D record: the dimensional code `3D` in columns 21-22 and no program text.
fn program_3d() -> String {
    format!("{:20}3D", "")
}

/// Whether header line 2 states the 3D dimensional code in columns 21-22.
fn is_3d_code(program: &str) -> bool {
    program.as_bytes().get(20..22) == Some(b"3D".as_slice())
}

/// Whether header line 2 is the 3D code with only blanks around it, the form `program_3d` writes.
/// Such a line holds no program text.
fn is_bare_3d_code(program: &str) -> bool {
    is_3d_code(program)
        && program
            .bytes()
            .enumerate()
            .all(|(i, byte)| (20..22).contains(&i) || byte == b' ')
}

/// Build domain edits for one record; document validation is performed by a candidate transaction.
/// With `positions`, atom `i` is placed at `positions[i]` in document points instead of its file
/// coordinates; `None` keeps the file coordinates.
pub(crate) fn import_commands(
    record: &CtRecord,
    index: usize,
    doc: &DocumentView,
    positions: Option<&[(f64, f64)]>,
    losses: &mut Vec<Loss>,
) -> Result<Vec<Command>, CtError> {
    if doc.scene.instances.len() != 1 {
        return Err(projection_error(
            index,
            "unsupported_scene",
            "Import requires exactly one molecule placement.",
        ));
    }
    debug_assert!(
        positions.is_none_or(|placed| placed.len() == record.atoms.len()),
        "one position per record atom"
    );
    // A chiral flag of 1 that no absolute collection backs is read but not interpreted; with a
    // STEABS collection the file states the same thing as a group, which is imported.
    let has_absolute = record
        .collections
        .iter()
        .any(|collection| collection.kind == CtCollectionKind::Absolute);
    if record.chiral && !has_absolute {
        losses.push(loss(
            index,
            ".counts.chiral",
            "chiral_flag",
            SemanticImpact::Stereo,
            "The chiral flag is read but not interpreted; the drawing has no chiral flag and states no absolute stereochemistry from it.",
        ));
    }
    if !record.title.is_empty() && record.title != doc.title {
        losses.push(loss(
            index,
            ".title",
            "source_title",
            SemanticImpact::Document,
            "Import appends to the current drawing and does not replace its title.",
        ));
    }
    // Header line 2 holding only the 3D code is the 3D flag read below, not program text.
    let program_text = !record.program.is_empty() && !is_bare_3d_code(&record.program);
    if program_text || !record.comment.is_empty() {
        losses.push(loss(
            index,
            ".header",
            "source_header",
            SemanticImpact::Document,
            "Program and comment lines are not stored by the editor.",
        ));
    }
    for (i, _) in record.fields.iter().enumerate() {
        losses.push(loss(
            index,
            &format!(".fields[{}]", i + 1),
            "sd_field",
            SemanticImpact::Document,
            "SD field values are returned in the preview but are not stored in the drawing.",
        ));
    }
    if !record.atoms.is_empty() {
        losses.push(implicit_hydrogen_uncertainty(index, record.ctab));
    }
    // A record that states 3D (header line 2, bytes 21-22) or has any nonzero z keeps every atom's
    // file coordinates as its stored 3D coordinate, in angstrom. The 2D positions are derived as
    // before.
    let keeps_3d = is_3d_code(&record.program) || record.atoms.iter().any(|atom| atom.z != 0.0);
    let mut commands = Vec::with_capacity(record.atoms.len() + record.bonds.len());
    for (i, source) in record.atoms.iter().enumerate() {
        let atom = ct_atom(source, index)?;
        let (x, y) = match positions {
            Some(placed) => placed[i],
            None => (
                source.x * POINTS_PER_ANGSTROM,
                -source.y * POINTS_PER_ANGSTROM,
            ),
        };
        let point = Point::new(x, y).map_err(|_| {
            projection_error(
                index,
                "coordinate_out_of_range",
                format!("Atom {} cannot be placed in the editor.", i + 1),
            )
        })?;
        commands.push(Command::AddAtom {
            atom,
            positions: NewAtomPositions::Single(point),
            bond_to: None,
        });
    }
    for bond in &record.bonds {
        if bond.begin >= record.atoms.len() || bond.end >= record.atoms.len() {
            return Err(projection_error(
                index,
                "invalid_bond",
                "Codec returned an invalid endpoint.",
            ));
        }
        let order = ct_bond_order(bond.order).ok_or_else(|| {
            projection_error(index, "unsupported_bond", "Unsupported codec bond order.")
        })?;
        commands.push(Command::AddBond {
            begin: AtomRef::Created(bond.begin),
            end: AtomRef::Created(bond.end),
            order,
        });
    }
    let first_bond = record.atoms.len();
    let mut marked = false;
    let mut tetrahedral = Some(HashSet::new());
    for (j, bond) in record.bonds.iter().enumerate() {
        let mark = match (bond.stereo, bond.order) {
            (CtBondStereo::None, _) => continue,
            (CtBondStereo::Wedge, 1) => StereoMark::Wedge {
                narrow: BondEnd::Begin,
            },
            (CtBondStereo::Hash, 1) => StereoMark::Hash {
                narrow: BondEnd::Begin,
            },
            (CtBondStereo::Either, 1) => StereoMark::Wavy,
            (CtBondStereo::Either, 2) => StereoMark::Crossed,
            _ => {
                return Err(projection_error(
                    index,
                    "unsupported_bond",
                    format!("Bond {} carries a mark its order cannot.", j + 1),
                ));
            }
        };
        marked = true;
        commands.push(Command::SetBondMark {
            bond: BondRef::Created(first_bond + j),
            mark: Some(mark),
        });
    }
    if marked {
        let (command, centers) = stereo_projection::derived_configurations(
            &commands,
            &format!("records[{index}]"),
            losses,
        );
        commands.extend(command);
        tetrahedral = centers;
    }
    commands.extend(group_commands(
        record,
        index,
        doc,
        tetrahedral.as_ref(),
        losses,
    )?);
    // Atom commands come first, so `AtomRef::Created(i)` names atom `i`; this command is appended
    // last and leaves every other index unchanged.
    if keeps_3d && !record.atoms.is_empty() {
        let instance = ObjectId::parse(&doc.scene.instances[0].id).ok_or_else(|| {
            projection_error(
                index,
                "unsupported_scene",
                "Import requires exactly one molecule placement.",
            )
        })?;
        let atoms = record
            .atoms
            .iter()
            .enumerate()
            .map(|(i, source)| {
                Coordinate3d::new(source.x, source.y, source.z)
                    .map(|xyz| (AtomRef::Created(i), Some(xyz)))
                    .map_err(|_| {
                        projection_error(
                            index,
                            "coordinates_3d_invalid",
                            format!(
                                "Atom {} has a 3D coordinate beyond ±{MAX_COORDINATE_3D} Å.",
                                i + 1
                            ),
                        )
                    })
            })
            .collect::<Result<Vec<_>, CtError>>()?;
        commands.push(Command::SetAtomCoordinates3d { instance, atoms });
    }
    Ok(commands)
}

/// The group members whose written depiction would not derive a tetrahedral configuration, on
/// the positions a MOL file holds (see [`stereo_projection::undrawn_group_members`]).
pub(crate) fn undrawn_group_members(document: &Document, view: &DocumentView) -> Vec<String> {
    stereo_projection::undrawn_group_members(document, view, written_point)
}

fn kind_of(kind: CtCollectionKind) -> GroupKind {
    match kind {
        CtCollectionKind::Absolute => GroupKind::Absolute,
        CtCollectionKind::And => GroupKind::And,
        CtCollectionKind::Or => GroupKind::Or,
    }
}

/// The commands that turn the record's collections into stereo groups, after the configurations
/// they refer to (the mapping itself is the format-neutral [`stereo_projection::group_commands`];
/// this words its refusals as V3000 reasons).
fn group_commands(
    record: &CtRecord,
    index: usize,
    doc: &DocumentView,
    tetrahedral: Option<&HashSet<usize>>,
    losses: &mut Vec<Loss>,
) -> Result<Vec<Command>, CtError> {
    let groups: Vec<GroupInput> = record
        .collections
        .iter()
        .map(|collection| GroupInput {
            kind: kind_of(collection.kind),
            number: collection.number,
            atoms: collection.atoms.clone(),
        })
        .collect();
    stereo_projection::group_commands(
        &groups,
        doc,
        tetrahedral,
        |k| format!("records[{index}].collections[{}]", k + 1),
        losses,
    )
    .map_err(|fault| match fault {
        GroupFault::DrawingUnreadable => projection_error(
            index,
            "v3000_collection_drawing_unreadable",
            "The drawn marks of this record could not be read into configurations, so its stereo collections cannot be mapped to groups; nothing was imported.",
        ),
        GroupFault::MemberNotStereocenter { group, atom } => projection_error(
            index,
            "v3000_collection_member_not_stereocenter",
            format!(
                "Collection {} lists atom {}, which has no stored tetrahedral configuration from the drawn marks; nothing was imported.",
                group + 1,
                atom + 1
            ),
        ),
        GroupFault::NoFreeNumber => {
            projection_error(index, "resource_limit", "No free group number is left.")
        }
    })
}

pub(crate) fn unselected_losses(records: &[CtRecord], selected: usize, losses: &mut Vec<Loss>) {
    for index in 1..=records.len() {
        if index != selected {
            losses.push(loss(
                index,
                "",
                "unselected_record",
                SemanticImpact::Document,
                "This record is returned by preview but not added to the drawing.",
            ));
        }
    }
}

/// The file format a drawing is written to, which words the losses of everything the drawing
/// holds beyond its chemistry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Target {
    V2000,
    V3000,
    Smiles,
}

impl Target {
    /// How a drawing-level loss names the format.
    fn format(self) -> &'static str {
        match self {
            Self::V2000 => "this V2000 profile",
            Self::V3000 => "this V3000 profile",
            Self::Smiles => "SMILES",
        }
    }

    /// The CTfile dialect, or `None` for SMILES.
    fn dialect(self) -> Option<&'static str> {
        match self {
            Self::V2000 => Some("V2000"),
            Self::V3000 => Some("V3000"),
            Self::Smiles => None,
        }
    }
}

fn drawing_loss(
    prefix: &str,
    path: &str,
    feature: &str,
    impact: SemanticImpact,
    reason: &str,
) -> Loss {
    Loss {
        consent: if feature == "caption" {
            LossConsent::Required
        } else {
            LossConsent::NotRequired
        },
        feature: feature.into(),
        source_path: format!("{prefix}{path}"),
        disposition: LossDisposition::Dropped,
        reason: reason.into(),
        semantic_impact: impact,
    }
}

/// What a written file does not keep of the drawing around the molecule: coordinates (when
/// the format has none), title, native IDs, placements, scene objects and references,
/// selection and drawing settings. Each is reported only when the drawing really holds it.
pub(crate) fn drawing_losses(
    doc: &DocumentView,
    prefix: &str,
    target: Target,
    losses: &mut Vec<Loss>,
) {
    let smiles = target == Target::Smiles;
    let format = target.format();
    let dialect = target.dialect().unwrap_or("");
    let mut push = |path: &str, feature: &str, impact, reason: &str| {
        losses.push(drawing_loss(prefix, path, feature, impact, reason));
    };
    if smiles && !doc.atoms.is_empty() {
        push(
            ".atoms",
            "coordinates",
            SemanticImpact::Geometry,
            "Atom positions are not written; SMILES has no coordinates.",
        );
    }
    if smiles
        && doc
            .scene
            .instances
            .iter()
            .flat_map(|instance| &instance.positions)
            .any(|position| position.xyz.is_some())
    {
        push(
            ".scene.instances",
            "coordinates_3d_not_written",
            SemanticImpact::Geometry,
            "Stored 3D atom coordinates are not written; SMILES has no coordinates.",
        );
    }
    if smiles && !doc.title.is_empty() && doc.title != crate::DEFAULT_TITLE {
        push(
            ".title",
            "title",
            SemanticImpact::Document,
            "The drawing's title is not written; a SMILES string has no title.",
        );
    }
    if smiles && doc.page_setup.is_some() {
        push(
            ".page_setup",
            "page_setup",
            SemanticImpact::Document,
            "The drawing's page setup is not written; a SMILES string has no pages.",
        );
    }
    if !doc.atoms.is_empty() || !doc.bonds.is_empty() {
        push(
            ".ids",
            "native_ids",
            SemanticImpact::Document,
            &if smiles {
                "Native atom and bond IDs are not written; the written atom order maps text positions to them.".to_owned()
            } else {
                format!(
                    "Native atom and bond IDs are mapped to file indices and are not embedded in {dialect}."
                )
            },
        );
    }
    if let Some(first) = doc.scene.instances.first() {
        push(
            &format!(".scene.instances[{}]", first.id),
            "placement_id",
            SemanticImpact::Document,
            &if smiles {
                "The placement and its ID are not written; SMILES has no placement.".to_owned()
            } else {
                format!("The placement ID is not embedded in {dialect}.")
            },
        );
    }
    if !doc.selection.atoms.is_empty()
        || !doc.selection.bonds.is_empty()
        || !doc.selection.objects.is_empty()
    {
        push(
            ".selection",
            "selection",
            SemanticImpact::Document,
            "The editor selection is not written.",
        );
    }
    for instance in doc.scene.instances.iter().skip(1) {
        push(
            &format!(".scene.instances[{}]", instance.id),
            "extra_placement",
            SemanticImpact::Geometry,
            if smiles {
                "This additional placement is not written; SMILES has no placement."
            } else {
                "Only the first placement is written."
            },
        );
    }
    for display in &doc.fragment_displays {
        push(
            &format!(
                ".fragment_displays[{}:{}]",
                display.instance, display.anchor
            ),
            "abbreviation_display",
            SemanticImpact::Rendering,
            "Display text is omitted; the complete underlying chemical graph is written without compact appearance. Text does not define chemistry.",
        );
    }
    for abbreviation in &doc.abbreviations {
        push(
            &format!(
                ".abbreviations[{}:{}]",
                abbreviation.instance, abbreviation.anchor
            ),
            "abbreviation_display",
            SemanticImpact::Rendering,
            "Display label text is omitted; the complete underlying ethyl chemical graph is written without compact appearance.",
        );
    }
    for object in &doc.scene.objects {
        match object {
            SceneObjectView::Caption { id, .. } => push(
                &format!(".scene.objects[{id}]"),
                "caption",
                SemanticImpact::Rendering,
                "Independent caption text, script, weight and style are not written by this export profile.",
            ),
            SceneObjectView::Group { id, .. }
            | SceneObjectView::Graphic { id, .. }
            | SceneObjectView::Image { id, .. }
            | SceneObjectView::Symbol { id, .. }
            | SceneObjectView::Orbital { id, .. }
            | SceneObjectView::Geometry { id, .. }
            | SceneObjectView::Measurement { id, .. } => push(
                &format!(".scene.objects[{id}]"),
                "scene_object",
                SemanticImpact::Rendering,
                &format!(
                    "Groups, graphics, embedded images, symbols, orbitals, geometry objects and measurements are not represented in {format}."
                ),
            ),
            SceneObjectView::Instance { .. } => {}
        }
    }
    if !doc.scene.references.is_empty() {
        push(
            ".scene.references",
            "scene_references",
            SemanticImpact::Document,
            "Scene references are not written.",
        );
    }
    push(
        ".settings",
        "drawing_settings",
        SemanticImpact::Rendering,
        &format!("Drawing styles and settings are not represented in {format}."),
    );
}

/// The stereo a SMILES string does not carry: marks and stated configurations are not written,
/// so the caller must accept that they are dropped. Each loss is reported only when the drawing
/// holds that kind, with its marks and records in ID order. Wavy and crossed marks and
/// `unknown` records count too: "unknown" is a statement a format that cannot carry it drops.
/// Every enhanced stereo group is reported too, singletons included: a target without group
/// support carries none of them.
pub(crate) fn stereo_losses(doc: &DocumentView) -> Vec<Loss> {
    let consent_loss = |feature: &str, source_path: String, reason: &str| Loss {
        consent: LossConsent::Required,
        feature: feature.into(),
        source_path,
        disposition: LossDisposition::Dropped,
        reason: reason.into(),
        semantic_impact: SemanticImpact::Stereo,
    };
    let mut losses = Vec::new();
    let marked: Vec<&str> = doc
        .bonds
        .iter()
        .filter(|bond| bond.mark.is_some())
        .map(|bond| bond.id.as_str())
        .collect();
    if !marked.is_empty() {
        losses.push(consent_loss(
            "stereo_marks",
            format!("bonds[{}]", marked.join(", ")),
            "SMILES stereo is not written; the drawn wedge, hash, wavy and crossed marks are not written.",
        ));
    }
    if !doc.stereo.atoms.is_empty() || !doc.stereo.bonds.is_empty() {
        let mut paths = Vec::new();
        if !doc.stereo.atoms.is_empty() {
            let atoms: Vec<&str> = doc.stereo.atoms.iter().map(|r| r.atom.as_str()).collect();
            paths.push(format!("atoms[{}]", atoms.join(", ")));
        }
        if !doc.stereo.bonds.is_empty() {
            let bonds: Vec<&str> = doc.stereo.bonds.iter().map(|r| r.bond.as_str()).collect();
            paths.push(format!("bonds[{}]", bonds.join(", ")));
        }
        losses.push(consent_loss(
            "stereo_configuration",
            paths.join(", "),
            "SMILES stereo is not written; the stated configurations are not written, so mirror images and cis/trans forms give the same text.",
        ));
    }
    if !doc.stereo.groups.is_empty() {
        let groups: Vec<&str> = doc.stereo.groups.iter().map(|g| g.id.as_str()).collect();
        losses.push(consent_loss(
            "stereo_group",
            format!("groups[{}]", groups.join(", ")),
            "This SMILES writer has no enhanced stereo groups; the absolute, and and or groups are not written, so a document that states which centers belong together reads as a single compound.",
        ));
    }
    losses
}

/// A position as a reader of the written file sees it: the export's mapping to angstroms, the
/// shared four-decimal rounding of the writers, and the import's mapping back to points.
fn written_point(point: Point) -> Point {
    let x = written_coordinate(point.x() / POINTS_PER_ANGSTROM);
    let y = written_coordinate(-point.y() / POINTS_PER_ANGSTROM);
    match (x, y) {
        (Some(x), Some(y)) => {
            Point::new(x * POINTS_PER_ANGSTROM, -y * POINTS_PER_ANGSTROM).unwrap_or(point)
        }
        _ => point,
    }
}

/// Whether the drawing needs V3000 to be written at all: more than 999 atoms or bonds, an
/// aromatic bond (V2000 has no type for it), or an enhanced stereo group (only V3000 can carry
/// one). What `ctab: "auto"` decides on.
pub(crate) fn needs_v3000(doc: &DocumentView) -> bool {
    !doc.stereo.groups.is_empty()
        || doc.atoms.len() > MAX_V2000_ITEMS
        || doc.bonds.len() > MAX_V2000_ITEMS
        || doc
            .bonds
            .iter()
            .any(|bond| bond.order == BondOrderDto::Aromatic)
}

const MAX_V2000_ITEMS: usize = 999;

/// The stereo a MOL or SDF file does not carry of the drawing, each reported only when the
/// drawing holds it, in ID order. Wedge, hash, wavy and crossed marks are written. A stored
/// configuration is carried only through the marks and the coordinates, so one the drawing does
/// not show (a derivation of the drawn marks that differs from it or that fails) needs consent,
/// as does every enhanced stereo group of a V2000 file, singletons included (V2000 has no
/// collections). For V3000 the groups are written, and the consent is for a stored center in no
/// group (see `v3000_group_losses`).
pub(crate) fn molfile_stereo_losses(
    document: &Document,
    view: &DocumentView,
    index: usize,
    target: Target,
) -> Vec<Loss> {
    let consent_loss = |feature: &str, source_path: String, reason: &str| Loss {
        consent: LossConsent::Required,
        feature: feature.into(),
        source_path: format!("records[{index}].{source_path}"),
        disposition: LossDisposition::Dropped,
        reason: reason.into(),
        semantic_impact: SemanticImpact::Stereo,
    };
    // The comparison reads the coordinates the file will hold, not the document's own.
    let (centers, double_bonds) = stereo_projection::stored_not_drawn(document, written_point);
    let mut losses = Vec::new();
    if !centers.is_empty() {
        losses.push(consent_loss(
            "stereo_configuration_not_drawn",
            format!("atoms[{}]", centers.join(", ")),
            "The stated configuration of this center is not what its drawn marks and positions show, and a MOL file states stereo only through the marks, so a reader gets another configuration or none.",
        ));
    }
    if !double_bonds.is_empty() {
        losses.push(consent_loss(
            "stereo_bond_configuration",
            format!("bonds[{}]", double_bonds.join(", ")),
            "The stated double-bond configuration is not shown by a crossed mark or by the coordinates, and a MOL file has no field for it, so a reader gets another arrangement or none.",
        ));
    }
    if target == Target::V3000 {
        losses.extend(v3000_group_losses(view, index));
        return losses;
    }
    if !view.stereo.groups.is_empty() {
        let groups: Vec<&str> = view.stereo.groups.iter().map(|g| g.id.as_str()).collect();
        losses.push(consent_loss(
            "stereo_group",
            format!("groups[{}]", groups.join(", ")),
            "V2000 has no stereo collections; the absolute, and and or groups are not written, so a document that states which centers belong together reads as a single compound.",
        ));
    }
    if view.holds_stereo() {
        losses.push(Loss {
            consent: LossConsent::NotRequired,
            feature: "chiral_flag".into(),
            source_path: format!("records[{index}].counts.chiral"),
            disposition: LossDisposition::Unknown,
            reason: "The chiral flag is written as 0 and no absolute stereochemistry is stated; how a reader treats the written marks with flag 0 is not established by the sources this profile follows.".into(),
            semantic_impact: SemanticImpact::Stereo,
        });
    }
    losses
}

/// What a V3000 file says about the groups and the stored centers of the drawing. The groups are
/// written as collections and the chiral flag is written as 1 exactly when there is an absolute
/// group, so neither is a loss. Two things are: the group identifiers are not in the file (a
/// reader numbers its own, informational), and a stored tetrahedral center in no group has no
/// enhanced-stereo statement in the file; this writer does not invent one (a deliberate product
/// choice, not a statement about how any other reader or writer treats such a center), so that
/// needs consent.
fn v3000_group_losses(view: &DocumentView, index: usize) -> Vec<Loss> {
    let mut losses = Vec::new();
    if !view.stereo.groups.is_empty() {
        let groups: Vec<&str> = view.stereo.groups.iter().map(|g| g.id.as_str()).collect();
        losses.push(Loss {
            consent: LossConsent::NotRequired,
            feature: "stereo_group_identity".into(),
            source_path: format!("records[{index}].groups[{}]", groups.join(", ")),
            disposition: LossDisposition::Dropped,
            reason: "The group identifiers are not stored in the file; a reader gives its groups its own, and the kind, number and members are written.".into(),
            semantic_impact: SemanticImpact::Stereo,
        });
    }
    let grouped: HashSet<&str> = view
        .stereo
        .groups
        .iter()
        .flat_map(|group| group.members.iter().map(String::as_str))
        .collect();
    let ungrouped: Vec<&str> = view
        .stereo
        .atoms
        .iter()
        .filter(|stored| {
            matches!(
                stored.configuration,
                AtomConfigurationDto::Tetrahedral { .. }
            )
        })
        .map(|stored| stored.atom.as_str())
        .filter(|atom| !grouped.contains(atom))
        .collect();
    if !ungrouped.is_empty() {
        losses.push(Loss {
            consent: LossConsent::Required,
            feature: "stereo_ungrouped_centers".into(),
            source_path: format!("records[{index}].atoms[{}]", ungrouped.join(", ")),
            disposition: LossDisposition::Unknown,
            reason: "These centers hold a stored configuration but are in no group, so the file states no enhanced stereochemistry for them. This writer does not add an absolute, and or or statement the drawing does not make; how a reader treats such a center is not established by the sources this profile follows.".into(),
            semantic_impact: SemanticImpact::Stereo,
        });
    }
    losses
}

/// Convert a drawing to the part representable by the chosen dialect; no document is changed.
///
/// Wedge, hash, wavy and crossed marks are written (a wedge or hash whose narrow end is the
/// bond's `end` is written with the endpoints swapped, the bond staying the same bond). What the
/// file cannot carry of the stereo is reported by [`molfile_stereo_losses`], which the caller
/// adds. V2000 has no type for an aromatic bond and a query is in neither dialect yet; each is
/// refused with the reason.
pub(crate) fn export_record(
    doc: &DocumentView,
    index: usize,
    fields: Vec<CtField>,
    target: Target,
    losses: &mut Vec<Loss>,
) -> Result<CtRecord, CtError> {
    let tab = if target == Target::V3000 {
        CtTab::V3000
    } else {
        CtTab::V2000
    };
    let dialect = target.dialect().unwrap_or("V2000");
    if !doc.atoms.is_empty() {
        losses.push(implicit_hydrogen_uncertainty(index, tab));
    }
    // The first placement's atoms are written. Stored 3D coordinates are written only when every
    // atom has one; otherwise the record keeps its 2D coordinates and reports the partial count.
    let xyz: Option<Vec<_>> = doc
        .atoms
        .iter()
        .map(|atom| atom.xyz)
        .collect::<Option<Vec<_>>>()
        .filter(|all| !all.is_empty());
    if xyz.is_some() {
        losses.push(loss(
            index,
            ".atoms",
            "coordinates_2d_not_written",
            SemanticImpact::Geometry,
            "The file carries the stored 3D coordinates; the editor's 2D layout is not written, so a reader derives its own 2D drawing from the 3D coordinates.",
        ));
    } else {
        let with_xyz = doc.atoms.iter().filter(|atom| atom.xyz.is_some()).count();
        if with_xyz > 0 {
            losses.push(loss(
                index,
                ".atoms",
                "coordinates_3d_partial",
                SemanticImpact::Geometry,
                &format!(
                    "{with_xyz} of {} atoms have stored 3D coordinates; the record is written with 2D coordinates and no 3D coordinate is written.",
                    doc.atoms.len()
                ),
            ));
        }
    }
    // One stored coordinate per atom when the record is 3D, none otherwise.
    let mut stored = xyz.iter().flatten();
    let mut atoms = Vec::with_capacity(doc.atoms.len());
    let mut ids = HashMap::new();
    for (i, atom) in doc.atoms.iter().enumerate() {
        if atom.kind != AtomKindView::Element {
            return Err(projection_error(
                index,
                "unsupported_atom",
                format!("Atom {} is a query, not an element.", atom.id),
            ));
        }
        if !matches!(atom.hydrogens, HydrogensDto::Inferred {}) {
            losses.push(loss(
                index,
                &format!(".atoms[{}].hydrogens", atom.id),
                "hydrogen_state",
                SemanticImpact::Chemistry,
                &format!("The stored hydrogen state is not represented in this {dialect} profile."),
            ));
        }
        if !atom.attachment_points.is_empty() {
            losses.push(loss(
                index,
                &format!(".atoms[{}].attachment_points", atom.id),
                "attachment_points",
                SemanticImpact::Chemistry,
                "Attachment points are outside this profile.",
            ));
        }
        let radical = match atom.radical {
            RadicalDto::None => CtRadical::None,
            RadicalDto::Singlet => CtRadical::Singlet,
            RadicalDto::Doublet => CtRadical::Doublet,
            RadicalDto::Triplet => CtRadical::Triplet,
            RadicalDto::Unknown => {
                return Err(projection_error(
                    index,
                    "unsupported_radical",
                    format!("Atom {} has an unknown radical state.", atom.id),
                ));
            }
        };
        ids.insert(atom.id.as_str(), i);
        let (x, y, z) = match stored.next() {
            Some(xyz) => (xyz.x, xyz.y, xyz.z),
            None => (
                atom.position.x / POINTS_PER_ANGSTROM,
                -atom.position.y / POINTS_PER_ANGSTROM,
                0.0,
            ),
        };
        atoms.push(CtAtom {
            element: atom.element.clone(),
            x,
            y,
            z,
            charge: atom.charge,
            isotope: atom.isotope,
            radical,
        });
    }
    let mut bonds = Vec::with_capacity(doc.bonds.len());
    for bond in &doc.bonds {
        let order = match bond.order {
            BondOrderDto::Single => 1,
            BondOrderDto::Double => 2,
            BondOrderDto::Triple => 3,
            BondOrderDto::Aromatic if tab == CtTab::V3000 => 4,
            BondOrderDto::Aromatic => {
                return Err(projection_error(
                    index,
                    "unsupported_bond",
                    format!(
                        "Bond {} is aromatic, which V2000 cannot carry; write V3000 (ctab v3000 or auto).",
                        bond.id
                    ),
                ));
            }
            _ => {
                return Err(projection_error(
                    index,
                    "unsupported_bond",
                    format!(
                        "Bond {} is not single, double, triple or aromatic.",
                        bond.id
                    ),
                ));
            }
        };
        let (begin, end) = (bond.begin.as_str(), bond.end.as_str());
        let (stereo, swap) = match &bond.mark {
            None => (CtBondStereo::None, false),
            Some(MarkDto::Wedge { narrow }) => (CtBondStereo::Wedge, *narrow == BondEndDto::End),
            Some(MarkDto::Hash { narrow }) => (CtBondStereo::Hash, *narrow == BondEndDto::End),
            Some(MarkDto::Wavy {} | MarkDto::Crossed {}) => (CtBondStereo::Either, false),
        };
        let (begin, end) = if swap { (end, begin) } else { (begin, end) };
        let begin = *ids.get(begin).ok_or_else(|| {
            projection_error(index, "invalid_bond", "Bond references a missing atom.")
        })?;
        let end = *ids.get(end).ok_or_else(|| {
            projection_error(index, "invalid_bond", "Bond references a missing atom.")
        })?;
        bonds.push(CtBond {
            begin,
            end,
            order,
            stereo,
        });
    }
    let collections = if tab == CtTab::V3000 {
        export_collections(doc, &ids, index)?
    } else {
        Vec::new()
    };
    let chiral = collections
        .iter()
        .any(|collection| collection.kind == CtCollectionKind::Absolute);
    drawing_losses(doc, &format!("records[{index}]"), target, losses);
    Ok(CtRecord {
        title: doc.title.clone(),
        // Header line 2 carries the dimension code in columns 21-22 when the coordinates are 3D.
        program: if xyz.is_some() {
            program_3d()
        } else {
            String::new()
        },
        comment: String::new(),
        atoms,
        bonds,
        fields,
        ctab: tab,
        chiral,
        collections,
    })
}

/// The drawing's groups as V3000 collections: the absolute group, then the `and` groups, then
/// the `or` groups, each kind by interpreted number (an omitted number is `0`), the members as
/// file atom positions. The numbers go out as the document states them, so the domain's
/// uniqueness per kind keeps two collections from sharing a name.
fn export_collections(
    doc: &DocumentView,
    ids: &HashMap<&str, usize>,
    index: usize,
) -> Result<Vec<CtCollection>, CtError> {
    let groups = stereo_projection::listed_groups(doc, ids)
        .ok_or_else(|| projection_error(index, "invalid_bond", "A group member is not an atom."))?;
    Ok(groups
        .into_iter()
        .map(|group| CtCollection {
            kind: match group.kind {
                GroupKind::Absolute => CtCollectionKind::Absolute,
                GroupKind::And => CtCollectionKind::And,
                GroupKind::Or => CtCollectionKind::Or,
            },
            number: group.number,
            atoms: group.atoms,
        })
        .collect())
}

/// A hasher that serde writes into directly, so a large request is hashed without being
/// copied into an intermediate buffer.
struct HashWriter(Sha256);

impl std::io::Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Stable binding of the complete prospective editor document, source record and losses.
pub(crate) fn digest<T: Serialize>(value: &T) -> String {
    let mut writer = HashWriter(Sha256::new());
    serde_json::to_writer(&mut writer, value)
        .expect("validated projection contains serializable finite values");
    format!("{:x}", writer.0.finalize())
}

#[cfg(test)]
mod tests {

    #[test]
    fn every_v3000_reason_the_projection_names_has_a_family() {
        let source = include_str!("ct_projection.rs");
        let mut found = 0;
        for part in source.split('"') {
            if part.starts_with("v3000_")
                && part != "v3000_"
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit())
            {
                found += 1;
                assert!(
                    crate::ctfile::ct_reason_family(part).is_some(),
                    "{part} has no diagnostic family"
                );
            }
        }
        assert!(found >= 1, "the scan found no V3000 reason");
    }
}
