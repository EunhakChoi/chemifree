//! The label marks of the SVG export and of `render.scene` (T3 step R3a). A radical's dots, the `?`
//! of an unknown radical and the attachment-point mark are laid out as `label.ts` lays them out:
//! `render.scene` carries them as each label's `dots` and `marks` under its own model, the export
//! draws them without asking for consent, and a label without them keeps both lists empty.

use std::error::Error;
use std::path::Path;

use chemifree_application::Application;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec};
use serde_json::{Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
type TestResult = Result<(), Box<dyn Error>>;

/// The distance within which a laid-out number matches its expected value. The expected values are
/// the `label.ts` numbers at the default label size of 12 pt, so only float rounding separates them.
const TOLERANCE: f64 = 1e-9;

/// An application with the PNG decoder that the image commands need, and no format codec.
fn app(directory: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(directory))
        .with_image_decoder(EmbeddedPngDecoder)
}

/// `app` with the SMILES codec connected, which makes `document.export` executable.
fn exporting_app(directory: &Path) -> App {
    app(directory).with_smiles_codec(OpenSmilesCodec)
}

/// Sends one request and returns its reply as JSON.
fn call(application: &App, request_id: &str, operation: &str, parameters: Value) -> Value {
    let request = json!({
        "contract": 1,
        "request_id": request_id,
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters,
    });
    match serde_json::to_value(application.execute(request.to_string().as_bytes())) {
        Ok(reply) => reply,
        Err(error) => panic!("the reply to {operation} is not JSON: {error}"),
    }
}

/// Creates an empty document and returns its id.
fn create(application: &App) -> Result<String, Box<dyn Error>> {
    let created = call(application, "create", "document.create", json!({}));
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or("document.create replied without a document id")?;
    Ok(id.to_owned())
}

/// Applies `commands` to the document `id` in one transaction, which must succeed.
fn transact(application: &App, id: &str, commands: Value) {
    let parameters = json!({"document_id": id, "expected_revision": 0, "commands": commands});
    let reply = call(
        application,
        "transaction",
        "document.transaction",
        parameters,
    );
    assert_eq!(reply["outcome"], "ok", "{reply}");
}

/// The reply of `render.scene` for `id`.
fn scene(application: &App, request_id: &str, id: &str) -> Value {
    call(
        application,
        request_id,
        "render.scene",
        json!({"document_id": id}),
    )
}

/// The reply of an SVG export of `id` that accepts no losses.
fn export(application: &App, request_id: &str, id: &str) -> Value {
    let parameters = json!({"format": "svg", "document_id": id});
    call(application, request_id, "document.export", parameters)
}

/// The label of atom `a1` in the first instance of a `render.scene` reply.
fn first_label(reply: &Value) -> &Value {
    &reply["result"]["layout"]["instances"][0]["labels"]["a1"]
}

/// The keys of the JSON object `value`, sorted.
fn sorted_keys(value: &Value) -> Result<Vec<String>, Box<dyn Error>> {
    let object = value.as_object().ok_or("the value is not a JSON object")?;
    let mut keys: Vec<String> = object.keys().cloned().collect();
    keys.sort_unstable();
    Ok(keys)
}

/// The one item of the JSON list `value`; `what` names the list in the error.
fn sole_item<'a>(value: &'a Value, what: &str) -> Result<&'a Value, Box<dyn Error>> {
    let list = value
        .as_array()
        .ok_or_else(|| format!("{what} is not a list: {value}"))?;
    match list.as_slice() {
        [item] => Ok(item),
        _ => Err(format!("{what} holds {} items, not one: {value}", list.len()).into()),
    }
}

/// Asserts that `actual` is a number within `TOLERANCE` of `expected`; `context` names the value.
fn assert_number(actual: &Value, expected: f64, context: &str) -> TestResult {
    let number = actual
        .as_f64()
        .ok_or_else(|| format!("{context} is not a number: {actual}"))?;
    assert!(
        (number - expected).abs() <= TOLERANCE,
        "{context} is {number}, expected {expected}"
    );
    Ok(())
}

/// The circle elements of the SVG `content`, each as its text up to the closing `/>`.
fn circle_elements(content: &str) -> Vec<&str> {
    content
        .split("<circle")
        .skip(1)
        .map(|rest| rest.split("/>").next().unwrap_or(rest))
        .collect()
}

