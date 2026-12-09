//! T3 R3b: an unstyled Et abbreviation display labelled `Et` is drawn as the web canvas draws it,
//! in the layout (`layout_drawing`), the SVG (`render_drawing`) and `render.scene`. Every other
//! display is drawn as its full graph and keeps its `abbreviation_display` loss. The documents are
//! the golden fixtures of `support/svg_goldens.rs`, built through the application as
//! `svg_render.rs` builds them. The expected values come from the label and display rules of
//! label.ts and abbreviation.ts, not from the implementation.

use std::error::Error;
use std::path::Path;

use chemifree_application::svg::{
    InstanceLayout, LabelBox, LabelRun, Point, Stroke, layout_drawing, render_drawing,
};
use chemifree_application::{Application, DocumentView};
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec};
use serde_json::{Value, json};

#[path = "support/svg_goldens.rs"]
mod svg_goldens;

use svg_goldens::{
    ethyl_display_commands, ethyl_display_mixed_commands, ethyl_display_serif_commands,
};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult = Result<(), Box<dyn Error>>;

/// The slack of the geometry checks, in pt.
const EPSILON: f64 = 1e-9;

/// One Et display that a plain-type fixture draws. Its anchor carries the Et label, its terminal
/// is hidden with the internal bond, and the boundary bond runs on to the rest of the graph.
struct DrawnDisplay {
    /// Names the fixture in the assertion messages.
    name: &'static str,
    /// The golden commands that build the document.
    commands: fn() -> Value,
    /// The atom that carries the Et label.
    anchor: &'static str,
    /// The atom that the display hides.
    terminal: &'static str,
    /// The bond from the anchor to the terminal, which is not drawn.
    internal: &'static str,
    /// The bond from the anchor to the rest of the graph, which is trimmed at the Et box.
    boundary: &'static str,
    /// The label size in pt, which the fixture's settings give.
    size: f64,
}

/// The plain-type fixtures: the default font at 12 pt, and serif at 18 pt.
fn drawn_displays() -> [DrawnDisplay; 2] {
    [
        DrawnDisplay {
            name: "ethyl-display",
            commands: ethyl_display_commands,
            anchor: "a3",
            terminal: "a4",
            internal: "b3",
            boundary: "b2",
            size: 12.0,
        },
        DrawnDisplay {
            name: "ethyl-display-serif",
            commands: ethyl_display_serif_commands,
            anchor: "a2",
            terminal: "a3",
            internal: "b2",
            boundary: "b1",
            size: 18.0,
        },
    ]
}

/// The settings edits that take the labels out of plain type, one edit each.
fn styled_edits() -> [Value; 5] {
    [
        json!({"op": "update_settings", "label_weight": "bold"}),
        json!({"op": "update_settings", "label_style": "italic"}),
        json!({"op": "update_settings", "label_underline": true}),
        json!({"op": "update_settings", "label_outline": true}),
        json!({"op": "update_settings", "label_shadow": true}),
    ]
}

/// An application that can export: `document.export` is not executable without a format codec.
fn exporting_app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
        .with_smiles_codec(OpenSmilesCodec)
}

