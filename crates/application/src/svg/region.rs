//! The region of a drawing export (P40 S5): the rectangle that an SVG, PNG or PDF export draws for
//! one page cell or for a selection, and the units whose ink crosses it. Units and their ink are
//! those of `pages.rs` (P40 S2), measured on the layout the SVG export draws. Nothing is drawn
//! here.

use std::collections::{BTreeMap, BTreeSet};

use super::pages::{grid_cell, joined_ink, lies_within, overlap_area, units};
use super::{DrawingLayout, PageRect, PageUnit, ViewBox, ceil_hundredth, floor_hundredth};
use crate::{DocumentView, SceneObjectView};

/// A page or selection region as an export asks for it. Ids are compared as text with the view's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RegionRequest<'a> {
    /// The page cell at this row-major index, counted from 0.
    Page(u64),
    /// The whole units touched by these scene objects, atoms and bonds.
    Selection {
        objects: &'a [String],
        atoms: &'a [String],
        bonds: &'a [String],
    },
}

/// The region an export draws, and the units whose ink crosses its edge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrawnRegion {
    /// The rectangle drawn: the root viewBox of the SVG, the PNG's view box, the PDF's one page.
    pub(crate) view_box: ViewBox,
    /// The row-major index of the cell of a page region; `None` for a selection region.
    pub(crate) cell: Option<usize>,
    /// The units whose ink overlaps the region but is not inside it, in the order `units` lists
    /// them.
    pub(crate) crossing: Vec<PageUnit>,
}

/// Why a region cannot be drawn. An export reports each refusal as a diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RegionRefusal {
    /// The document has no page setup, so it has no page cell to draw.
    PageSetupMissing,
    /// The request names `index`, but the page grid has only `cells` cells.
    PageIndexOutOfRange { index: u64, cells: usize },
    /// What the selection names that the view lacks, such as `atom a9`.
    SelectionUnknown(String),
    /// The selection resolves to no ink.
    Empty,
}

/// The region that `request` names in `view`, with the units that cross its edge, drawn from
/// `layout`, the layout the SVG export draws. Nothing is drawn here. A refusal says why the region
/// cannot be drawn.
pub(crate) fn drawn_region(
    view: &DocumentView,
    layout: &DrawingLayout,
    request: &RegionRequest<'_>,
) -> Result<DrawnRegion, RegionRefusal> {
    match *request {
        RegionRequest::Page(index) => page_region(view, layout, index),
        RegionRequest::Selection {
            objects,
            atoms,
            bonds,
        } => selection_region(view, layout, objects, atoms, bonds),
    }
}

/// The region of page cell `index`: the cell's rectangle `rect_pt`, which is not rounded. A unit
/// crosses it when its ink overlaps the rectangle but is not inside the cell's printable rectangle.
fn page_region(
    view: &DocumentView,
    layout: &DrawingLayout,
    index: u64,
) -> Result<DrawnRegion, RegionRefusal> {
    // An index beyond `usize` is outside every grid; `usize::MAX` is, as a grid holds at most
    // u16::MAX squared cells.
    let at = usize::try_from(index).unwrap_or(usize::MAX);
    let Some((cells, cell)) = grid_cell(view, at) else {
        return Err(RegionRefusal::PageSetupMissing);
    };
    let Some(cell) = cell else {
        return Err(RegionRefusal::PageIndexOutOfRange { index, cells });
    };
    let rect = &cell.rect_pt;
    let crossing: Vec<PageUnit> = units(view, layout)
        .into_iter()
        .filter_map(|(unit, ink)| {
            let ink = ink?;
            (overlap_area(ink, rect) > 0.0 && !lies_within(ink, &cell.printable_rect_pt))
                .then_some(unit)
        })
        .collect();
    Ok(DrawnRegion {
        view_box: ViewBox {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        },
        cell: Some(cell.index),
        crossing,
    })
}

