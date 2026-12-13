//! The page cells of `render.scene` (P40 S2): which units of the drawing lie on which cell of the
//! page grid. Nothing is drawn here. A unit's ink is the box `DrawingLayout` gives it, the layout
//! the SVG export draws, and never the stored geometry.
//!
//! A unit is either one connected component of an instance, which is the instance's id with that
//! component's atoms, or one outermost scene object that is a graphic, image, caption, group,
//! symbol, orbital, geometry or measurement object. A geometry object's ink is that of its marks
//! (P37 S2a2); one the layout draws no marks for is not a unit. A measurement's ink is its
//! connector and label box (P37 S3b); one with no computable 2D point is not a unit.
//! A group is one unit whose ink is the union of its descendants, and an instance inside a group
//! belongs to that unit only. A unit belongs to the cell whose rectangle its ink overlaps most,
//! with a tie going to the lowest row-major index. It is `crossing` when its ink is not inside
//! that cell's printable rectangle, and `off_grid` when no cell overlaps it.
//!
//! `page_delta` gives the translation from one cell to another, which the page edits use.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use chemifree_domain::document::AtomId;
use serde::Serialize;

use super::scene;
use super::{DrawingLayout, InstanceLayout, ObjectLayout, atom_ink, bond_reach};
use crate::{DocumentView, SceneObjectView};

/// A rectangle in pt; `x`, `y` is its top-left corner.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PageRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A unit a page cell can hold.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum PageUnit {
    /// A scene object that is a graphic, image, caption, group, symbol, orbital, geometry or
    /// measurement object, by its id.
    Object { object: String },
    /// One connected component of an instance: the instance's id and the component's atoms in
    /// ascending serial order.
    Instance {
        instance: String,
        atoms: Vec<String>,
    },
}

/// One cell of the page grid. `members` are the units whose ink lies inside the printable
/// rectangle, and `crossing` the units that overlap this cell most without lying inside it. The
/// two lists are disjoint.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PageCell {
    /// The row-major index of the cell: `row * columns + column`.
    pub index: usize,
    pub column: u16,
    pub row: u16,
    pub rect_pt: PageRect,
    /// The cell minus its margins.
    pub printable_rect_pt: PageRect,
    pub members: Vec<PageUnit>,
    pub crossing: Vec<PageUnit>,
}

/// The page cells of a document, and the units that no cell overlaps.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScenePages {
    pub cells: Vec<PageCell>,
    pub off_grid: Vec<PageUnit>,
}

/// An ink box `(left, top, right, bottom)` in pt.
pub(super) type Ink = (f64, f64, f64, f64);

/// The page grid of a view: `columns` by `rows` cells of `width` by `height` pt from the origin
/// `(x, y)`, each cell's printable rectangle being the cell minus its margins.
struct Grid {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    top: f64,
    right: f64,
    bottom: f64,
    left: f64,
    columns: u16,
    rows: u16,
}

/// The number of page cells of `view` and its cell at row-major `index` (`None` when `index` is
/// outside the grid), without placing any unit; `None` when the document has no page setup.
pub(super) fn grid_cell(view: &DocumentView, index: usize) -> Option<(usize, Option<PageCell>)> {
    let grid = Grid::of(view)?;
    Some((grid.cell_count(), grid.cell(index)))
}

impl Grid {
    /// The grid of `view`, or `None` when the document has no page setup.
    fn of(view: &DocumentView) -> Option<Self> {
        let setup = view.page_setup.as_ref()?;
        Some(Self {
            x: setup.origin_pt.x,
            y: setup.origin_pt.y,
            width: setup.size_pt.width,
            height: setup.size_pt.height,
            top: setup.margins_pt.top,
            right: setup.margins_pt.right,
            bottom: setup.margins_pt.bottom,
            left: setup.margins_pt.left,
            columns: setup.columns,
            rows: setup.rows,
        })
    }

    fn cell_count(&self) -> usize {
        usize::from(self.columns) * usize::from(self.rows)
    }

    /// The cell at row-major `index`, with no units yet, or `None` when `index` is outside the
    /// grid.
    fn cell(&self, index: usize) -> Option<PageCell> {
        if index >= self.cell_count() {
            return None;
        }
        let columns = usize::from(self.columns);
        let column = u16::try_from(index % columns).ok()?;
        let row = u16::try_from(index / columns).ok()?;
        let rect_pt = PageRect {
            x: self.x + f64::from(column) * self.width,
            y: self.y + f64::from(row) * self.height,
            width: self.width,
            height: self.height,
        };
        let printable_rect_pt = PageRect {
            x: rect_pt.x + self.left,
            y: rect_pt.y + self.top,
            width: self.width - self.left - self.right,
            height: self.height - self.top - self.bottom,
        };
        Some(PageCell {
            index,
            column,
            row,
            rect_pt,
            printable_rect_pt,
            members: Vec::new(),
            crossing: Vec::new(),
        })
    }
}