/// Sends one request to `application` and returns its reply as JSON.
fn call(
    application: &App,
    request_id: &str,
    operation: &str,
    parameters: Value,
) -> Result<Value, Box<dyn Error>> {
    let request = json!({
        "contract": 1,
        "request_id": request_id,
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    let reply = serde_json::to_value(application.execute(request.to_string().as_bytes()))?;
    Ok(reply)
}

/// Creates a document in `application` and applies `commands` to it in one transaction, which must
/// succeed. Returns the document's id.
fn create_with(application: &App, commands: Value) -> Result<String, Box<dyn Error>> {
    let created = call(application, "create", "document.create", json!({}))?;
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or("document.create replied without a document id")?
        .to_owned();
    let parameters = json!({"document_id": id, "expected_revision": 0, "commands": commands});
    let reply = call(
        application,
        "transaction",
        "document.transaction",
        parameters,
    )?;
    if reply["outcome"] != "ok" {
        return Err(format!("the transaction was refused: {reply}").into());
    }
    Ok(id)
}

/// The document that `commands` build, read back through the application as `svg_render.rs` does.
fn build(commands: Value) -> Result<DocumentView, Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = create_with(&application, commands)?;
    Ok(application.document(&id)?.document)
}

/// The commands of the ethyl fixture with `edit` appended as one more command.
fn ethyl_commands_with(edit: &Value) -> Result<Value, Box<dyn Error>> {
    let mut commands = ethyl_display_commands();
    let list = commands
        .as_array_mut()
        .ok_or("the ethyl fixture is a list of commands")?;
    list.push(edit.clone());
    Ok(commands)
}

/// The reply of the SVG export of document `id`. `accepted` is the `loss_digest` of an earlier
/// refusal, which the caller repeats to accept the losses that refusal showed.
fn export_svg(
    application: &App,
    request_id: &str,
    id: &str,
    accepted: Option<&str>,
) -> Result<Value, Box<dyn Error>> {
    let mut parameters = json!({"format": "svg", "document_id": id});
    if let Some(digest) = accepted {
        parameters["accepted_losses"] = json!(digest);
    }
    call(application, request_id, "document.export", parameters)
}

/// The consent refusal of the SVG export of `id`, and the export that repeats its digest. The
/// accepted export returns its content: `ok`, or `partial` because it reports losses.
fn export_with_consent(application: &App, id: &str) -> Result<(Value, Value), Box<dyn Error>> {
    let refusal = export_svg(application, "refused-export", id, None)?;
    let diagnostic = &refusal["diagnostics"][0];
    if refusal["outcome"] != "error" || diagnostic["code"] != "loss_consent_required" {
        return Err(format!("the export did not ask for consent: {refusal}").into());
    }
    let digest = diagnostic["details"]["loss_digest"]
        .as_str()
        .ok_or("the consent refusal names no loss_digest")?;
    let accepted = export_svg(application, "accepted-export", id, Some(digest))?;
    if !matches!(accepted["outcome"].as_str(), Some("ok" | "partial")) {
        return Err(format!("the accepted export was refused: {accepted}").into());
    }
    Ok((refusal, accepted))
}

/// The features of the losses in `reply`'s `loss_report`, in the report's order.
fn loss_features(reply: &Value) -> Result<Vec<String>, Box<dyn Error>> {
    let rows = reply["loss_report"]
        .as_array()
        .ok_or("the reply has no loss_report")?;
    let mut features = Vec::new();
    for row in rows {
        let feature = row["feature"]
            .as_str()
            .ok_or("a reported loss names no feature")?;
        features.push(feature.to_owned());
    }
    Ok(features)
}

/// The row of `feature` in `reply`'s `loss_report`, when the report has one.
fn loss_row<'a>(reply: &'a Value, feature: &str) -> Option<&'a Value> {
    reply["loss_report"]
        .as_array()?
        .iter()
        .find(|row| row["feature"] == feature)
}

/// Whether the JSON array `values` holds the string `wanted`.
fn holds(values: &Value, wanted: &str) -> bool {
    values
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(wanted)))
}

/// The reply of `render.scene` for document `id`.
fn scene(application: &App, id: &str) -> Result<Value, Box<dyn Error>> {
    call(
        application,
        "scene",
        "render.scene",
        json!({"document_id": id}),
    )
}

/// The layout of the drawing's one instance, which the fixtures name `s1`.
fn instance_of(view: &DocumentView) -> Result<InstanceLayout, Box<dyn Error>> {
    let layout = layout_drawing(view);
    let instance = layout
        .instances
        .into_iter()
        .next()
        .ok_or("the drawing has no instance")?;
    Ok(instance)
}