/// The region of a selection: the box of the ink of every whole unit the selection touches,
/// rounded outward to the hundredth as `view_box_of` rounds a drawing, with no margin. A unit
/// crosses it when its ink overlaps the region but is not inside it.
fn selection_region(
    view: &DocumentView,
    layout: &DrawingLayout,
    objects: &[String],
    atoms: &[String],
    bonds: &[String],
) -> Result<DrawnRegion, RegionRefusal> {
    let parents: BTreeMap<&str, Option<&str>> = view
        .scene
        .objects
        .iter()
        .map(|object| match object {
            SceneObjectView::Caption { id, parent, .. }
            | SceneObjectView::Group { id, parent, .. }
            | SceneObjectView::Image { id, parent, .. }
            | SceneObjectView::Graphic { id, parent, .. }
            | SceneObjectView::Symbol { id, parent, .. }
            | SceneObjectView::Orbital { id, parent, .. }
            | SceneObjectView::Instance { id, parent, .. }
            | SceneObjectView::Geometry { id, parent, .. }
            | SceneObjectView::Measurement { id, parent, .. } => (id.as_str(), parent.as_deref()),
        })
        .collect();
    let atom_ids: BTreeSet<&str> = view.atoms.iter().map(|atom| atom.id.as_str()).collect();
    let bond_ends: BTreeMap<&str, (&str, &str)> = view
        .bonds
        .iter()
        .map(|bond| (bond.id.as_str(), (bond.begin.as_str(), bond.end.as_str())))
        .collect();

    // Unknown ids are refused in the order the domain checks them: objects, atoms, then bonds.
    if let Some(id) = objects.iter().find(|id| !parents.contains_key(id.as_str())) {
        return Err(RegionRefusal::SelectionUnknown(format!(
            "scene object {id}"
        )));
    }
    if let Some(id) = atoms.iter().find(|id| !atom_ids.contains(id.as_str())) {
        return Err(RegionRefusal::SelectionUnknown(format!("atom {id}")));
    }
    // A selected bond selects the atoms it joins, as `selection_scope` does.
    let mut touched: BTreeSet<&str> = atoms.iter().map(String::as_str).collect();
    for bond in bonds {
        let Some(&(begin, end)) = bond_ends.get(bond.as_str()) else {
            return Err(RegionRefusal::SelectionUnknown(format!("bond {bond}")));
        };
        touched.extend([begin, end]);
    }

    // A selected object selects its outermost unit. A touched atom selects the component it
    // belongs to in each root instance, and for an instance inside a group, the group's unit.
    let mut whole: BTreeSet<&str> = objects
        .iter()
        .map(|object| outermost(&parents, object.as_str()))
        .collect();
    if !touched.is_empty() {
        for object in &view.scene.objects {
            if let SceneObjectView::Instance { id, .. } = object {
                let root = outermost(&parents, id.as_str());
                if root != id.as_str() {
                    whole.insert(root);
                }
            }
        }
    }
    let listed = units(view, layout);
    let chosen: Vec<bool> = listed
        .iter()
        .map(|(unit, _)| match unit {
            PageUnit::Object { object } => whole.contains(object.as_str()),
            PageUnit::Instance {
                instance,
                atoms: component,
            } => {
                whole.contains(instance.as_str())
                    || component.iter().any(|atom| touched.contains(atom.as_str()))
            }
        })
        .collect();

    let Some((left, top, right, bottom)) = joined_ink(
        listed
            .iter()
            .zip(&chosen)
            .filter(|(_, picked)| **picked)
            .map(|((_, ink), _)| *ink),
    ) else {
        return Err(RegionRefusal::Empty);
    };
    let x = floor_hundredth(left);
    let y = floor_hundredth(top);
    let view_box = ViewBox {
        x,
        y,
        width: ceil_hundredth(right) - x,
        height: ceil_hundredth(bottom) - y,
    };
    let rect = PageRect {
        x,
        y,
        width: view_box.width,
        height: view_box.height,
    };
    // A chosen unit lies inside the region by construction, so only the other units are tested.
    // That keeps a float rounding at the edge of the region from listing a chosen unit as crossing.
    let mut crossing = Vec::new();
    for ((unit, ink), picked) in listed.into_iter().zip(chosen) {
        // A unit without ink cannot overlap the region.
        let Some(ink) = ink else {
            continue;
        };
        if !picked && overlap_area(ink, &rect) > 0.0 && !lies_within(ink, &rect) {
            crossing.push(unit);
        }
    }
    Ok(DrawnRegion {
        view_box,
        cell: None,
        crossing,
    })
}

/// The outermost ancestor of `id` in `parents`, which is `id` itself when it has no parent or is
/// not listed. A parent chain is acyclic in a valid document; the bound on the steps stops a
/// corrupt one.
fn outermost<'a>(parents: &BTreeMap<&'a str, Option<&'a str>>, id: &'a str) -> &'a str {
    let mut current = id;
    for _ in 0..parents.len() {
        let Some(&Some(parent)) = parents.get(current) else {
            break;
        };
        current = parent;
    }
    current
}
