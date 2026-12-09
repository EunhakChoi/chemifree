//! The region of an SVG, PNG or PDF export (P40 S5) as `parameters.region`: the whole drawing (the
//! default, whose output is unchanged), one page cell, or the whole units a selection touches. The
//! geometry is `svg::drawn_region`; this module reads the parameter, words its refusals and the
//! `region_crossing` loss, and the replies echo the region.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Diagnostic, Loss, LossConsent, LossDisposition, SemanticImpact, diagnostic};
use crate::contract::{DocumentView, SceneObjectView, SelectionDto};
use crate::page_edit::{PAGE_INDEX_OUT_OF_RANGE, PAGE_SETUP_MISSING};
use crate::svg::{
    self, DrawingLayout, DrawnRegion, PageUnit, RegionRefusal, RegionRequest, ViewBox, id_list,
};

/// The part of the drawing an SVG, PNG or PDF export draws (`parameters.region`). Absent means the
/// whole drawing.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExportRegion {
    /// The whole drawing: the output of a request without a region.
    // A struct variant, not a unit one: serde ignores extra keys of an internally tagged unit
    // variant, and this one must refuse them.
    Drawing {},
    /// The page cell at this row-major index, counted from 0.
    Page { index: u64 },
    /// The whole units this selection touches, in the `document.selection_scope` shape. Never the
    /// snapshot's stored selection.
    Selection { selection: SelectionDto },
}

impl Default for ExportRegion {
    /// The whole drawing, which a request without a region draws.
    fn default() -> Self {
        Self::Drawing {}
    }
}

/// The region that `region` names in `view`, laid out as `layout`, or `None` for the whole
/// drawing. A malformed selection or a refused region is returned as the diagnostic the export
/// reports.
pub(super) fn resolve_region(
    region: &ExportRegion,
    view: &DocumentView,
    layout: &DrawingLayout,
) -> Result<Option<DrawnRegion>, Diagnostic> {
    match region {
        ExportRegion::Drawing {} => Ok(None),
        ExportRegion::Page { index } => {
            svg::drawn_region(view, layout, &RegionRequest::Page(*index))
                .map(Some)
                .map_err(region_refusal)
        }
        ExportRegion::Selection { selection } => {
            if let Err(message) = crate::contract::exact_selection(selection) {
                return Err(refused(
                    "invalid_request",
                    message,
                    "parameters.region.selection",
                    Map::new(),
                ));
            }
            svg::drawn_region(
                view,
                layout,
                &RegionRequest::Selection {
                    objects: &selection.objects,
                    atoms: &selection.atoms,
                    bonds: &selection.bonds,
                },
            )
            .map(Some)
            .map_err(region_refusal)
        }
    }
}

/// The region that `region` names, as `resolve_region` gives it, and the view box the SVG and PNG
/// pictures draw: the region's, or `drawing_box` for the whole drawing.
pub(super) fn region_view_box(
    region: &ExportRegion,
    view: &DocumentView,
    layout: &DrawingLayout,
    drawing_box: ViewBox,
) -> Result<(Option<DrawnRegion>, ViewBox), Diagnostic> {
    let drawn = resolve_region(region, view, layout)?;
    let view_box = drawn.as_ref().map_or(drawing_box, |drawn| drawn.view_box);
    Ok((drawn, view_box))
}

/// The diagnostic of a refused region, at the part of the request that it concerns.
fn region_refusal(refusal: RegionRefusal) -> Diagnostic {
    match refusal {
        RegionRefusal::PageSetupMissing => refused(
            PAGE_SETUP_MISSING,
            "The document has no page setup, so it has no page to export.",
            "parameters.region",
            Map::new(),
        ),
        RegionRefusal::PageIndexOutOfRange { index, cells } => {
            let mut details = Map::new();
            details.insert("index".into(), index.into());
            details.insert("cells".into(), cells.into());
            refused(
                PAGE_INDEX_OUT_OF_RANGE,
                format!(
                    "Page index {index} is not a page cell of the page setup, which has {cells} cells counted from 0."
                ),
                "parameters.region.index",
                details,
            )
        }
        RegionRefusal::SelectionUnknown(what) => refused(
            "selection_unknown",
            format!("The region's selection names {what}, which does not exist."),
            "parameters.region.selection",
            Map::new(),
        ),
        RegionRefusal::Empty => refused(
            "region_empty",
            "The region's selection draws nothing: there is nothing to export.",
            "parameters.region.selection",
            Map::new(),
        ),
    }
}

/// The error diagnostic `code` for the part of the request at `path`.
fn refused(
    code: &'static str,
    message: impl Into<String>,
    path: &str,
    details: Map<String, Value>,
) -> Diagnostic {
    let mut refusal = diagnostic(code, message, details);
    refusal.path = Some(path.into());
    refusal
}

