//! The radical dots and label marks of an atom (T3 R3a): the dots of each radical kind, the `?` of
//! an unknown radical and the attachment-point mark. The layout must place them as `layout` in
//! `apps/web/src/editor/label.ts` does, reserve them in the label box (and so in the bond
//! trimming), scale them with the label and write them into the SVG in canvas order. The expected
//! numbers are label.ts's constants, or the advances of the three label fonts in `font.rs`, worked
//! out by hand in the comments.

use std::error::Error;

use chemifree_application::svg::{
    AtomLabel, ChunkAnchor, DrawingLayout, LabelBox, LabelDot, LabelMark, MarkRole, Stroke,
    layout_drawing, render_drawing,
};
use chemifree_application::{Application, DocumentView};
use chemifree_providers::{FileDocumentRepository, LocalCapabilities};
use serde_json::{Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult = Result<(), Box<dyn Error>>;
/// A radical dot as the layout states it: its centre `(dx, dy)`, its radius and whether it is hollow.
type DotSpec = (f64, f64, f64, bool);

/// The slack allowed when a computed number is compared with an expected one.
const EPSILON: f64 = 1e-9;
/// The height of a radical dot's centre above the atom at 12 pt: the top of the symbol's box
/// (-8.4), less the dot's radius (1.4) and the gap of 1 (`dotY` in label.ts).
const DOT_Y: f64 = -10.8;
/// The radius of a radical dot at 12 pt (`DOT_RADIUS`).
const RADIUS: f64 = 1.4;

/// A mark the layout must hold: its role, anchor and position, the text and size of its one run,
/// and its box as `[x, y, width, height]`.
#[derive(Clone, Copy)]
struct MarkSpec {
    role: MarkRole,
    anchor: ChunkAnchor,
    x: f64,
    y: f64,
    text: &'static str,
    size: f64,
    bounds: [f64; 4],
}

/// The `?` of an unknown radical on a lone nitrogen at 12 pt in sans-serif. It starts at x 0.5 on
/// the dot row. Its box is the advance of `?` (0.59 of 7 pt) with the overhang (0.04 of 7 pt) at
/// each end, so it runs from 0.5 - 0.28 = 0.22 to 0.22 + 4.13 + 0.56 = 4.91 in x.
const QUESTION: MarkSpec = MarkSpec {
    role: MarkRole::Radical,
    anchor: ChunkAnchor::Start,
    x: 0.5,
    y: DOT_Y,
    text: "?",
    size: 7.0,
    bounds: [0.22, -15.7, 4.69, 9.8],
};

/// The attachment points `1,2` of a lone nitrogen at 12 pt in sans-serif: centred under the symbol,
/// at the bottom of its box (-8.4 + 16.8 = 8.4) plus 0.7 of 7 pt, so at 13.3.
const ATTACHED_12: MarkSpec = MarkSpec {
    role: MarkRole::Attachment,
    anchor: ChunkAnchor::Middle,
    x: 0.0,
    y: 13.3,
    text: "ap1,2",
    size: 7.0,
    bounds: [-9.835, 8.4, 19.67, 9.8],
};

/// The `?` of an unknown radical on the lone nitrogen, as the drawing writes it.
const QUESTION_TEXT: &str = r#"<text x="0.5" y="-10.8" text-anchor="start" dominant-baseline="central" xml:space="preserve"><tspan font-size="7" font-weight="400">?</tspan></text>"#;
/// The attachment points `1,2` of the lone nitrogen, as the drawing writes them.
const ATTACHED_TEXT: &str = r#"<text x="0" y="13.3" text-anchor="middle" dominant-baseline="central" xml:space="preserve"><tspan font-size="7" font-weight="400">ap1,2</tspan></text>"#;
/// The attachment point `1` of a nitrogen at 12 pt, as the drawing writes it.
const ATTACHED_ONE_TEXT: &str = r#"<text x="0" y="13.3" text-anchor="middle" dominant-baseline="central" xml:space="preserve"><tspan font-size="7" font-weight="400">ap1</tspan></text>"#;
/// The symbol `N` of the lone nitrogen at 12 pt in weight 500, as the drawing writes it.
const SYMBOL_TEXT: &str = r#"<text x="0" y="0" text-anchor="middle" dominant-baseline="central" xml:space="preserve"><tspan font-size="12" font-weight="500">N</tspan></text>"#;
/// The label group of a drawing in sans-serif, which holds the symbols, marks and dots of its atoms.
const LABEL_GROUP: &str = r##"<g fill="#000000" font-family="sans-serif">"##;

/// The circle of a doublet's dot, centred above the atom.
const DOUBLET_CIRCLE: &str = r#"<circle cx="0" cy="-10.8" r="1.4"/>"#;
/// The two filled dots of a singlet.
const SINGLET_LEFT: &str = r#"<circle cx="-2.4" cy="-10.8" r="1.4"/>"#;
const SINGLET_RIGHT: &str = r#"<circle cx="2.4" cy="-10.8" r="1.4"/>"#;
/// The two hollow dots of a triplet, which carry a stroke of round(1.4 * 3 / 7) = 0.6.
const TRIPLET_LEFT: &str =
    r##"<circle cx="-2.4" cy="-10.8" r="1.4" fill="none" stroke="#000000" stroke-width="0.6"/>"##;
const TRIPLET_RIGHT: &str =
    r##"<circle cx="2.4" cy="-10.8" r="1.4" fill="none" stroke="#000000" stroke-width="0.6"/>"##;
/// The filled dot of an unknown radical, at x -2.
const UNKNOWN_CIRCLE: &str = r#"<circle cx="-2" cy="-10.8" r="1.4"/>"#;

/// Sends one request to `application` and returns its reply.
fn call(
    application: &App,
    request_id: &str,
    operation: &str,
    parameters: Value,
) -> Result<Value, serde_json::Error> {
    let request = json!({
        "contract": 1,
        "request_id": request_id,
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    serde_json::to_value(application.execute(request.to_string().as_bytes()))
}

/// A new document with `commands` applied in one transaction, read back through the application.
fn build(commands: Value) -> Result<DocumentView, Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let application: App = Application::new(
        LocalCapabilities,
        FileDocumentRepository::new(directory.path()),
    );
    let created = call(&application, "create", "document.create", json!({}))?;
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or("document.create returns no id")?
        .to_owned();
    let reply = call(
        &application,
        "transaction",
        "document.transaction",
        json!({"document_id": id, "expected_revision": 0, "commands": commands}),
    )?;
    if reply["outcome"] != "ok" {
        return Err(format!("the transaction was refused: {reply}").into());
    }
    Ok(application.document(&id)?.document)
}

/// The SVG markup that `render_drawing` writes for `view`.
fn markup(view: &DocumentView) -> String {
    render_drawing(view).content
}

/// The label of atom `a1`, the first atom of the first instance, which every case here draws.
fn label_of(layout: &DrawingLayout) -> Result<&AtomLabel, Box<dyn Error>> {
    let instance = layout
        .instances
        .first()
        .ok_or("the drawing has no instance")?;
    let label = instance.labels.get("a1").ok_or("atom a1 has no label")?;
    Ok(label)
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < EPSILON
}

fn assert_close(what: &str, actual: f64, expected: f64) {
    assert!(
        close(actual, expected),
        "{what}: expected {expected}, got {actual}"
    );
}

/// Asserts that `actual` is the box `[x, y, width, height]`.
fn assert_box(what: &str, actual: LabelBox, expected: [f64; 4]) {
    let [x, y, width, height] = expected;
    assert_close(&format!("{what}, x"), actual.x, x);
    assert_close(&format!("{what}, y"), actual.y, y);
    assert_close(&format!("{what}, width"), actual.width, width);
    assert_close(&format!("{what}, height"), actual.height, height);
}

/// Asserts that `actual` is the box `built` multiplied by `factor` in every field, which is how a
/// label at another size scales its boxes.
fn assert_scaled_box(what: &str, actual: LabelBox, built: LabelBox, factor: f64) {
    assert_box(
        what,
        actual,
        [
            built.x * factor,
            built.y * factor,
            built.width * factor,
            built.height * factor,
        ],
    );
}

/// Asserts that the dots are `expected`, in order, with each centre, radius and hollowness.
fn assert_dots(what: &str, actual: &[LabelDot], expected: &[DotSpec]) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "{what}: the dot count, got {actual:?}"
    );
    for (index, (dot, spec)) in actual.iter().zip(expected).enumerate() {
        let (dx, dy, radius, hollow) = *spec;
        assert_close(&format!("{what}, dot {index}, dx"), dot.dx, dx);
        assert_close(&format!("{what}, dot {index}, dy"), dot.dy, dy);
        assert_close(&format!("{what}, dot {index}, radius"), dot.radius, radius);
        assert_eq!(dot.hollow, hollow, "{what}, dot {index}, hollow");
    }
}

