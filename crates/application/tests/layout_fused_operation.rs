//! The fused ring layout through the application (P43 S3). An ortho-fused system of regular rings
//! previews as one ring-system unit, with a row per ring that names its system, kind and peel
//! index, and applies as one undoable edit whose undo restores every position bit for bit. A
//! system that the layout cannot place, a bridged block or a cage whose rings are not regular, is
//! refused in preview and in apply and changes nothing. A coordinate-free SMILES import of
//! naphthalene is laid out at the bond length without an uncovered loss.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use chemifree_application::Application;
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec, V2000Codec};
use serde_json::{Value, json};

type App = Application<LocalCapabilities, FileDocumentRepository>;
/// The result of a test or helper, so that a failed read is an error rather than a panic.
type TestResult<T = ()> = Result<T, Box<dyn Error>>;
/// The stored positions of a document as bit patterns, so that a change in the last bit shows.
type Bits = BTreeMap<String, [u64; 2]>;

/// The model that the preview and apply replies name.
const MODEL_ID: &str = "chemifree-chain-layout-3";
/// The message of the `layout_not_implemented` diagnostic, which names what stays unsupported.
const NOT_IMPLEMENTED_MESSAGE: &str = "Bridged and spiro ring layout, central-atom ring reduction, \
    rings of more than 12 atoms, templates, scoring and search, and collision resolution are not \
    implemented.";
/// The bond length of the layout in pt: every bond of a laid-out ring or chain is this long.
const BOND_LENGTH_PT: f64 = 30.0;
/// The tolerance in pt of a bond length against `BOND_LENGTH_PT`.
const BOND_TOLERANCE_PT: f64 = 1e-6;
/// The tolerance in pt of a committed position against the position that the preview proposed.
const COMMIT_TOLERANCE_PT: f64 = 1e-9;

fn new_app(directory: &tempfile::TempDir) -> App {
    Application::new(
        LocalCapabilities,
        FileDocumentRepository::new(directory.path()),
    )
}

/// An application over its own directory that also reads the SMILES, V2000 and interchange codecs.
fn smiles_app(directory: &tempfile::TempDir) -> App {
    new_app(directory)
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
}

/// The reply to the request `request_id` for `operation` with `parameters`. No two calls of one
/// application may share a request ID, so every call names its own.
fn call(app: &App, request_id: &str, operation: &str, parameters: Value) -> TestResult<Value> {
    let request = json!({"contract": 1, "request_id": request_id, "profile": "preserve-semantics", "operation": operation, "parameters": parameters});
    Ok(serde_json::to_value(
        app.execute(request.to_string().as_bytes()),
    )?)
}

/// Creates a document titled `title`, applies `commands` to it at revision 0, and returns its ID.
fn draw(app: &App, title: &str, commands: Value) -> TestResult<String> {
    let id = app.create_document(None, Some(title))?.document.id;
    let reply = call(
        app,
        "draw",
        "document.transaction",
        json!({"document_id": id, "expected_revision": 0, "commands": commands}),
    )?;
    assert_eq!(reply["outcome"], "ok", "{title}: {reply}");
    Ok(id)
}

/// Carbons a1 to a{count} in a row 30 pt apart, then one single bond for each pair of 1-based
/// serials in `singles` and one triple bond for each pair in `triples`.
fn carbons(count: usize, singles: &[(usize, usize)], triples: &[(usize, usize)]) -> Value {
    let mut commands: Vec<Value> = (0..count)
        .map(|index| json!({"op": "add_atom", "element": "C", "position": {"x": 30 * index, "y": 0}}))
        .collect();
    commands.extend(bonds(singles, "single"));
    commands.extend(bonds(triples, "triple"));
    Value::Array(commands)
}

/// The `add_bond` commands for the pairs of 1-based serials in `pairs`, each of order `order`.
fn bonds(pairs: &[(usize, usize)], order: &str) -> Vec<Value> {
    pairs
        .iter()
        .map(|&(begin, end)| json!({"op": "add_bond", "begin": format!("${}", begin - 1), "end": format!("${}", end - 1), "order": order}))
        .collect()
}

