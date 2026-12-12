//! The label of an atom (`atomLabel` and `layout` in `apps/web/src/editor/label.ts`), in normal
//! typography: upright, weight 500 for the symbol and `H`, weight 400 for the small runs. Radical
//! dots, the `?` of an unknown radical and the attachment-point mark are laid out as `layout` in
//! label.ts lays them out, and they are in the label box.
//! Bold, italic, underline, outline and shadow are drawn as normal typography; P38a2 reports them
//! as a loss.
//! The label of a drawn Et display (T3 R3b) is `ethyl_label`, the advance-table branch of
//! `compactLabel` in label.ts.

use serde::Serialize;

use super::font;
use super::geometry::{self, LabelBox};
use crate::{
    AtomKindView, AtomView, CarbonLabelsDto, HydrogensDto, LabelFontDto, LabelStyleDto,
    LabelWeightDto, QueryDto, RadicalDto, SettingsDto,
};

/// The built-in label size: a layout is made at it and then scaled (`LABEL_SIZE`).
const LABEL_SIZE: f64 = 12.0;
/// The size of hydrogen counts, isotopes and charges (`SMALL_SIZE`).
const SMALL_SIZE: f64 = 8.0;
/// How far a label's box reaches past its content, at the built-in size (`PADDING`).
const PADDING: f64 = 1.0;
/// How many elements of a list query the canvas names (`SHOWN_QUERY_ELEMENTS`).
pub(super) const SHOWN_QUERY_ELEMENTS: usize = 3;
/// The weight of the symbol and of `H` (the 500 of `layout`).
const SYMBOL_WEIGHT: u16 = 500;
/// The weight of the hydrogen count, the isotope and the charge (the default 400 of `chemicalRun`).
const SMALL_WEIGHT: u16 = 400;
/// The shift of a hydrogen count, which sits below the baseline. A positive shift moves down.
const COUNT_SHIFT: f64 = 4.0;
/// The shift of an isotope and of a charge, which sit above the baseline.
const SCRIPT_SHIFT: f64 = -5.0;
/// The minus sign the canvas writes for a negative charge (`chargeText`).
const MINUS_SIGN: char = '\u{2212}';
/// The size of the `?` of an unknown radical and of the attachment-point mark (`MARK_SIZE`).
const MARK_SIZE: f64 = 7.0;
/// The weight of the marks: the default 400 of `run`, whatever the weight of the label.
const MARK_WEIGHT: u16 = 400;
/// The radius of a radical dot at the built-in size (`DOT_RADIUS`).
pub(super) const DOT_RADIUS: f64 = 1.4;
/// The gap between a radical dot and the top of the symbol's box: the `- 1` of `dotY` in label.ts.
const DOT_GAP: f64 = 1.0;
/// The x of each dot of a singlet or a triplet, on either side of the atom (`dx` in `layout`).
pub(super) const DOT_PAIR_OFFSET: f64 = 2.4;
/// The x of the dot of an unknown radical (`dx` in `layout`).
const UNKNOWN_DOT_DX: f64 = -2.0;
/// The x of the `?` of an unknown radical, where its chunk starts (`0.5` in `layout`).
const UNKNOWN_MARK_X: f64 = 0.5;
/// How far a dot's box reaches past the dot's radius on each side (`dotBoxes`).
const DOT_MARGIN: f64 = 0.5;
/// The text of the one display label the drawing draws (`compactLabel` in label.ts takes its
/// advance-table branch only for `Et`).
pub(super) const ETHYL_TEXT: &str = "Et";
/// The share of the label size the Et box reaches above the atom (`-style.size * 0.65`).
const ETHYL_TOP: f64 = 0.65;
/// The share of the label size the Et box is tall (`style.size * 1.3`).
const ETHYL_HEIGHT: f64 = 1.3;
/// How far the Et box reaches past the text's advance on each side, in pt at any size (the `- 1`
/// and `+ 2` of `compactLabel`).
const ETHYL_MARGIN: f64 = 1.0;

/// How the labels of a drawing are set: the font, the label size in pt, and which carbons are
/// labelled (the parts of `LabelStyle` that the export reads from the document's settings).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LabelStyle {
    pub(super) font: LabelFontDto,
    pub(super) size: f64,
    pub(super) carbons: CarbonLabelsDto,
}