/// A nitrogen with the radical `radical` and attachment points 1 and 2, bonded to a carbon on its
/// right.
fn radical_and_attachment_commands(radical: &str) -> Value {
    json!([
        {"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0},
         "radical": radical, "attachment_points": [1, 2]},
        {"op": "add_atom", "element": "C", "position": {"x": 26, "y": 0},
         "bond_to": {"atom": "a1", "order": "single"}},
    ])
}

/// Each radical kind draws the dots that `label.ts` draws: a doublet one solid dot, a singlet a pair
/// of solid dots, a triplet a pair of hollow dots, and an unknown radical one solid dot with its `?`.
/// The attachment points draw one `ap` mark. The export asks for no consent for any of them, and its
/// only loss is the chemical graph.
#[test]
fn radical_and_attachment_export_needs_no_consent() -> TestResult {
    // The radical, its circles, how many of them are hollow, and whether its `?` is drawn.
    let kinds: [(&str, usize, usize, bool); 4] = [
        ("doublet", 1, 0, false),
        ("singlet", 2, 0, false),
        ("triplet", 2, 2, false),
        ("unknown", 1, 0, true),
    ];
    for (radical, circles, hollow, question_mark) in kinds {
        let directory = tempfile::tempdir()?;
        let application = exporting_app(directory.path());
        let id = create(&application)?;
        transact(&application, &id, radical_and_attachment_commands(radical));
        let reply = export(&application, "export", &id);
        assert_eq!(reply["outcome"], "partial", "{radical}: {reply}");
        assert_eq!(reply["model_id"], "chemifree-svg-11", "{radical}: {reply}");

        let mut features = Vec::new();
        let losses = reply["loss_report"]
            .as_array()
            .ok_or("the export reply has no loss_report")?;
        for loss in losses {
            features.push(
                loss["feature"]
                    .as_str()
                    .ok_or("a reported loss names no feature")?,
            );
        }
        assert_eq!(features, ["chemical_graph"], "{radical}: {reply}");

        let content = reply["result"]["content"]
            .as_str()
            .ok_or("the export reply has no SVG content")?;
        let circle_list = circle_elements(content);
        let hollow_count = circle_list
            .iter()
            .filter(|circle| circle.contains("fill=\"none\""))
            .count();
        assert_eq!(
            circle_list.len(),
            circles,
            "{radical}: one circle per radical dot"
        );
        assert_eq!(hollow_count, hollow, "{radical}: hollow circles");
        assert_eq!(
            content.matches(">ap1,2</tspan>").count(),
            1,
            "{radical}: one attachment-point mark"
        );
        assert_eq!(
            content.matches(">?</tspan>").count(),
            usize::from(question_mark),
            "{radical}: the unknown radical's ?"
        );
    }
    Ok(())
}

/// `render.scene` lays out the doublet's dot above the symbol and the attachment-point mark below it,
/// under the scene model, with no unlaid-out loss and no loss report.
#[test]
fn render_scene_carries_dots_and_marks() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = create(&application)?;
    transact(
        &application,
        &id,
        radical_and_attachment_commands("doublet"),
    );
    let reply = scene(&application, "scene", &id);
    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(reply["model_id"], "chemifree-scene-10", "{reply}");
    assert_eq!(reply["result"]["model"], "chemifree-scene-10", "{reply}");
    assert_eq!(reply["result"]["not_laid_out"], json!([]), "{reply}");
    assert_eq!(reply["loss_report"], json!([]), "{reply}");

    let label = first_label(&reply);
    assert_eq!(
        sorted_keys(label)?,
        ["box", "chunkBox", "dots", "marks", "runs", "x"],
        "{reply}"
    );

    let dot = sole_item(&label["dots"], "the doublet's dots")?;
    assert_eq!(
        sorted_keys(dot)?,
        ["dx", "dy", "hollow", "radius"],
        "{reply}"
    );
    assert_number(&dot["dx"], 0.0, "the doublet dot's dx")?;
    assert_number(&dot["dy"], -10.8, "the doublet dot's dy")?;
    assert_number(&dot["radius"], 1.4, "the dot radius")?;
    assert_eq!(dot["hollow"], json!(false), "{reply}");

    let mark = sole_item(&label["marks"], "the attachment label's marks")?;
    assert_eq!(
        sorted_keys(mark)?,
        ["anchor", "box", "role", "runs", "x", "y"],
        "{reply}"
    );
    assert_eq!(mark["role"], "attachment", "{reply}");
    assert_eq!(mark["anchor"], "middle", "{reply}");
    assert_number(&mark["x"], 0.0, "the attachment mark's x")?;
    assert_number(
        &mark["y"],
        13.3,
        "the attachment mark's y, the symbol's bottom 8.4 plus 0.7 x 7",
    )?;

    let run = sole_item(&mark["runs"], "the attachment mark's runs")?;
    assert_eq!(
        sorted_keys(run)?,
        ["shift", "size", "text", "weight"],
        "{reply}"
    );
    assert_eq!(run["text"], "ap1,2", "{reply}");
    assert_number(&run["size"], 7.0, "the attachment mark's size")?;
    assert_number(&run["shift"], 0.0, "the attachment mark's shift")?;
    assert_eq!(run["weight"], 400, "{reply}");
    Ok(())
}