/// The bonds of naphthalene with its carbons numbered 1 to 10, shifted by `offset`: the ring of
/// carbons 1, 2, 3, 4, 9 and 10 and the ring of 4 to 9, which share the bond 4-9. Carbon 10 is an
/// alpha carbon, bonded to the fusion carbon 9.
fn naphthalene(offset: usize) -> Vec<(usize, usize)> {
    [
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 8),
        (8, 9),
        (9, 4),
        (9, 10),
        (10, 1),
    ]
    .into_iter()
    .map(|(begin, end)| (begin + offset, end + offset))
    .collect()
}

/// The bonds of 1-methylnaphthalene: naphthalene with the methyl carbon 11 on the alpha carbon 10.
fn methylnaphthalene() -> Vec<(usize, usize)> {
    let mut bonds = naphthalene(0);
    bonds.push((10, 11));
    bonds
}

/// The atom ID of the 1-based serial `serial`, which the drawing gives the `serial`-th carbon.
fn atom(serial: usize) -> String {
    format!("a{serial}")
}

/// The atom IDs a1 to a{count}, in ascending order.
fn atom_ids(count: usize) -> Vec<String> {
    (1..=count).map(atom).collect()
}

/// The atom IDs of the carbons `serials`, each shifted by `offset`.
fn atom_set(serials: &[usize], offset: usize) -> BTreeSet<String> {
    serials.iter().map(|serial| atom(serial + offset)).collect()
}

/// The two rings of the naphthalene of `naphthalene(offset)`, as sets of atom IDs.
fn naphthalene_rings(offset: usize) -> [BTreeSet<String>; 2] {
    [
        atom_set(&[1, 2, 3, 4, 9, 10], offset),
        atom_set(&[4, 5, 6, 7, 8, 9], offset),
    ]
}

/// The parameters of a preview of `atoms` in document `id`, with the default scope.
fn preview_parameters(id: &str, atoms: &[String]) -> Value {
    json!({"document_id": id, "mode": "preview", "selection": {"atoms": atoms}})
}

/// The parameters of an apply of `atoms` in document `id` at `expected_revision`, with the default
/// scope.
fn apply_parameters(id: &str, expected_revision: u64, atoms: &[String]) -> Value {
    json!({"document_id": id, "mode": "apply", "expected_revision": expected_revision, "selection": {"atoms": atoms}})
}

/// The diagnostic of `reply` with `code`.
fn diagnostic<'a>(reply: &'a Value, code: &str) -> TestResult<&'a Value> {
    reply["diagnostics"]
        .as_array()
        .and_then(|list| list.iter().find(|diagnostic| diagnostic["code"] == code))
        .ok_or_else(|| format!("{code} is not among the diagnostics: {reply}").into())
}

/// The feature names of the loss report of `reply`, in report order.
fn features(reply: &Value) -> Vec<&str> {
    reply["loss_report"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|loss| loss["feature"].as_str())
        .collect()
}

/// A ring row of a placed component, as its reply names it.
struct RingRow {
    system: u64,
    kind: String,
    peel_index: u64,
    atoms: BTreeSet<String>,
}

/// The ring rows of the placed `component` of a successful preview.
fn ring_rows(component: &Value) -> TestResult<Vec<RingRow>> {
    let rows = component["rings"]
        .as_array()
        .ok_or_else(|| format!("the component has no ring rows: {component}"))?;
    rows.iter()
        .map(|row| -> TestResult<RingRow> {
            Ok(RingRow {
                system: serde_json::from_value(row["system"].clone())?,
                kind: serde_json::from_value(row["kind"].clone())?,
                peel_index: serde_json::from_value(row["peel_index"].clone())?,
                atoms: serde_json::from_value(row["atoms"].clone())?,
            })
        })
        .collect()
}

/// The `[x, y]` of a coordinate object.
fn point(value: &Value) -> TestResult<[f64; 2]> {
    Ok([number(&value["x"])?, number(&value["y"])?])
}

fn number(value: &Value) -> TestResult<f64> {
    value
        .as_f64()
        .ok_or_else(|| format!("{value} is not a coordinate").into())
}