/// The distance between two points, in pt.
fn distance(left: Point, right: Point) -> f64 {
    (left.x - right.x).hypot(left.y - right.y)
}

/// The points where a stroke ends: a line's two ends, a polyline's or polygon's vertices, the ends
/// of each stripe, and a wave's two ends.
fn stroke_ends(stroke: &Stroke) -> Vec<Point> {
    match stroke {
        Stroke::Line { x1, y1, x2, y2, .. } => {
            vec![Point { x: *x1, y: *y1 }, Point { x: *x2, y: *y2 }]
        }
        Stroke::Polyline { points } | Stroke::Polygon { points } => points.clone(),
        Stroke::Stripes { segments } => segments
            .iter()
            .flat_map(|(from, to)| [*from, *to])
            .collect(),
        Stroke::Wave { from, to, .. } => vec![*from, *to],
    }
}

/// The end of a bond's strokes that is nearest to `at`, when the bond has a stroke.
fn nearest_end(strokes: &[Stroke], at: Point) -> Option<Point> {
    strokes
        .iter()
        .flat_map(stroke_ends)
        .min_by(|left, right| distance(*left, at).total_cmp(&distance(*right, at)))
}

/// The box of an atom's label, with `bounds` relative to the atom, placed at `at`.
fn placed(bounds: LabelBox, at: Point) -> LabelBox {
    LabelBox {
        x: bounds.x + at.x,
        y: bounds.y + at.y,
        width: bounds.width,
        height: bounds.height,
    }
}

/// Whether `point` lies inside `bounds` by more than `EPSILON` on every side. A point on an edge or
/// outside the box is not inside it.
fn strictly_inside(point: Point, bounds: LabelBox) -> bool {
    let left = bounds.x + EPSILON;
    let right = bounds.x + bounds.width - EPSILON;
    let top = bounds.y + EPSILON;
    let bottom = bounds.y + bounds.height - EPSILON;
    point.x > left && point.x < right && point.y > top && point.y < bottom
}

