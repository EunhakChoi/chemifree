//! The text the SVG drawing draws, run by run, as the PNG export checks it against the bundled
//! fonts (P39 S1). It reads `layout_drawing`, so it lists exactly the labels, label marks and drawn
//! captions the SVG writes.

use super::{DrawingLayout, ObjectLayout};
use crate::raster::GenericFamily;
use crate::{DocumentView, LabelFontDto};

/// The drawn object a run of text belongs to: an atom's label, by the atom's id, or a caption, by
/// the caption's id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TextOwner {
    Atom(String),
    Caption(String),
}

/// One run of drawn text and the face the SVG sets it in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrawnText {
    pub(crate) owner: TextOwner,
    /// The generic family the run is set in.
    pub(crate) family: GenericFamily,
    /// The CSS weight of the run. A caption's normal and bold are 400 and 700; a label run keeps
    /// the weight the layout gives it.
    pub(crate) weight: u16,
    pub(crate) italic: bool,
    pub(crate) text: String,
}

/// The text `view`'s SVG drawing draws. The labels come first, instance by instance and in atom id
/// order within each instance, and each label lists its runs and then the runs of its marks. A
/// label drawn in two instances is listed once for each. The drawn captions follow in paint order,
/// each with its runs. A hidden terminal's label and a caption outside the drawn character set are
/// not listed, since the SVG draws neither. `layout` must be `layout_drawing(view)`.
pub(crate) fn drawn_text(view: &DocumentView, layout: &DrawingLayout) -> Vec<DrawnText> {
    let label_family = generic(view.settings.label_font);
    let mut drawn = Vec::new();
    for instance in &layout.instances {
        for (atom, label) in &instance.labels {
            let owner = TextOwner::Atom(atom.clone());
            let label_runs = label
                .runs
                .iter()
                .chain(label.marks.iter().flat_map(|mark| &mark.runs));
            for run in label_runs {
                drawn.push(DrawnText {
                    owner: owner.clone(),
                    family: label_family,
                    weight: run.weight,
                    // Labels are drawn upright: their italic is reported as a loss, not drawn.
                    italic: false,
                    text: run.text.clone(),
                });
            }
        }
    }
    for object in &layout.objects {
        let ObjectLayout::Caption(caption) = object else {
            continue;
        };
        let owner = TextOwner::Caption(caption.id.clone());
        for run in &caption.runs {
            drawn.push(DrawnText {
                owner: owner.clone(),
                // `font::family` writes one of the three CSS generic names; any other name is
                // drawn as sans-serif, as it always has been.
                family: GenericFamily::from_css_name(run.family)
                    .unwrap_or(GenericFamily::SansSerif),
                weight: if run.weight == "bold" { 700 } else { 400 },
                italic: run.style == "italic",
                text: run.text.clone(),
            });
        }
    }
    drawn
}

/// The generic family a label font is set in.
fn generic(font: LabelFontDto) -> GenericFamily {
    match font {
        LabelFontDto::SansSerif => GenericFamily::SansSerif,
        LabelFontDto::Serif => GenericFamily::Serif,
        LabelFontDto::Monospace => GenericFamily::Monospace,
    }
}