/// The `side` position, `before` or `after`, of every atom of the placements of a successful
/// preview `reply`, by atom ID.
fn placements(reply: &Value, side: &str) -> TestResult<BTreeMap<String, [f64; 2]>> {
    let entries = reply["result"]["positions"]
        .as_array()
        .ok_or_else(|| format!("the reply has no positions: {reply}"))?;
    entries
        .iter()
        .map(|entry| -> TestResult<(String, [f64; 2])> {
            let id = entry["atom"]
                .as_str()
                .ok_or_else(|| format!("a placement has no atom: {entry}"))?;
            Ok((id.to_owned(), point(&entry[side])?))
        })
        .collect()
}

/// The stored positions of document `id`, by atom ID.
fn stored_points(app: &App, id: &str) -> TestResult<BTreeMap<String, [f64; 2]>> {
    let document = app.document(id)?.document;
    Ok(document
        .atoms
        .into_iter()
        .map(|atom| (atom.id, [atom.position.x, atom.position.y]))
        .collect())
}

/// The stored positions of document `id` as bit patterns, by atom ID.
fn stored_bits(app: &App, id: &str) -> TestResult<Bits> {
    Ok(stored_points(app, id)?
        .into_iter()
        .map(|(atom, [x, y])| (atom, [x.to_bits(), y.to_bits()]))
        .collect())
}

/// The position of the atom `id` in `placed`.
fn placement(placed: &BTreeMap<String, [f64; 2]>, id: &str) -> TestResult<[f64; 2]> {
    placed
        .get(id)
        .copied()
        .ok_or_else(|| format!("{id} has no placement").into())
}

/// Asserts that the atoms `begin` and `end` of `placed` are one bond length apart.
fn assert_bond_length(placed: &BTreeMap<String, [f64; 2]>, begin: &str, end: &str) -> TestResult {
    let [x1, y1] = placement(placed, begin)?;
    let [x2, y2] = placement(placed, end)?;
    let length = (x2 - x1).hypot(y2 - y1);
    assert!(
        (length - BOND_LENGTH_PT).abs() <= BOND_TOLERANCE_PT,
        "the bond {begin}-{end} is {length} pt, expected {BOND_LENGTH_PT} pt"
    );
    Ok(())
}

/// Asserts that `actual` lies within `tolerance` of `expected` in both coordinates.
fn assert_within(actual: [f64; 2], expected: [f64; 2], tolerance: f64, label: &str) {
    let [x, y] = actual;
    let [expected_x, expected_y] = expected;
    assert!(
        (x - expected_x).abs() <= tolerance,
        "{label} x: expected {expected_x}, got {x}"
    );
    assert!(
        (y - expected_y).abs() <= tolerance,
        "{label} y: expected {expected_y}, got {y}"
    );
}