/// Checks that the Et display of `display` is drawn at its anchor: the Et label in the table
/// branch's box, the terminal and the internal bond left out, the boundary bond trimmed at the Et
/// box, and one Et label in the SVG with the terminal outside its view box.
fn check_drawn_display(display: &DrawnDisplay) -> TestResult {
    let name = display.name;
    let size = display.size;
    let view = build((display.commands)())?;
    let instance = instance_of(&view)?;

    let label = instance
        .labels
        .get(display.anchor)
        .ok_or_else(|| format!("{name}: the anchor {} carries no label", display.anchor))?;
    assert_eq!(
        label.runs,
        [LabelRun {
            text: "Et".to_owned(),
            size,
            shift: 0.0,
            weight: 500,
        }],
        "{name}: the anchor's label is one Et run at the label size"
    );
    assert_eq!(label.x, 0.0, "{name}: the Et text is centred on the anchor");
    assert!(
        label.marks.is_empty(),
        "{name}: an Et label has no marks, got {:?}",
        label.marks
    );
    assert!(
        label.dots.is_empty(),
        "{name}: an Et label has no radical dots, got {:?}",
        label.dots
    );
    assert_eq!(
        label.chunk_box, label.bounds,
        "{name}: the Et box has no padding beyond its text"
    );
    assert_eq!(
        label.bounds.y,
        -size * 0.65,
        "{name}: the box reaches 0.65 of the label size above the anchor"
    );
    assert_eq!(
        label.bounds.height,
        size * 1.3,
        "{name}: the box is 1.3 of the label size tall"
    );
    let width = label.bounds.width - 2.0;
    assert!(
        width > 0.0,
        "{name}: the Et advance is positive, got {width}"
    );
    assert!(
        (label.bounds.x - (-width / 2.0 - 1.0)).abs() < EPSILON,
        "{name}: the box is the Et advance plus 1 pt each side, centred, got x {}",
        label.bounds.x
    );

    assert!(
        instance.atoms.contains_key(display.anchor),
        "{name}: the anchor is drawn"
    );
    assert!(
        !instance.atoms.contains_key(display.terminal),
        "{name}: the terminal is not drawn"
    );
    assert!(
        !instance.labels.contains_key(display.terminal),
        "{name}: the terminal carries no label"
    );
    assert!(
        !instance.bonds.contains_key(display.internal),
        "{name}: the bond from the anchor to the terminal is not drawn"
    );

    let strokes = instance.bonds.get(display.boundary).ok_or_else(|| {
        format!(
            "{name}: the boundary bond {} is not drawn",
            display.boundary
        )
    })?;
    assert!(!strokes.is_empty(), "{name}: the boundary bond has strokes");
    let anchor = instance
        .atoms
        .get(display.anchor)
        .copied()
        .ok_or_else(|| format!("{name}: the anchor has no point"))?;
    let end = nearest_end(strokes, anchor)
        .ok_or_else(|| format!("{name}: the boundary bond has no end"))?;
    assert!(
        distance(end, anchor) > EPSILON,
        "{name}: the boundary bond ends at the anchor, so it is not trimmed, end {end:?}"
    );
    let box_at_anchor = placed(label.bounds, anchor);
    assert!(
        !strictly_inside(end, box_at_anchor),
        "{name}: the boundary bond ends inside the Et box, end {end:?}, box {box_at_anchor:?}"
    );

    let drawing = render_drawing(&view);
    assert_eq!(
        drawing.content.matches(">Et</tspan>").count(),
        1,
        "{name}: exactly one Et label is written"
    );
    let terminal = view
        .atoms
        .iter()
        .find(|atom| atom.id == display.terminal)
        .ok_or_else(|| format!("{name}: the terminal atom is missing"))?;
    let terminal_x = terminal.position.x;
    assert!(
        drawing.view_box.x + drawing.view_box.width < terminal_x,
        "{name}: the view box {:?} reaches the hidden terminal at x {terminal_x}",
        drawing.view_box
    );
    Ok(())
}

#[test]
fn a_plain_et_display_draws_et_at_its_anchor() -> TestResult {
    for display in drawn_displays() {
        check_drawn_display(&display)?;
    }
    Ok(())
}

/// Checks that the Et display of the ethyl fixture is not drawn under the label style `edit`: the
/// layout and the SVG are those of the full graph, and the export's loss names the undrawn display.
fn check_undrawn_under(edit: &Value) -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = create_with(&application, ethyl_commands_with(edit)?)?;
    let view = application.document(&id)?.document;
    let mut full = view.clone();
    full.abbreviations.clear();
    assert_eq!(
        layout_drawing(&view),
        layout_drawing(&full),
        "{edit}: a styled Et display is laid out as the full graph"
    );
    assert_eq!(
        render_drawing(&view).content,
        render_drawing(&full).content,
        "{edit}: a styled Et display is drawn as the full graph"
    );

    let (refusal, accepted) = export_with_consent(&application, &id)?;
    assert!(
        holds(
            &refusal["diagnostics"][0]["details"]["features"],
            "abbreviation_display"
        ),
        "{edit}: the refusal asks consent for abbreviation_display: {refusal}"
    );
    let row = loss_row(&accepted, "abbreviation_display")
        .ok_or_else(|| format!("{edit}: the export reports no abbreviation_display loss"))?;
    assert_eq!(
        row["source_path"], "document.abbreviations[s1:a3]",
        "{edit}: the loss names the undrawn display"
    );
    Ok(())
}

#[test]
fn an_et_display_under_each_label_style_is_not_drawn() -> TestResult {
    for edit in styled_edits() {
        check_undrawn_under(&edit)?;
    }
    Ok(())
}