/// The translation that carries cell `from` onto cell `to`: the difference of their origins, in
/// pt. It is `None` when the view has no page setup or an index is outside the grid. The page
/// edits and their replies both call this, so a command and the delta a reply reports agree.
pub(crate) fn page_delta(view: &DocumentView, from: usize, to: usize) -> Option<(f64, f64)> {
    let grid = Grid::of(view)?;
    let source = grid.cell(from)?.rect_pt;
    let target = grid.cell(to)?.rect_pt;
    Some((target.x - source.x, target.y - source.y))
}

/// The cells of `view`'s page grid with the units of `layout` placed on them, or `None` when the
/// document has no page setup. Each unit is listed once: in `members` or `crossing` of the cell it
/// belongs to, or in `off_grid`.
pub(crate) fn page_units(view: &DocumentView, layout: &DrawingLayout) -> Option<ScenePages> {
    let grid = Grid::of(view)?;
    let mut cells: Vec<PageCell> = (0..grid.cell_count())
        .filter_map(|index| grid.cell(index))
        .collect();
    let mut off_grid = Vec::new();
    for (unit, ink) in units(view, layout) {
        let Some(ink) = ink else {
            off_grid.push(unit);
            continue;
        };
        let Some(index) = most_overlapped(&cells, ink) else {
            off_grid.push(unit);
            continue;
        };
        let cell = &mut cells[index];
        if lies_within(ink, &cell.printable_rect_pt) {
            cell.members.push(unit);
        } else {
            cell.crossing.push(unit);
        }
    }
    Some(ScenePages { cells, off_grid })
}

/// Every unit of `view` with its ink, in the order of `scene.roots`. A root instance gives one unit
/// per connected component of the graph. Any other root gives one unit, whose ink is the ink of the
/// object and of everything under it, and `None` when the layout draws none. A geometry object
/// with no marks and a measurement with no computable 2D point (P37 S3b) give no unit at all.
pub(super) fn units(view: &DocumentView, layout: &DrawingLayout) -> Vec<(PageUnit, Option<Ink>)> {
    let lookup = Lookup::new(view, layout);
    let graph_components = components(view);
    let mut listed = Vec::new();
    for root in &view.scene.roots {
        match lookup.objects.get(root.as_str()) {
            Some(SceneObjectView::Instance { id, .. }) => {
                let drawn = lookup.instances.get(id.as_str()).copied();
                for component in &graph_components {
                    let ink = drawn.and_then(|instance| {
                        joined_ink(
                            component
                                .iter()
                                .map(|atom| atom_ink(instance, &atom.to_string(), lookup.reach)),
                        )
                    });
                    let unit = PageUnit::Instance {
                        instance: id.clone(),
                        atoms: component.iter().map(ToString::to_string).collect(),
                    };
                    listed.push((unit, ink));
                }
            }
            Some(
                SceneObjectView::Geometry { id, .. } | SceneObjectView::Measurement { id, .. },
            ) if !lookup.painted.contains_key(id.as_str()) => {
                // A geometry object without marks (P37 S2a2), or a measurement with no computable
                // 2D point (P37 S3b), draws nothing, so it is no unit: never `off_grid`, no
                // `pdf_off_grid` loss.
            }
            _ => {
                let unit = PageUnit::Object {
                    object: root.clone(),
                };
                listed.push((unit, lookup.subtree_ink(root)));
            }
        }
    }
    listed
}