/// The ways in which `reply` falls short of refusing the layout of the carbons a1 to a{count} with
/// `reason`: an unsupported outcome at revision 1 that names the model, and exactly one
/// `layout_unsupported` diagnostic whose details are the reason and the atoms. Each shortfall is
/// one line, so that a table reports every row that falls short rather than the first.
fn refusal_shortfalls(reply: &Value, reason: &str, count: usize) -> Vec<String> {
    let mut shortfalls = Vec::new();
    if reply["outcome"] != "unsupported" {
        shortfalls.push(format!(
            "the outcome is {}, not unsupported",
            reply["outcome"]
        ));
    }
    if reply["model_id"] != MODEL_ID {
        shortfalls.push(format!(
            "the model is {}, not {MODEL_ID}",
            reply["model_id"]
        ));
    }
    if reply["document_revision"] != 1 {
        shortfalls.push(format!(
            "the revision is {}, not 1",
            reply["document_revision"]
        ));
    }
    if reply["diagnostics"].as_array().map(Vec::len) != Some(1) {
        shortfalls.push(format!(
            "the diagnostics are {}, not exactly one",
            reply["diagnostics"]
        ));
    }
    let expected = json!({"reason": reason, "atoms": atom_ids(count)});
    let details = reply["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|diagnostic| diagnostic["code"] == "layout_unsupported")
        .map_or(Value::Null, |diagnostic| diagnostic["details"].clone());
    if details != expected {
        shortfalls.push(format!("the details are {details}, not {expected}"));
    }
    shortfalls
}

/// The ways in which document `id` differs from `before`: its revision must still be 1, and its
/// stored positions must be `before`, bit for bit.
fn unchanged_shortfalls(app: &App, id: &str, before: &Bits) -> TestResult<Vec<String>> {
    let mut shortfalls = Vec::new();
    let revision = app.document(id)?.document.revision;
    if revision != 1 {
        shortfalls.push(format!("the document is at revision {revision}, not 1"));
    }
    if stored_bits(app, id)? != *before {
        shortfalls.push("the stored positions are not those before the layout".to_owned());
    }
    Ok(shortfalls)
}

#[test]
fn a_methylnaphthalene_preview_names_its_two_rings_in_one_system() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(&directory);
    let id = draw(
        &app,
        "1-methylnaphthalene",
        carbons(11, &methylnaphthalene(), &[]),
    )?;
    let reply = call(
        &app,
        "preview-methylnaphthalene",
        "layout.structure",
        preview_parameters(&id, &atom_ids(11)),
    )?;

    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(reply["model_id"], MODEL_ID, "{reply}");
    assert_eq!(reply["document_revision"], 1, "{reply}");
    assert_eq!(
        reply["result"]["components"].as_array().map(Vec::len),
        Some(1),
        "{reply}"
    );
    let component = &reply["result"]["components"][0];
    let rows = ring_rows(component)?;
    assert_eq!(rows.len(), 2, "{reply}");
    let systems: BTreeSet<u64> = rows.iter().map(|row| row.system).collect();
    assert_eq!(
        systems,
        BTreeSet::from([0]),
        "both rings share system 0: {reply}"
    );
    let roles: BTreeSet<(&str, u64)> = rows
        .iter()
        .map(|row| (row.kind.as_str(), row.peel_index))
        .collect();
    assert_eq!(
        roles,
        BTreeSet::from([("core", 0), ("fused", 1)]),
        "{reply}"
    );
    let rings: BTreeSet<BTreeSet<String>> = rows.iter().map(|row| row.atoms.clone()).collect();
    assert_eq!(rings, BTreeSet::from(naphthalene_rings(0)), "{reply}");
    assert_eq!(
        component["chains"].as_array().map(Vec::len),
        Some(1),
        "{reply}"
    );
    assert_eq!(component["chains"][0]["atoms"], json!(["a11"]), "{reply}");
    assert_eq!(
        diagnostic(&reply, "layout_not_implemented")?["message"],
        NOT_IMPLEMENTED_MESSAGE,
        "{reply}"
    );

    let placed = placements(&reply, "after")?;
    assert_eq!(placed.len(), 11, "{reply}");
    for (begin, end) in methylnaphthalene() {
        assert_bond_length(&placed, &atom(begin), &atom(end))?;
    }
    Ok(())
}

#[test]
fn two_naphthalenes_joined_by_a_chain_name_systems_zero_and_one() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(&directory);
    let mut bonds = naphthalene(0);
    bonds.extend(naphthalene(10));
    // The two-carbon chain 21 and 22 joins the alpha carbons 10 and 20 of the two naphthalenes.
    bonds.extend([(10, 21), (21, 22), (22, 20)]);
    let id = draw(
        &app,
        "naphthalenes joined by a chain",
        carbons(22, &bonds, &[]),
    )?;
    let reply = call(
        &app,
        "preview-two-naphthalenes",
        "layout.structure",
        preview_parameters(&id, &atom_ids(22)),
    )?;

    assert_eq!(reply["outcome"], "ok", "{reply}");
    assert_eq!(reply["model_id"], MODEL_ID, "{reply}");
    let rows = ring_rows(&reply["result"]["components"][0])?;
    assert_eq!(rows.len(), 4, "{reply}");
    // Each system is one naphthalene: its two rows are its two rings, and the two systems are the
    // two naphthalenes, one each.
    let mut by_system: BTreeMap<u64, Vec<&RingRow>> = BTreeMap::new();
    for row in &rows {
        by_system.entry(row.system).or_default().push(row);
    }
    assert_eq!(
        by_system.keys().copied().collect::<Vec<u64>>(),
        [0, 1],
        "{reply}"
    );
    for (system, members) in &by_system {
        let roles: BTreeSet<(&str, u64)> = members
            .iter()
            .map(|row| (row.kind.as_str(), row.peel_index))
            .collect();
        assert_eq!(
            roles,
            BTreeSet::from([("core", 0), ("fused", 1)]),
            "system {system}: {reply}"
        );
    }
    let systems: BTreeSet<BTreeSet<BTreeSet<String>>> = by_system
        .values()
        .map(|members| {
            members
                .iter()
                .map(|row| row.atoms.clone())
                .collect::<BTreeSet<BTreeSet<String>>>()
        })
        .collect();
    assert_eq!(
        systems,
        BTreeSet::from([
            BTreeSet::from(naphthalene_rings(0)),
            BTreeSet::from(naphthalene_rings(10)),
        ]),
        "{reply}"
    );
    Ok(())
}