/// One run of text in a label: its text, its font size and its shift from the symbol's baseline,
/// both in pt (a positive shift is downward), and its weight.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LabelRun {
    pub text: String,
    pub size: f64,
    pub shift: f64,
    pub weight: u16,
}

/// Where a chunk of text sits along x from its anchor: starting at it, or centred on it
/// (`LabelChunk.anchor` in label.ts). A label never ends its text at its anchor, so label.ts's
/// `end` is not modelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChunkAnchor {
    /// The text starts at its anchor.
    Start,
    /// The text is centred on its anchor.
    Middle,
}

/// What a small text mark stands for (`LabelChunk.role` of a mark in label.ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkRole {
    /// The `?` of a radical stated as unknown.
    Radical,
    /// The attachment points of an atom.
    Attachment,
}

/// A small text mark of a label, relative to the atom: the `?` of an unknown radical or the
/// attachment points. `bounds` is the box the mark reserves, as `chunk_box` is for the symbol.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LabelMark {
    pub role: MarkRole,
    pub anchor: ChunkAnchor,
    pub x: f64,
    pub y: f64,
    pub runs: Vec<LabelRun>,
    #[serde(rename = "box")]
    pub bounds: LabelBox,
}

/// A radical dot, relative to the atom: a circle of `radius` centred at (`dx`, `dy`) (`LabelDot` in
/// label.ts). A `hollow` dot is the ring of a triplet's dot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LabelDot {
    pub dx: f64,
    pub dy: f64,
    pub radius: f64,
    pub hollow: bool,
}

/// The label of one atom at one size (`AtomLabel` in label.ts). The text is centred at `x` from the
/// atom and at the atom's height. `chunk_box` is the box the text reserves and `bounds` the label
/// box with its padding, which also encloses `marks` and `dots`; all are relative to the atom.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AtomLabel {
    pub x: f64,
    pub runs: Vec<LabelRun>,
    #[serde(rename = "chunkBox")]
    pub chunk_box: LabelBox,
    #[serde(rename = "box")]
    pub bounds: LabelBox,
    /// Small text marks: the attachment points, and a radical stated as unknown.
    pub marks: Vec<LabelMark>,
    /// The radical dots, above the symbol.
    pub dots: Vec<LabelDot>,
}

/// Whether an atom is labelled (`showsLabel`). With the default carbon labels a bonded carbon that
/// records nothing is a bare vertex; every other atom is labelled, and with `all` every carbon too.
pub(super) fn shows_label(atom: &AtomView, degree: usize, carbons: CarbonLabelsDto) -> bool {
    carbons == CarbonLabelsDto::All
        || atom.kind == AtomKindView::Query
        || atom.element != "C"
        || degree == 0
        || has_states(atom)
}

/// Whether an atom records a state the canvas labels it for (`statesDescription` is not empty):
/// stated or unknown hydrogens, a radical, attachment points, a charge or an isotope.
fn has_states(atom: &AtomView) -> bool {
    !matches!(atom.hydrogens, HydrogensDto::Inferred {})
        || atom.radical != RadicalDto::None
        || !atom.attachment_points.is_empty()
        || atom.charge != 0
        || atom.isotope.is_some()
}

/// The label a query atom shows on the canvas (`queryLabel`): a named query its letter, and a list
/// its first three elements, then `,…` when there are more, in brackets and after `!` when negated.
/// The untruncated text of `AtomView.element` is not used here.
pub(super) fn canvas_query_label(query: &QueryDto) -> String {
    match query {
        QueryDto::Any {} => "*".to_owned(),
        QueryDto::AnyHeavy {} => "A".to_owned(),
        QueryDto::Heteroatom {} => "Q".to_owned(),
        QueryDto::Halogen {} => "X".to_owned(),
        QueryDto::List { elements, negated } => {
            let shown: Vec<&str> = elements
                .iter()
                .take(SHOWN_QUERY_ELEMENTS)
                .map(String::as_str)
                .collect();
            let more = if elements.len() > SHOWN_QUERY_ELEMENTS {
                ",…"
            } else {
                ""
            };
            let negation = if *negated { "!" } else { "" };
            format!("{negation}[{}{more}]", shown.join(","))
        }
    }
}