#[test]
fn only_the_plain_et_display_of_a_mixed_document_is_drawn() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = create_with(&application, ethyl_display_mixed_commands())?;
    let view = application.document(&id)?.document;
    let instance = instance_of(&view)?;

    for atom in ["a1", "a2", "a4", "a5", "a6", "a7", "a8", "a9", "a10"] {
        assert!(instance.atoms.contains_key(atom), "{atom} is drawn");
    }
    assert!(
        !instance.atoms.contains_key("a3"),
        "the terminal of the drawn Et display is not drawn"
    );
    for bond in ["b1", "b3", "b4", "b5", "b6", "b7"] {
        assert!(instance.bonds.contains_key(bond), "{bond} is drawn");
    }
    assert!(
        !instance.bonds.contains_key("b2"),
        "the bond to the hidden terminal is not drawn"
    );
    let anchor_label = instance
        .labels
        .get("a2")
        .ok_or("the drawn Et anchor a2 carries no label")?;
    let texts: Vec<&str> = anchor_label
        .runs
        .iter()
        .map(|run| run.text.as_str())
        .collect();
    assert_eq!(texts, ["Et"], "a2 is labelled Et");
    for label in instance.labels.values() {
        for run in &label.runs {
            assert!(
                run.text != "Ethyl" && run.text != "iPr",
                "no undrawn display's label is drawn, got {:?}",
                run.text
            );
        }
    }

    let mut only_et = view.clone();
    only_et
        .abbreviations
        .retain(|display| display.anchor == "a2");
    only_et.fragment_displays.clear();
    assert_eq!(
        layout_drawing(&view),
        layout_drawing(&only_et),
        "the mixed document lays out as its drawn Et display alone"
    );

    let (refusal, accepted) = export_with_consent(&application, &id)?;
    assert!(
        holds(
            &refusal["diagnostics"][0]["details"]["features"],
            "abbreviation_display"
        ),
        "the refusal asks consent for the undrawn displays: {refusal}"
    );
    let row = loss_row(&accepted, "abbreviation_display")
        .ok_or("the export reports no abbreviation_display loss")?;
    assert_eq!(
        row["source_path"], "document.abbreviations[s1:a5] / document.fragment_displays[s1:a8]",
        "the undrawn Ethyl display and the fragment display are listed, the drawn Et is not"
    );
    let reply = scene(&application, &id)?;
    assert!(
        holds(&reply["result"]["not_laid_out"], "abbreviation_display"),
        "render.scene lists abbreviation_display as not laid out: {reply}"
    );
    Ok(())
}

/// Checks that a document whose display is drawn reports no display loss: the export's only loss is
/// the graph as data, and render.scene leaves nothing out of its layout.
fn check_no_display_loss(display: &DrawnDisplay) -> TestResult {
    let name = display.name;
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = create_with(&application, (display.commands)())?;
    let exported = export_svg(&application, "export", &id, None)?;
    assert!(
        matches!(exported["outcome"].as_str(), Some("ok" | "partial")),
        "{name}: a drawing whose displays are all drawn asks no consent: {exported}"
    );
    assert_eq!(
        loss_features(&exported)?,
        ["chemical_graph"],
        "{name}: the export's only loss is the graph as data"
    );
    assert_eq!(
        exported["model_id"], "chemifree-svg-11",
        "{name}: the export names its markup version"
    );
    let reply = scene(&application, &id)?;
    assert_eq!(
        reply["result"]["not_laid_out"],
        json!([]),
        "{name}: render.scene leaves no loss out of the layout"
    );
    assert_eq!(
        reply["result"]["model"], "chemifree-scene-10",
        "{name}: the layout names its scene version"
    );
    Ok(())
}

#[test]
fn a_document_whose_displays_are_all_drawn_reports_no_display_loss() -> TestResult {
    for display in drawn_displays() {
        check_no_display_loss(&display)?;
    }
    Ok(())
}