/// Asserts that the marks are `expected`, in order.
fn assert_marks(what: &str, actual: &[LabelMark], expected: &[MarkSpec]) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "{what}: the mark count, got {actual:?}"
    );
    for (index, (mark, spec)) in actual.iter().zip(expected).enumerate() {
        assert_mark(&format!("{what}, mark {index}"), mark, *spec);
    }
}

/// Asserts that a mark has the role, anchor, position, one run of the text and size, weight 400
/// (the weight of a mark whatever the label's), no shift, and the box of `expected`.
fn assert_mark(what: &str, actual: &LabelMark, expected: MarkSpec) {
    assert_eq!(actual.role, expected.role, "{what}: role");
    assert_eq!(actual.anchor, expected.anchor, "{what}: anchor");
    assert_close(&format!("{what}, x"), actual.x, expected.x);
    assert_close(&format!("{what}, y"), actual.y, expected.y);
    let [run] = actual.runs.as_slice() else {
        panic!("{what}: a mark has one run, got {:?}", actual.runs);
    };
    assert_eq!(run.text, expected.text, "{what}: text");
    assert_close(&format!("{what}, run size"), run.size, expected.size);
    assert_close(&format!("{what}, run shift"), run.shift, 0.0);
    assert_eq!(run.weight, 400, "{what}: the weight of a mark");
    assert_box(&format!("{what}, box"), actual.bounds, expected.bounds);
}