/// A lone nitrogen with an unknown radical: its `?` is anchored at the start, half a unit right of
/// the atom and on the row of its one dot, which sits two units left of the atom.
#[test]
fn unknown_radical_mark_is_serialized_with_start_anchor() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = create(&application)?;
    let commands = json!([
        {"op": "add_atom", "element": "N", "position": {"x": 0, "y": 0}, "radical": "unknown"}
    ]);
    transact(&application, &id, commands);
    let reply = scene(&application, "scene", &id);
    assert_eq!(reply["outcome"], "ok", "{reply}");

    let label = first_label(&reply);
    let dot = sole_item(&label["dots"], "the unknown radical's dots")?;
    assert_number(&dot["dx"], -2.0, "the unknown radical's dot dx")?;
    assert_eq!(dot["hollow"], json!(false), "{reply}");
    let mark = sole_item(&label["marks"], "the unknown radical's marks")?;
    assert_eq!(mark["role"], "radical", "{reply}");
    assert_eq!(mark["anchor"], "start", "{reply}");
    assert_number(&mark["x"], 0.5, "the ? mark's x")?;
    let dot_row = dot["dy"].as_f64().ok_or("the dot has no dy")?;
    assert_number(&mark["y"], dot_row, "the ? mark's y, which is the dot row")?;
    let run = sole_item(&mark["runs"], "the ? mark's runs")?;
    assert_eq!(run["text"], "?", "{reply}");
    Ok(())
}

/// `render.scene` and the SVG export of one drawing with a radical and attachment points report the
/// same view box.
#[test]
fn scene_and_export_share_the_view_box() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = create(&application)?;
    transact(
        &application,
        &id,
        radical_and_attachment_commands("doublet"),
    );
    let scene_reply = scene(&application, "scene", &id);
    let export_reply = export(&application, "export", &id);
    assert_eq!(scene_reply["outcome"], "ok", "{scene_reply}");
    assert_eq!(export_reply["outcome"], "partial", "{export_reply}");

    let view_box = &scene_reply["result"]["view_box"];
    assert_eq!(
        view_box, &export_reply["result"]["view_box"],
        "render.scene and the SVG export disagree on the view box"
    );
    let width = view_box["width"]
        .as_f64()
        .ok_or("the view box has no width")?;
    assert!(
        width > 0.0,
        "the view box of a drawn label has no width: {view_box}"
    );
    Ok(())
}

/// A label of an atom without a radical or an attachment point keeps the same keys, and its `dots`
/// and `marks` are empty lists.
#[test]
fn plain_labels_serialize_empty_dots_and_marks() -> TestResult {
    let directory = tempfile::tempdir()?;
    let application = exporting_app(directory.path());
    let id = create(&application)?;
    let commands = json!([
        {"op": "add_atom", "element": "O", "position": {"x": 0, "y": 0}}
    ]);
    transact(&application, &id, commands);
    let reply = scene(&application, "scene", &id);
    assert_eq!(reply["outcome"], "ok", "{reply}");

    let label = first_label(&reply);
    assert_eq!(
        sorted_keys(label)?,
        ["box", "chunkBox", "dots", "marks", "runs", "x"],
        "{reply}"
    );
    assert_eq!(label["dots"], json!([]), "{reply}");
    assert_eq!(label["marks"], json!([]), "{reply}");
    Ok(())
}