/// The connected components of the whole graph, each as its atoms in ascending serial order, and
/// ordered by their smallest atom. Every atom of the graph is in one component, including the
/// terminal of a drawn Et display, which is hidden but still part of its molecule. An id that does
/// not parse as an atom id is left out.
fn components(view: &DocumentView) -> Vec<Vec<AtomId>> {
    let atoms: BTreeSet<AtomId> = view
        .atoms
        .iter()
        .filter_map(|atom| AtomId::parse(&atom.id))
        .collect();
    let mut neighbours: BTreeMap<AtomId, Vec<AtomId>> = BTreeMap::new();
    for bond in &view.bonds {
        if let (Some(begin), Some(end)) = (AtomId::parse(&bond.begin), AtomId::parse(&bond.end)) {
            neighbours.entry(begin).or_default().push(end);
            neighbours.entry(end).or_default().push(begin);
        }
    }
    let mut seen: BTreeSet<AtomId> = BTreeSet::new();
    let mut found = Vec::new();
    // Starting each search at the smallest unseen atom makes that atom the smallest of its
    // component, so the components come out ordered by their smallest atom.
    for &start in &atoms {
        if !seen.insert(start) {
            continue;
        }
        let mut component = Vec::new();
        let mut queue = VecDeque::from([start]);
        while let Some(atom) = queue.pop_front() {
            component.push(atom);
            for &next in neighbours.get(&atom).into_iter().flatten() {
                if atoms.contains(&next) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        component.sort();
        found.push(component);
    }
    found
}

/// The lookups that `units` needs: each scene object by id, each laid-out object by id, each
/// instance's layout by id, and the reach of a bond's ink.
struct Lookup<'a> {
    objects: BTreeMap<&'a str, &'a SceneObjectView>,
    painted: BTreeMap<&'a str, &'a ObjectLayout>,
    instances: BTreeMap<&'a str, &'a InstanceLayout>,
    reach: f64,
}

impl<'a> Lookup<'a> {
    fn new(view: &'a DocumentView, layout: &'a DrawingLayout) -> Self {
        Self {
            objects: view
                .scene
                .objects
                .iter()
                .map(|object| (object_id(object), object))
                .collect(),
            painted: layout
                .objects
                .iter()
                .map(|object| (layout_id(object), object))
                .collect(),
            instances: layout
                .instances
                .iter()
                .map(|instance| (instance.instance.as_str(), instance))
                .collect(),
            reach: bond_reach(view),
        }
    }

    /// The ink of the object `id` and of everything under it. A group's ink is the union of its
    /// children's. An instance's is the union of the atoms it draws. A graphic's, image's,
    /// caption's, symbol's, orbital's or geometry object's is the ink the layout gives it, which
    /// is `None` when the layout draws none. A geometry object's is its marks' ink, `None` when it
    /// has no entry (P37 S2a2); `units` leaves such an object out. A measurement's is its connector
    /// and label box ink, `None` when it has no entry (P37 S3b); `units` leaves such a measurement
    /// out too.
    fn subtree_ink(&self, id: &str) -> Option<Ink> {
        match self.objects.get(id)? {
            SceneObjectView::Group { children, .. } => {
                joined_ink(children.iter().map(|child| self.subtree_ink(child)))
            }
            SceneObjectView::Instance {
                id: instance_id, ..
            } => {
                let instance = self.instances.get(instance_id.as_str())?;
                joined_ink(
                    instance
                        .atoms
                        .keys()
                        .map(|atom| atom_ink(instance, atom, self.reach)),
                )
            }
            SceneObjectView::Caption { .. }
            | SceneObjectView::Graphic { .. }
            | SceneObjectView::Image { .. }
            | SceneObjectView::Symbol { .. }
            | SceneObjectView::Orbital { .. }
            | SceneObjectView::Geometry { .. }
            | SceneObjectView::Measurement { .. } => {
                self.painted.get(id).copied().and_then(scene::object_ink)
            }
        }
    }
}

/// The id of a scene object of any kind.
fn object_id(object: &SceneObjectView) -> &str {
    match object {
        SceneObjectView::Caption { id, .. }
        | SceneObjectView::Group { id, .. }
        | SceneObjectView::Image { id, .. }
        | SceneObjectView::Graphic { id, .. }
        | SceneObjectView::Symbol { id, .. }
        | SceneObjectView::Orbital { id, .. }
        | SceneObjectView::Instance { id, .. }
        | SceneObjectView::Geometry { id, .. }
        | SceneObjectView::Measurement { id, .. } => id,
    }
}

/// The id of a laid-out object, which is the id of the scene object it draws.
fn layout_id(object: &ObjectLayout) -> &str {
    match object {
        ObjectLayout::Instance { id }
        | ObjectLayout::Graphic { id, .. }
        | ObjectLayout::Image { id, .. }
        | ObjectLayout::Symbol { id, .. }
        | ObjectLayout::Orbital { id, .. }
        | ObjectLayout::Geometry { id, .. }
        | ObjectLayout::Measurement { id, .. } => id,
        ObjectLayout::Caption(caption) => &caption.id,
    }
}

/// The smallest box that holds every box of `inks`, or `None` when none of them has ink.
pub(super) fn joined_ink(inks: impl Iterator<Item = Option<Ink>>) -> Option<Ink> {
    inks.flatten().reduce(|first, second| {
        (
            first.0.min(second.0),
            first.1.min(second.1),
            first.2.max(second.2),
            first.3.max(second.3),
        )
    })
}

/// The index of the cell whose rectangle `ink` overlaps by the largest area, or `None` when it
/// overlaps none. A cell replaces the best so far only when it overlaps strictly more, so a tie
/// goes to the lower index.
fn most_overlapped(cells: &[PageCell], ink: Ink) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (index, cell) in cells.iter().enumerate() {
        let area = overlap_area(ink, &cell.rect_pt);
        if area > 0.0 && best.is_none_or(|(_, most)| area > most) {
            best = Some((index, area));
        }
    }
    best.map(|(index, _)| index)
}

/// The area that `ink` and `rect` share, or 0 when they share no area of positive width and height.
pub(super) fn overlap_area(ink: Ink, rect: &PageRect) -> f64 {
    let (left, top, right, bottom) = ink;
    let width = right.min(rect.x + rect.width) - left.max(rect.x);
    let height = bottom.min(rect.y + rect.height) - top.max(rect.y);
    if width > 0.0 && height > 0.0 {
        width * height
    } else {
        0.0
    }
}

/// Whether `ink` lies inside `printable`, its edges included.
pub(super) fn lies_within(ink: Ink, printable: &PageRect) -> bool {
    let (left, top, right, bottom) = ink;
    left >= printable.x
        && top >= printable.y
        && right <= printable.x + printable.width
        && bottom <= printable.y + printable.height
}