/// The two ends of a vertical stroke, as `(the end nearer the origin, the other end)`. The
/// nitrogen sits at the origin, so its end is the one nearer zero.
fn ends_by_distance_from_origin(first: f64, second: f64) -> (f64, f64) {
    if first.abs() <= second.abs() {
        (first, second)
    } else {
        (second, first)
    }
}

/// One radical kind and what its label must hold: its dots, its marks and its label box.
struct KindCase {
    kind: &'static str,
    dots: &'static [DotSpec],
    marks: &'static [MarkSpec],
    bounds: [f64; 4],
}

/// Each radical kind lays out its dots on the dot row, with a singlet and a triplet having one dot
/// on each side of the atom. Only an unknown radical adds the `?`, and the label box grows to take
/// the dots and the mark. The chunk box, which is the symbol's, does not change.
#[test]
fn radical_kinds_lay_out_the_canvas_dots() -> TestResult {
    // The label box is the symbol's chunk box [-5.1, -8.4, 10.2, 16.8] grown by the dots (each
    // reaches 1.4 + 0.5 from its centre) and the `?` box, then padded by 1 on each side.
    let kinds = [
        KindCase {
            kind: "doublet",
            dots: &[(0.0, DOT_Y, RADIUS, false)],
            marks: &[],
            bounds: [-6.1, -13.7, 12.2, 23.1],
        },
        KindCase {
            kind: "singlet",
            dots: &[(-2.4, DOT_Y, RADIUS, false), (2.4, DOT_Y, RADIUS, false)],
            marks: &[],
            bounds: [-6.1, -13.7, 12.2, 23.1],
        },
        KindCase {
            kind: "triplet",
            dots: &[(-2.4, DOT_Y, RADIUS, true), (2.4, DOT_Y, RADIUS, true)],
            marks: &[],
            bounds: [-6.1, -13.7, 12.2, 23.1],
        },
        KindCase {
            kind: "unknown",
            dots: &[(-2.0, DOT_Y, RADIUS, false)],
            marks: &[QUESTION],
            bounds: [-6.1, -16.7, 12.2, 26.1],
        },
    ];
    for KindCase {
        kind,
        dots,
        marks,
        bounds,
    } in kinds
    {
        let view = build(json!([
            {"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "radical": kind}
        ]))?;
        let layout = layout_drawing(&view);
        let label = label_of(&layout)?;
        assert_dots(kind, &label.dots, dots);
        assert_marks(kind, &label.marks, marks);
        assert_box(
            &format!("{kind}: chunk box"),
            label.chunk_box,
            [-5.1, -8.4, 10.2, 16.8],
        );
        assert_box(&format!("{kind}: label box"), label.bounds, bounds);
    }
    Ok(())
}

/// The SVG writes each radical dot as a circle at the dot's centre: a doublet and an unknown
/// radical one filled circle, a singlet two, and a triplet two hollow rings. The unknown radical
/// adds its `?` as a text element.
#[test]
fn radical_kinds_write_circles() -> TestResult {
    let kinds: [(&str, usize, &[&str]); 4] = [
        ("doublet", 1, &[DOUBLET_CIRCLE]),
        ("singlet", 2, &[SINGLET_LEFT, SINGLET_RIGHT]),
        ("triplet", 2, &[TRIPLET_LEFT, TRIPLET_RIGHT]),
        ("unknown", 1, &[UNKNOWN_CIRCLE, QUESTION_TEXT]),
    ];
    for (kind, circles, lines) in kinds {
        let view = build(json!([
            {"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "radical": kind}
        ]))?;
        let svg = markup(&view);
        for &line in lines {
            assert!(svg.contains(line), "{kind}: the drawing lacks {line}");
        }
        assert_eq!(
            svg.matches("<circle").count(),
            circles,
            "{kind}: one circle per radical dot"
        );
    }
    Ok(())
}

/// Attachment points lay out one mark, `ap1,2`, centred under the symbol, with no dot. The label
/// box takes the mark, so it reaches down to 18.2 plus the padding.
#[test]
fn attachment_points_lay_out_one_mark_below_the_symbol() -> TestResult {
    let view = build(json!([
        {"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "attachment_points": [1, 2]}
    ]))?;
    let layout = layout_drawing(&view);
    let label = label_of(&layout)?;
    assert_dots("attachment points", &label.dots, &[]);
    assert_marks("attachment points", &label.marks, &[ATTACHED_12]);
    assert_box(
        "attachment points: chunk box",
        label.chunk_box,
        [-5.1, -8.4, 10.2, 16.8],
    );
    assert_box(
        "attachment points: label box",
        label.bounds,
        [-10.835, -9.4, 21.67, 28.6],
    );
    let svg = markup(&view);
    assert!(
        svg.contains(ATTACHED_TEXT),
        "the drawing lacks {ATTACHED_TEXT}"
    );
    Ok(())
}

/// The marks take the advances and overhang of the label font, so the boxes of `?` and `ap1,2`
/// differ by font, while the dots stay on the same row.
#[test]
fn marks_follow_each_label_font() -> TestResult {
    // Serif: `?` is 0.55 of 7 pt (3.85) with an overhang of 0.11 (0.77), so its box starts at
    // 0.5 - 0.77 = -0.27 and is 3.85 + 1.54 = 5.39 wide. `ap1,2` sums 0.61 + 0.66 + 0.33 + 0.65 +
    // 0.65 = 2.90, or 20.30, plus 1.54 of overhang. Monospace is 0.62 for every character with an
    // overhang of 0.04 (0.28): `?` is 4.34 wide and `ap1,2` 21.70.
    let fonts: [(&str, [f64; 4], [f64; 4]); 2] = [
        (
            "serif",
            [-0.27, -15.7, 5.39, 9.8],
            [-10.92, 8.4, 21.84, 9.8],
        ),
        (
            "monospace",
            [0.22, -15.7, 4.9, 9.8],
            [-11.13, 8.4, 22.26, 9.8],
        ),
    ];
    for (font, question_box, attachment_box) in fonts {
        let view = build(json!([
            {"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "radical": "unknown", "attachment_points": [1, 2]},
            {"op": "update_settings", "label_font": font}
        ]))?;
        let layout = layout_drawing(&view);
        let label = label_of(&layout)?;
        assert_dots(font, &label.dots, &[(-2.0, DOT_Y, RADIUS, false)]);
        let expected = [
            MarkSpec {
                bounds: question_box,
                ..QUESTION
            },
            MarkSpec {
                bounds: attachment_box,
                ..ATTACHED_12
            },
        ];
        assert_marks(font, &label.marks, &expected);
        let svg = markup(&view);
        let group = format!(r##"<g fill="#000000" font-family="{font}">"##);
        assert!(svg.contains(&group), "the drawing lacks {group}");
    }
    Ok(())
}

/// A label at 18 pt scales its dots and marks by 18 / 12 = 1.5: the radius, the centre, the run
/// size and the position, and every box, the label box included. The hollow stroke is
/// round(2.1 * 3 / 7) = 0.9.
#[test]
fn label_size_scales_dots_and_marks() -> TestResult {
    let atom = json!({"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "radical": "triplet", "attachment_points": [1]});
    let built = build(json!([atom.clone()]))?;
    let sized = build(json!([atom, {"op": "update_settings", "label_size_pt": 18}]))?;
    let built_layout = layout_drawing(&built);
    let built_label = label_of(&built_layout)?;
    let sized_layout = layout_drawing(&sized);
    let label = label_of(&sized_layout)?;

    assert_dots(
        "18 pt",
        &label.dots,
        &[(-3.6, -16.2, 2.1, true), (3.6, -16.2, 2.1, true)],
    );
    // The `ap1` at 18 pt: its run is 7 * 1.5 = 10.5, its anchor 13.3 * 1.5 = 19.95, and its box
    // is the 12 pt box scaled.
    let attachment = MarkSpec {
        y: 19.95,
        text: "ap1",
        size: 10.5,
        bounds: [-9.8175, 12.6, 19.635, 14.7],
        ..ATTACHED_12
    };
    assert_marks("18 pt", &label.marks, &[attachment]);

    let svg = markup(&sized);
    let hollow = r##"r="2.1" fill="none" stroke="#000000" stroke-width="0.9""##;
    assert!(svg.contains(hollow), "the drawing lacks {hollow}");
    assert!(
        svg.contains(r#"font-size="10.5""#),
        "the mark's run is 10.5 pt"
    );

    assert_scaled_box(
        "18 pt: chunk box",
        label.chunk_box,
        built_label.chunk_box,
        1.5,
    );
    assert_scaled_box("18 pt: label box", label.bounds, built_label.bounds, 1.5);
    for (mark, built_mark) in label.marks.iter().zip(&built_label.marks) {
        assert_scaled_box("18 pt: mark box", mark.bounds, built_mark.bounds, 1.5);
    }
    Ok(())
}

/// Inside the label group the symbol comes first, then the `?` mark, the attachment mark and the
/// dot, the order in which `AtomMark` in structure-canvas.tsx paints them.
#[test]
fn elements_follow_the_canvas_order() -> TestResult {
    let view = build(json!([
        {"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "radical": "unknown", "attachment_points": [1]}
    ]))?;
    let svg = markup(&view);
    let group = svg
        .find(LABEL_GROUP)
        .ok_or("the drawing has no label group")?;
    let rest = svg
        .get(group..)
        .ok_or("the label group does not start on a character boundary")?;
    let group_end = group + rest.find("</g>").ok_or("the label group is not closed")?;

    let mut previous = group;
    for (what, line) in [
        ("the symbol", SYMBOL_TEXT),
        ("the ? mark", QUESTION_TEXT),
        ("the attachment mark", ATTACHED_ONE_TEXT),
        ("the radical dot", UNKNOWN_CIRCLE),
    ] {
        let at = svg
            .find(line)
            .ok_or_else(|| format!("the drawing lacks {what}: {line}"))?;
        assert!(
            previous < at && at < group_end,
            "{what} must follow the element before it inside the label group, at {at}"
        );
        previous = at;
    }
    Ok(())
}

/// A bond keeps the label gap (1.4) plus half the 1.2 pt line (0.6) clear of a labelled atom's
/// box. The nitrogen's box reaches 9.4 above and below its centre without a state (the symbol's
/// 8.4 plus the padding of 1), 13.7 above with a doublet dot, and 19.2 below with an attachment
/// mark. The stroke therefore stops at 15.7, 11.4, 21.2 and 11.4 from the origin.
#[test]
fn bonds_are_trimmed_at_the_grown_box() -> TestResult {
    let cases: [(&str, Value, f64, f64); 4] = [
        (
            "a doublet, bond above",
            json!({"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "radical": "doublet"}),
            -30.0,
            -15.7,
        ),
        (
            "no state, bond above",
            json!({"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}}),
            -30.0,
            -11.4,
        ),
        (
            "an attachment point, bond below",
            json!({"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "attachment_points": [1]}),
            30.0,
            21.2,
        ),
        (
            "no state, bond below",
            json!({"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}}),
            30.0,
            11.4,
        ),
    ];
    for (what, nitrogen, partner_y, expected_end) in cases {
        let view = build(json!([
            nitrogen,
            {"op": "add_atom", "element": "C", "position": {"x": 0, "y": partner_y}, "bond_to": {"atom": "a1", "order": "single"}}
        ]))?;
        let layout = layout_drawing(&view);
        let instance = layout
            .instances
            .first()
            .ok_or("the drawing has no instance")?;
        let strokes = instance.bonds.get("b1").ok_or("bond b1 has no strokes")?;
        let [Stroke::Line { y1, y2, .. }] = strokes.as_slice() else {
            return Err(format!("{what}: bond b1 is one straight line, got {strokes:?}").into());
        };
        let (near, far) = ends_by_distance_from_origin(*y1, *y2);
        assert_close(
            &format!("{what}: the end at the nitrogen"),
            near,
            expected_end,
        );
        assert_close(&format!("{what}: the end at the carbon"), far, partner_y);
    }
    Ok(())
}

/// Stated hydrogens drawn on the left move the text chunk left of the symbol, but the dot and the
/// attachment mark stay centred on the symbol.
#[test]
fn hydrogens_on_the_left_keep_marks_on_the_symbol() -> TestResult {
    // The nitrogen's bond leans right, so its hydrogens go before the symbol. `H` is 0.74 of 12 pt
    // (8.88) and `2` is 0.65 of 8 pt (5.20), 14.08 together, so the chunk centres at -7.04.
    let view = build(json!([
        {"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "hydrogens": {"mode": "specified", "count": 2}, "radical": "doublet", "attachment_points": [2]},
        {"op": "add_atom", "element": "C", "position": {"x": 26, "y": 0}, "bond_to": {"atom": "a1", "order": "single"}}
    ]))?;
    let layout = layout_drawing(&view);
    let label = label_of(&layout)?;
    let texts: Vec<&str> = label.runs.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(
        texts,
        ["H", "2", "N"],
        "the stated hydrogens go before the symbol"
    );
    assert_close("hydrogens on the left: the text chunk's x", label.x, -7.04);
    assert_dots(
        "hydrogens on the left",
        &label.dots,
        &[(0.0, DOT_Y, RADIUS, false)],
    );
    // `ap2` is `a` 0.59, `p` 0.63 and `2` 0.65 of 7 pt, 13.09 together, with an overhang of 0.28
    // at each end. Its box is 13.65 wide and centred: -6.545 - 0.28 = -6.825.
    let attachment = MarkSpec {
        text: "ap2",
        bounds: [-6.825, 8.4, 13.65, 9.8],
        ..ATTACHED_12
    };
    assert_marks("hydrogens on the left", &label.marks, &[attachment]);
    Ok(())
}

/// An atom with no radical and no attachment point has no dots and no marks: its label box is its
/// chunk box grown by the padding, and its drawing has no circle.
#[test]
fn plain_atoms_have_no_dots_or_marks() -> TestResult {
    // A lone nitrogen reserves the chunk [-5.1, -8.4, 10.2, 16.8]. With three stated hydrogens and a
    // +1 charge, the runs N, H, 3 and + are 9.24 + 8.88 + 5.20 + 4.80 = 28.12 wide. The + is shifted
    // 5 pt up and reaches 10.6 above the baseline, and the 3 is shifted 4 pt down and reaches 9.6
    // below it, so the chunk is [-5.1, -10.6, 29.08, 20.2].
    let cases: [(&str, Value, [f64; 4], [f64; 4]); 2] = [
        (
            "a lone nitrogen",
            json!([{"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}}]),
            [-5.1, -8.4, 10.2, 16.8],
            [-6.1, -9.4, 12.2, 18.8],
        ),
        (
            "a nitrogen with three hydrogens and a +1 charge",
            json!([
                {"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "hydrogens": {"mode": "specified", "count": 3}},
                {"op": "update_atom", "atom": "a1", "charge": 1}
            ]),
            [-5.1, -10.6, 29.08, 20.2],
            [-6.1, -11.6, 31.08, 22.2],
        ),
    ];
    for (what, commands, chunk, bounds) in cases {
        let view = build(commands)?;
        let layout = layout_drawing(&view);
        let label = label_of(&layout)?;
        assert_dots(what, &label.dots, &[]);
        assert_marks(what, &label.marks, &[]);
        assert_box(&format!("{what}: chunk box"), label.chunk_box, chunk);
        assert_box(&format!("{what}: label box"), label.bounds, bounds);
        assert!(
            !markup(&view).contains("<circle"),
            "{what}: the drawing has no circle"
        );
    }
    Ok(())
}