#[test]
fn applying_a_methylnaphthalene_preview_commits_its_positions_and_one_undo_restores_every_bit()
-> TestResult {
    let directory = tempfile::tempdir()?;
    let app = new_app(&directory);
    let id = draw(
        &app,
        "1-methylnaphthalene",
        carbons(11, &methylnaphthalene(), &[]),
    )?;
    let before = stored_bits(&app, &id)?;
    let selection = atom_ids(11);
    let previewed = call(
        &app,
        "preview-before-apply",
        "layout.structure",
        preview_parameters(&id, &selection),
    )?;
    assert_eq!(previewed["outcome"], "ok", "{previewed}");
    let proposed = placements(&previewed, "after")?;

    let applied = call(
        &app,
        "apply-methylnaphthalene",
        "layout.structure",
        apply_parameters(&id, 1, &selection),
    )?;
    assert_eq!(applied["outcome"], "ok", "{applied}");
    assert_eq!(applied["document_revision"], 2, "{applied}");
    let committed = stored_points(&app, &id)?;
    for (atom_id, expected) in &proposed {
        let actual = committed
            .get(atom_id)
            .copied()
            .ok_or_else(|| format!("{atom_id} is not stored after the apply"))?;
        assert_within(
            actual,
            *expected,
            COMMIT_TOLERANCE_PT,
            &format!("{atom_id} committed"),
        );
    }
    assert_ne!(
        stored_bits(&app, &id)?,
        before,
        "the apply must move at least one atom, or the undo proves nothing"
    );

    let undone = app.undo(&id, None, 2)?;
    assert_eq!(undone.document.revision, 3, "undo is one more revision");
    assert_eq!(
        stored_bits(&app, &id)?,
        before,
        "undo must restore every position bit for bit"
    );
    Ok(())
}

/// A drawing that the layout refuses as one system: its commands, the number of its carbons, and
/// the reason that the refusal names.
struct Refusal {
    title: &'static str,
    commands: Value,
    count: usize,
    reason: &'static str,
}

/// The drawings whose one system the layout refuses: cubane, whose square faces cannot all be
/// regular in the plane; benzocyclooctyne, whose eight-membered ring holds a triple bond; and
/// norbornane, whose two five-membered rings share more than one bond.
fn refusals() -> Vec<Refusal> {
    vec![
        Refusal {
            title: "cubane",
            // The corners of a cube: two squares of four carbons, joined by four edges.
            commands: carbons(
                8,
                &[
                    (1, 2),
                    (2, 3),
                    (3, 4),
                    (4, 1),
                    (5, 6),
                    (6, 7),
                    (7, 8),
                    (8, 5),
                    (1, 5),
                    (2, 6),
                    (3, 7),
                    (4, 8),
                ],
                &[],
            ),
            count: 8,
            reason: "ring_core_not_regular",
        },
        Refusal {
            title: "benzocyclooctyne",
            // A benzene and an eight-membered ring that share the bond 4-5. The eight-membered ring
            // holds the triple bond 11-12, whose two carbons are linear.
            commands: carbons(
                12,
                &[
                    (1, 2),
                    (2, 3),
                    (3, 4),
                    (4, 5),
                    (5, 6),
                    (6, 1),
                    (5, 7),
                    (7, 8),
                    (8, 9),
                    (9, 10),
                    (10, 11),
                    (4, 12),
                ],
                &[(11, 12)],
            ),
            count: 12,
            reason: "ring_core_not_regular",
        },
        Refusal {
            title: "norbornane",
            // Bicyclo[2.2.1]heptane: the bridgeheads 3 and 6 are joined by bridges of two carbons,
            // two carbons and one carbon, so the two five-membered rings share more than one bond.
            commands: carbons(
                7,
                &[
                    (1, 2),
                    (2, 3),
                    (3, 4),
                    (4, 5),
                    (5, 6),
                    (6, 1),
                    (6, 7),
                    (7, 3),
                ],
                &[],
            ),
            count: 7,
            reason: "fused_ring_in_layout_set",
        },
    ]
}