/// The SVG losses of an export that draws `drawn`, or the whole drawing when `drawn` is `None`. A
/// page or selection region drops the `page_setup` loss, which says that the export covers the
/// drawing and not page cells, and adds `region_crossing` when a unit crosses the region.
pub(super) fn region_losses(view: &DocumentView, drawn: Option<&DrawnRegion>) -> Vec<Loss> {
    let mut losses = svg::svg_losses(view);
    let Some(drawn) = drawn else {
        return losses;
    };
    losses.retain(|loss| loss.feature != "page_setup");
    losses.extend(region_crossing(drawn));
    losses
}

/// The losses of an SVG or PDF export that writes the drawing's markup: `region_losses`, then the
/// cropped-image notice.
pub(super) fn markup_export_losses(view: &DocumentView, drawn: Option<&DrawnRegion>) -> Vec<Loss> {
    let mut losses = region_losses(view, drawn);
    losses.extend(image_crop_notice(view));
    losses
}

/// The no-consent notice of an SVG or PDF export whose document holds a cropped image (P36 S5a):
/// the export clips the image but embeds the whole original PNG, so the cropped-away pixels remain
/// in the file. Every export writes the whole drawing's markup (a region changes only the view box
/// or the page), so every cropped image of the document is named. The PNG export rasterises the
/// drawing and keeps only visible pixels, so it never reports this.
pub(super) fn image_crop_notice(view: &DocumentView) -> Option<Loss> {
    let ids: Vec<&str> = view
        .scene
        .objects
        .iter()
        .filter_map(|object| match object {
            SceneObjectView::Image {
                id, crop: Some(_), ..
            } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    id_list(ids).map(|list| Loss {
        feature: "image_crop_hidden_pixels".into(),
        source_path: format!("document.scene.objects{list}"),
        disposition: LossDisposition::Retained,
        reason: "The image is cropped only in view: the whole original PNG, including the cropped-away pixels, is embedded in the file and can be recovered from it.".into(),
        semantic_impact: SemanticImpact::Document,
        consent: LossConsent::NotRequired,
    })
}

/// The consent loss of the units whose ink crosses the edge of `drawn`, or `None` when no unit
/// does.
fn region_crossing(drawn: &DrawnRegion) -> Option<Loss> {
    if drawn.crossing.is_empty() {
        return None;
    }
    let names = unit_list(&drawn.crossing);
    let reason = match drawn.cell {
        Some(index) => format!(
            "These units cross the printable area of page cell {index}, so their ink may be cut at the page edge: {names}."
        ),
        None => format!(
            "These units cross the selection region, so their ink may be cut at its edge: {names}."
        ),
    };
    Some(Loss {
        feature: "region_crossing".into(),
        source_path: units_path(&drawn.crossing),
        disposition: LossDisposition::Dropped,
        reason,
        semantic_impact: SemanticImpact::Rendering,
        consent: LossConsent::Required,
    })
}

/// The units in the order given, as the losses name them: an object by its ID, and an instance
/// component by its instance's ID and its atoms, such as `i1[a1, a2]`.
pub(super) fn unit_list(units: &[PageUnit]) -> String {
    let shown: Vec<String> = units
        .iter()
        .map(|unit| match unit {
            PageUnit::Object { object } => object.clone(),
            PageUnit::Instance { instance, atoms } => format!("{instance}[{}]", atoms.join(", ")),
        })
        .collect();
    shown.join(", ")
}

/// The source path of `units`: the atoms of their instance components, then their objects, each
/// bracketed in ID order, such as `document.atoms[a1, a2] / document.scene.objects[s3]`.
pub(super) fn units_path(units: &[PageUnit]) -> String {
    let mut atom_ids: BTreeSet<&str> = BTreeSet::new();
    let mut object_ids: BTreeSet<&str> = BTreeSet::new();
    for unit in units {
        match unit {
            PageUnit::Object { object } => {
                object_ids.insert(object.as_str());
            }
            PageUnit::Instance { atoms, .. } => {
                atom_ids.extend(atoms.iter().map(String::as_str));
            }
        }
    }
    let mut parts: Vec<String> = Vec::new();
    let atoms: Vec<&str> = atom_ids.into_iter().collect();
    if let Some(list) = id_list(atoms) {
        parts.push(format!("document.atoms{list}"));
    }
    let objects: Vec<&str> = object_ids.into_iter().collect();
    if let Some(list) = id_list(objects) {
        parts.push(format!("document.scene.objects{list}"));
    }
    parts.join(" / ")
}