/// The charge written after a symbol (`chargeText`): nothing for zero, a sign alone for one, and the
/// magnitude before the sign otherwise (`2+`, `2−`).
pub(super) fn charge_text(charge: i8) -> String {
    if charge == 0 {
        return String::new();
    }
    let sign = if charge > 0 { '+' } else { MINUS_SIGN };
    let magnitude = charge.unsigned_abs();
    if magnitude == 1 {
        sign.to_string()
    } else {
        format!("{magnitude}{sign}")
    }
}

/// The label of `atom` in `style`, or None when it is a bare carbon vertex (`atomLabel` without its
/// cache). `hydrogens_left` puts its stated hydrogens before the symbol, because its bonds lean
/// right. The layout is made at the built-in size and then scaled to the label size.
pub(super) fn atom_label(
    atom: &AtomView,
    degree: usize,
    hydrogens_left: bool,
    style: LabelStyle,
) -> Option<AtomLabel> {
    if !shows_label(atom, degree, style.carbons) {
        return None;
    }
    Some(scaled(
        layout(atom, hydrogens_left, style.font),
        style.size / LABEL_SIZE,
    ))
}

/// The label styles set in `settings`, by name, in a fixed order: bold, italic, underline,
/// outline and shadow. The drawing draws none of them (`label_typography` in losses.rs).
pub(super) fn typography(settings: &SettingsDto) -> Vec<&'static str> {
    [
        (settings.label_weight == LabelWeightDto::Bold).then_some("bold"),
        (settings.label_style == LabelStyleDto::Italic).then_some("italic"),
        settings.label_underline.then_some("underline"),
        settings.label_outline.then_some("outline"),
        settings.label_shadow.then_some("shadow"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Whether labels are in plain type: no label style is set (`typography`). Only then does
/// `compactLabel` in label.ts lay out an Et display from the advance table.
pub(super) fn plain_type(settings: &SettingsDto) -> bool {
    typography(settings).is_empty()
}

/// The label of a drawn Et display at its anchor (`compactLabel` in label.ts, its advance-table
/// branch): `Et` centred on the atom in one run at the label size, shift 0 and weight 500, with no
/// marks or dots. Its box is the text's advance plus 1 pt on each side, reaching 0.65 of the label
/// size above the atom and as far below it. The box has no padding, so `chunk_box` and `bounds`
/// are both that box. It is laid out at the label size, not scaled from the built-in size as
/// `atom_label` is.
pub(super) fn ethyl_label(style: LabelStyle) -> AtomLabel {
    let width = font::text_width(ETHYL_TEXT, style.size, style.font);
    let bounds = LabelBox {
        x: -width / 2.0 - ETHYL_MARGIN,
        y: -style.size * ETHYL_TOP,
        width: width + 2.0 * ETHYL_MARGIN,
        height: style.size * ETHYL_HEIGHT,
    };
    AtomLabel {
        x: 0.0,
        runs: vec![run(ETHYL_TEXT, style.size, 0.0, SYMBOL_WEIGHT)],
        chunk_box: bounds,
        bounds,
        marks: Vec::new(),
        dots: Vec::new(),
    }
}

/// The label of `atom` at the built-in size (`layout`): the symbol, centred on the atom, with the
/// hydrogens, isotope and charge beside it, and the radical dots and marks around it.
fn layout(atom: &AtomView, hydrogens_left: bool, face: LabelFontDto) -> AtomLabel {
    let symbol = match (atom.kind, &atom.query) {
        (AtomKindView::Query, Some(query)) => canvas_query_label(query),
        _ => atom.element.clone(),
    };
    let symbol_run = run(&symbol, LABEL_SIZE, 0.0, SYMBOL_WEIGHT);
    // The symbol's reserved box, centred on the atom: radical dots go above it, marks below it.
    let symbol_box = chunk_box(
        std::slice::from_ref(&symbol_run),
        face,
        ChunkAnchor::Middle,
        0.0,
        0.0,
    );
    let hydrogens = hydrogen_runs(atom.hydrogens);
    let (mut before, mut after) = if hydrogens_left {
        (hydrogens, Vec::new())
    } else {
        (Vec::new(), hydrogens)
    };
    if let Some(isotope) = atom.isotope {
        before.push(run(
            &isotope.to_string(),
            SMALL_SIZE,
            SCRIPT_SHIFT,
            SMALL_WEIGHT,
        ));
    }
    let charge = charge_text(atom.charge);
    if !charge.is_empty() {
        after.push(run(&charge, SMALL_SIZE, SCRIPT_SHIFT, SMALL_WEIGHT));
    }
    // What precedes and what follows the symbol are drawn at their natural widths, so the text is
    // centred where their reserved widths centre the symbol on the atom.
    let centre = (runs_advance(&after, face) - runs_advance(&before, face)) / 2.0;
    let mut runs = before;
    runs.push(symbol_run);
    runs.extend(after);
    let reserved = chunk_box(&runs, face, ChunkAnchor::Middle, centre, 0.0);

    let dot_y = symbol_box.y - DOT_RADIUS - DOT_GAP;
    let dot = |dx: f64, hollow: bool| LabelDot {
        dx,
        dy: dot_y,
        radius: DOT_RADIUS,
        hollow,
    };
    let mut dots: Vec<LabelDot> = Vec::new();
    let mut marks: Vec<LabelMark> = Vec::new();
    match atom.radical {
        RadicalDto::None => {}
        RadicalDto::Doublet => dots.push(dot(0.0, false)),
        RadicalDto::Singlet | RadicalDto::Triplet => {
            let hollow = atom.radical == RadicalDto::Triplet;
            dots.extend([dot(-DOT_PAIR_OFFSET, hollow), dot(DOT_PAIR_OFFSET, hollow)])
        }
        RadicalDto::Unknown => {
            dots.push(dot(UNKNOWN_DOT_DX, false));
            marks.push(mark(
                MarkRole::Radical,
                ChunkAnchor::Start,
                UNKNOWN_MARK_X,
                dot_y,
                "?",
                face,
            ));
        }
    }
    if !atom.attachment_points.is_empty() {
        let below = symbol_box.y + symbol_box.height + font::HALF_HEIGHT * MARK_SIZE;
        let points: Vec<String> = atom.attachment_points.iter().map(u8::to_string).collect();
        marks.push(mark(
            MarkRole::Attachment,
            ChunkAnchor::Middle,
            0.0,
            below,
            &format!("ap{}", points.join(",")),
            face,
        ));
    }

    let mut boxes = vec![reserved];
    boxes.extend(marks.iter().map(|item| item.bounds));
    boxes.extend(dots.iter().map(|item| LabelBox {
        x: item.dx - DOT_RADIUS - DOT_MARGIN,
        y: item.dy - DOT_RADIUS - DOT_MARGIN,
        width: 2.0 * DOT_RADIUS + 1.0,
        height: 2.0 * DOT_RADIUS + 1.0,
    }));
    let content = geometry::union(&boxes);
    AtomLabel {
        x: centre,
        runs,
        chunk_box: reserved,
        bounds: LabelBox {
            x: content.x - PADDING,
            y: content.y - PADDING,
            width: content.width + 2.0 * PADDING,
            height: content.height + 2.0 * PADDING,
        },
        marks,
        dots,
    }
}

/// The hydrogen runs of an atom: `H`, then its count as a small subscript, `?` when unknown, and
/// no count when it is one. Inferred hydrogens have no runs.
fn hydrogen_runs(hydrogens: HydrogensDto) -> Vec<LabelRun> {
    let count = match hydrogens {
        HydrogensDto::Inferred {} => return Vec::new(),
        HydrogensDto::Unknown {} => "?".to_owned(),
        HydrogensDto::Specified { count: 1 } => String::new(),
        HydrogensDto::Specified { count } => count.to_string(),
    };
    let mut runs = vec![run("H", LABEL_SIZE, 0.0, SYMBOL_WEIGHT)];
    if !count.is_empty() {
        runs.push(run(&count, SMALL_SIZE, COUNT_SHIFT, SMALL_WEIGHT));
    }
    runs
}

/// A run of upright text.
fn run(text: &str, size: f64, shift: f64, weight: u16) -> LabelRun {
    LabelRun {
        text: text.to_owned(),
        size,
        shift,
        weight,
    }
}

/// A small text mark of `text` at (`x`, `y`), in the weight of `MARK_WEIGHT` whatever the label's
/// weight: a chunk of one `run` in label.ts.
fn mark(
    role: MarkRole,
    anchor: ChunkAnchor,
    x: f64,
    y: f64,
    text: &str,
    face: LabelFontDto,
) -> LabelMark {
    let runs = vec![run(text, MARK_SIZE, 0.0, MARK_WEIGHT)];
    let bounds = chunk_box(&runs, face, anchor, x, y);
    LabelMark {
        role,
        anchor,
        x,
        y,
        runs,
        bounds,
    }
}

/// The advance of `runs` in `face`, each at its own size, summed from the first run to the last.
fn runs_advance(runs: &[LabelRun], face: LabelFontDto) -> f64 {
    runs.iter().fold(0.0, |total, item| {
        total + font::text_width(&item.text, item.size, face)
    })
}

/// The box a chunk of `runs` reserves (`chunk`, normal path): its advance laid out from `x` by
/// `anchor`, a height from each run's shift and half height, and the font's overhang at both ends.
/// The chunk is anchored at (`x`, `y`), and its runs are shifted from `y`.
fn chunk_box(
    runs: &[LabelRun],
    face: LabelFontDto,
    anchor: ChunkAnchor,
    x: f64,
    y: f64,
) -> LabelBox {
    let advance = runs_advance(runs, face);
    let overhang = runs.iter().fold(0.0, |most, item| {
        f64::max(most, font::overhang(face) * item.size)
    });
    let top = runs.iter().fold(f64::INFINITY, |least, item| {
        f64::min(least, item.shift - font::HALF_HEIGHT * item.size)
    });
    let bottom = runs.iter().fold(f64::NEG_INFINITY, |most, item| {
        f64::max(most, item.shift + font::HALF_HEIGHT * item.size)
    });
    let start = match anchor {
        ChunkAnchor::Start => x,
        ChunkAnchor::Middle => x - advance / 2.0,
    };
    LabelBox {
        x: start - overhang,
        y: y + top,
        width: advance + overhang + overhang,
        height: bottom - top,
    }
}

/// `label` with every length in it multiplied by `factor` (`scaled`).
fn scaled(label: AtomLabel, factor: f64) -> AtomLabel {
    let AtomLabel {
        x,
        runs,
        chunk_box,
        bounds,
        marks,
        dots,
    } = label;
    AtomLabel {
        x: x * factor,
        runs: runs.into_iter().map(|item| item.scaled(factor)).collect(),
        chunk_box: scale_box(chunk_box, factor),
        bounds: scale_box(bounds, factor),
        marks: marks.into_iter().map(|item| item.scaled(factor)).collect(),
        dots: dots.into_iter().map(|item| item.scaled(factor)).collect(),
    }
}

// Each `scaled` destructures without `..`, so a new length field cannot be left unscaled silently.
impl LabelRun {
    /// This run with its size and its shift multiplied by `factor`.
    fn scaled(self, factor: f64) -> Self {
        let Self {
            text,
            size,
            shift,
            weight,
        } = self;
        Self {
            text,
            size: size * factor,
            shift: shift * factor,
            weight,
        }
    }
}

impl LabelMark {
    /// This mark with its position, runs and box multiplied by `factor`.
    fn scaled(self, factor: f64) -> Self {
        let Self {
            role,
            anchor,
            x,
            y,
            runs,
            bounds,
        } = self;
        Self {
            role,
            anchor,
            x: x * factor,
            y: y * factor,
            runs: runs.into_iter().map(|item| item.scaled(factor)).collect(),
            bounds: scale_box(bounds, factor),
        }
    }
}

impl LabelDot {
    /// This dot with its offsets and radius multiplied by `factor`.
    fn scaled(self, factor: f64) -> Self {
        let Self {
            dx,
            dy,
            radius,
            hollow,
        } = self;
        Self {
            dx: dx * factor,
            dy: dy * factor,
            radius: radius * factor,
            hollow,
        }
    }
}

fn scale_box(bounds: LabelBox, factor: f64) -> LabelBox {
    LabelBox {
        x: bounds.x * factor,
        y: bounds.y * factor,
        width: bounds.width * factor,
        height: bounds.height * factor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PositionView;

    const STYLE: LabelStyle = LabelStyle {
        font: LabelFontDto::SansSerif,
        size: 12.0,
        carbons: CarbonLabelsDto::Default,
    };

    fn atom(element: &str) -> AtomView {
        AtomView {
            id: "a1".to_owned(),
            element: element.to_owned(),
            charge: 0,
            isotope: None,
            position: PositionView { x: 0.0, y: 0.0 },
            kind: AtomKindView::Element,
            query: None,
            hydrogens: HydrogensDto::Inferred {},
            radical: RadicalDto::None,
            attachment_points: Vec::new(),
            xyz: None,
        }
    }

    fn list(elements: &[&str], negated: bool) -> QueryDto {
        QueryDto::List {
            elements: elements
                .iter()
                .map(|element| (*element).to_owned())
                .collect(),
            negated,
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    /// Checks a box against `[x, y, width, height]`.
    fn assert_box(actual: LabelBox, expected: [f64; 4]) {
        assert_close(actual.x, expected[0]);
        assert_close(actual.y, expected[1]);
        assert_close(actual.width, expected[2]);
        assert_close(actual.height, expected[3]);
    }

    fn texts(label: &AtomLabel) -> Vec<&str> {
        label.runs.iter().map(|item| item.text.as_str()).collect()
    }

    #[test]
    fn charge_text_names_the_sign_and_the_magnitude_above_one() {
        assert_eq!(charge_text(0), "");
        assert_eq!(charge_text(1), "+");
        assert_eq!(charge_text(-1), "\u{2212}");
        assert_eq!(charge_text(2), "2+");
        assert_eq!(charge_text(-2), "2\u{2212}");
        assert_eq!(
            charge_text(i8::MIN),
            "128\u{2212}",
            "the magnitude of i8::MIN is 128, which does not fit in i8"
        );
    }

    #[test]
    fn canvas_query_label_names_three_elements_then_an_ellipsis() {
        assert_eq!(
            canvas_query_label(&list(&["C", "N", "O", "S"], false)),
            "[C,N,O,…]"
        );
        assert_eq!(
            canvas_query_label(&list(&["C", "N", "O"], false)),
            "[C,N,O]"
        );
        assert_eq!(
            canvas_query_label(&list(&["C", "N", "O", "S"], true)),
            "![C,N,O,…]"
        );
        assert_eq!(canvas_query_label(&QueryDto::Any {}), "*");
        assert_eq!(canvas_query_label(&QueryDto::AnyHeavy {}), "A");
        assert_eq!(canvas_query_label(&QueryDto::Heteroatom {}), "Q");
        assert_eq!(canvas_query_label(&QueryDto::Halogen {}), "X");
    }

    #[test]
    fn a_bonded_bare_carbon_is_unlabelled_unless_it_records_a_state() {
        let carbon = atom("C");
        assert!(
            !shows_label(&carbon, 2, CarbonLabelsDto::Default),
            "bonded bare carbon"
        );
        assert!(
            shows_label(&carbon, 0, CarbonLabelsDto::Default),
            "a carbon with no bond"
        );
        assert!(
            shows_label(&carbon, 2, CarbonLabelsDto::All),
            "every carbon with all"
        );
        assert!(
            shows_label(&atom("N"), 2, CarbonLabelsDto::Default),
            "a nitrogen"
        );

        let mut charged = atom("C");
        charged.charge = 1;
        assert!(
            shows_label(&charged, 2, CarbonLabelsDto::Default),
            "a charged carbon"
        );

        let mut inferred_count = atom("C");
        inferred_count.hydrogens = HydrogensDto::Specified { count: 0 };
        assert!(
            shows_label(&inferred_count, 2, CarbonLabelsDto::Default),
            "a stated count of zero is still a stated state"
        );

        let mut query = atom("C");
        query.kind = AtomKindView::Query;
        assert!(
            shows_label(&query, 2, CarbonLabelsDto::Default),
            "a query atom"
        );
    }

    #[test]
    fn a_neutral_nitrogen_reserves_its_advance_and_overhang_at_the_built_in_size() {
        // 'N' is 0.77 of the size in sans-serif (row "N"); the overhang is 0.04 of the size. The
        // text is 9.24 wide, so it starts at -4.62, and its box adds 0.48 on each side.
        let label = atom_label(&atom("N"), 1, false, STYLE).expect("a nitrogen is labelled");
        assert_close(label.x, 0.0);
        assert_eq!(texts(&label), ["N"]);
        assert_eq!(label.runs[0].size, 12.0);
        assert_eq!(label.runs[0].shift, 0.0);
        assert_eq!(label.runs[0].weight, 500);
        assert_box(label.chunk_box, [-5.10, -8.4, 10.2, 16.8]);
        assert_box(label.bounds, [-6.1, -9.4, 12.2, 18.8]);
    }

    #[test]
    fn scaling_multiplies_every_length_of_the_label() {
        let style = LabelStyle {
            size: 18.0,
            ..STYLE
        };
        let label = atom_label(&atom("N"), 1, false, style).expect("a nitrogen is labelled");
        assert_eq!(label.runs[0].size, 18.0);
        assert_box(label.chunk_box, [-7.65, -12.6, 15.3, 25.2]);
        assert_box(label.bounds, [-9.15, -14.1, 18.3, 28.2]);
    }

    #[test]
    fn hydrogens_on_the_left_come_before_the_symbol_and_the_symbol_stays_on_the_atom() {
        // 'H' is 0.74 and '3' is 0.65 of their sizes: the hydrogens are 14.08 wide at the sizes 12
        // and 8, so the chunk centres at -7.04 and the symbol's 9.24 starts at -4.62 after them.
        let mut hydrogens = atom("N");
        hydrogens.hydrogens = HydrogensDto::Specified { count: 3 };

        let left = atom_label(&hydrogens, 1, true, STYLE).expect("a nitrogen is labelled");
        assert_eq!(texts(&left), ["H", "3", "N"]);
        assert_close(left.x, -7.04);
        assert_box(left.chunk_box, [-19.18, -8.4, 24.28, 18.0]);

        let right = atom_label(&hydrogens, 1, false, STYLE).expect("a nitrogen is labelled");
        assert_eq!(texts(&right), ["N", "H", "3"]);
        assert_close(right.x, 7.04);
        assert_box(right.chunk_box, [-5.10, -8.4, 24.28, 18.0]);
    }

    #[test]
    fn an_isotope_and_a_charge_sit_beside_the_symbol() {
        // Isotope 13 (superscript, size 8) before, charge + after: the before run is 9.76 wide and
        // the after run 4.8 wide, so the chunk centres at -2.48 and its box is 19.0 high.
        let mut labelled = atom("C");
        labelled.isotope = Some(13);
        labelled.charge = 1;
        let label = atom_label(&labelled, 1, false, STYLE).expect("an isotope is a state");
        assert_eq!(texts(&label), ["13", "C", "+"]);
        assert_eq!(label.runs[0].shift, -5.0);
        assert_eq!(label.runs[2].shift, -5.0);
        assert_close(label.x, -2.48);
        assert_box(label.chunk_box, [-14.68, -10.6, 24.40, 19.0]);
    }

    #[test]
    fn unknown_hydrogens_show_a_question_mark_and_a_count_of_one_is_left_out() {
        let mut unknown = atom("N");
        unknown.hydrogens = HydrogensDto::Unknown {};
        let label = atom_label(&unknown, 1, false, STYLE).expect("unknown hydrogens are a state");
        assert_eq!(texts(&label), ["N", "H", "?"]);
        assert_eq!(label.runs[2].size, 8.0);
        assert_eq!(label.runs[2].shift, 4.0);
        assert_eq!(label.runs[2].weight, 400);

        let mut one = atom("N");
        one.hydrogens = HydrogensDto::Specified { count: 1 };
        let label = atom_label(&one, 1, false, STYLE).expect("a stated hydrogen is a state");
        assert_eq!(texts(&label), ["N", "H"]);
    }

    #[test]
    fn a_list_query_is_labelled_with_its_shortened_canvas_text_not_its_element() {
        let mut query = atom("C,N,O,S");
        query.kind = AtomKindView::Query;
        query.query = Some(list(&["C", "N", "O", "S"], false));
        let label = atom_label(&query, 1, false, STYLE).expect("a query atom is labelled");
        assert_eq!(texts(&label), ["[C,N,O,…]"]);
        assert_eq!(label.runs[0].weight, 500);
    }
}