#[test]
fn a_refused_system_is_unsupported_in_preview_and_apply_and_changes_nothing() -> TestResult {
    let mut shortfalls = Vec::new();
    for case in refusals() {
        let title = case.title;
        let directory = tempfile::tempdir()?;
        let app = new_app(&directory);
        let id = draw(&app, title, case.commands)?;
        let before = stored_bits(&app, &id)?;
        let selection = atom_ids(case.count);

        let previewed = call(
            &app,
            &format!("preview-{title}"),
            "layout.structure",
            preview_parameters(&id, &selection),
        )?;
        let applied = call(
            &app,
            &format!("apply-{title}"),
            "layout.structure",
            apply_parameters(&id, 1, &selection),
        )?;
        for (mode, reply) in [("preview", &previewed), ("apply", &applied)] {
            for shortfall in refusal_shortfalls(reply, case.reason, case.count) {
                shortfalls.push(format!("{title}, {mode}: {shortfall}"));
            }
        }
        for shortfall in unchanged_shortfalls(&app, &id, &before)? {
            shortfalls.push(format!(
                "{title}, after the preview and the apply: {shortfall}"
            ));
        }
    }
    assert!(
        shortfalls.is_empty(),
        "every refusal must name its reason and atoms and change nothing:\n{}",
        shortfalls.join("\n")
    );
    Ok(())
}

#[test]
fn naphthalene_from_smiles_is_laid_out_at_the_bond_length_with_no_uncovered_loss() -> TestResult {
    let directory = tempfile::tempdir()?;
    let app = smiles_app(&directory);
    let created = call(&app, "create", "document.create", json!({}))?;
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or_else(|| format!("no document id in {created}"))?
        .to_owned();
    let source = "c1ccc2ccccc2c1";
    let preview = call(
        &app,
        "preview",
        "document.import",
        json!({"document_id": id, "expected_revision": 0, "format": "smiles", "source": source, "preview": true}),
    )?;
    let digest = preview["result"]["preview_digest"]
        .as_str()
        .ok_or_else(|| format!("the preview has no digest: {preview}"))?;
    let done = call(
        &app,
        "commit",
        "document.import",
        json!({"document_id": id, "expected_revision": 0, "format": "smiles", "source": source, "preview_digest": digest}),
    )?;

    assert_eq!(done["outcome"], "partial", "{done}");
    assert_eq!(features(&done), ["generated_layout"], "{done}");
    let document = &done["result"]["document"];
    let mut placed = BTreeMap::new();
    for atom in document["atoms"]
        .as_array()
        .ok_or("the imported document has no atoms")?
    {
        let atom_id = atom["id"].as_str().ok_or("an imported atom has no id")?;
        placed.insert(atom_id.to_owned(), point(&atom["position"])?);
    }
    assert_eq!(placed.len(), 10, "naphthalene has ten carbons: {done}");
    let bonds = document["bonds"]
        .as_array()
        .ok_or("the imported document has no bonds")?;
    assert_eq!(bonds.len(), 11, "naphthalene has eleven bonds: {done}");
    for bond in bonds {
        let begin = bond["begin"]
            .as_str()
            .ok_or("an imported bond has no begin")?;
        let end = bond["end"].as_str().ok_or("an imported bond has no end")?;
        assert_bond_length(&placed, begin, end)?;
    }
    Ok(())
}
