//! The 3D coordinates of MOL and SDF records (P37 S1a). A 3D-coded record keeps every atom's file
//! coordinates through `document.import`. A document writes them through `document.export` only when
//! every atom has one, and the formats that cannot state them report that they are not written. The
//! fixtures are written out here from the CTfile description, and the expected values are literals.

use std::error::Error;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::Application;
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::pdf::KrillaPdfWriter;
use chemifree_providers::png_image::EmbeddedPngDecoder;
use chemifree_providers::raster::ResvgRasterizer;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities, OpenSmilesCodec, V2000Codec};
use serde_json::{Value, json};
use tempfile::TempDir;

type App = Application<LocalCapabilities, FileDocumentRepository>;
/// The result of a test or helper, so that a failed read is an error rather than a panic.
type TestResult<T = ()> = Result<T, Box<dyn Error>>;
/// A 3D coordinate in angstrom.
type Triple = (f64, f64, f64);
/// One atom of a record: its element symbol and its file coordinates in angstrom.
type Atom = (&'static str, f64, f64, f64);
/// One single bond of a record between two 1-based atoms.
type Bond = (usize, usize);

/// The two MOL dialects, which both carry 3D coordinates.
#[derive(Clone, Copy, Debug)]
enum Dialect {
    V2000,
    V3000,
}

const DIALECTS: [Dialect; 2] = [Dialect::V2000, Dialect::V3000];

impl Dialect {
    /// The `ctab` parameter that writes this dialect.
    fn ctab_name(self) -> &'static str {
        match self {
            Self::V2000 => "v2000",
            Self::V3000 => "v3000",
        }
    }
}

/// Atoms with exact binary fractions for every coordinate; the third atom has z = 0 throughout.
const FLAT: [Atom; 3] = [
    ("C", 0.0, 0.0, 0.0),
    ("C", 1.5, 0.5, 0.0),
    ("O", 2.25, -0.75, 0.0),
];
/// `FLAT` with one nonzero z.
const WITH_Z: [Atom; 3] = [
    ("C", 0.0, 0.0, 0.0),
    ("C", 1.5, 0.5, 0.75),
    ("O", 2.25, -0.75, 0.0),
];
/// Three atoms at the origin.
const ZERO: [Atom; 3] = [
    ("C", 0.0, 0.0, 0.0),
    ("C", 0.0, 0.0, 0.0),
    ("O", 0.0, 0.0, 0.0),
];
/// The chain of the three atoms above: atom 1 to atom 2, and atom 2 to atom 3.
const BONDS: [Bond; 2] = [(1, 2), (2, 3)];
/// Three atoms drawn in a chain, in pt; their angstrom values are exact.
const POSITIONS: [(f64, f64); 3] = [(0.0, 0.0), (30.0, 10.0), (-20.0, 40.0)];
/// Stored 3D coordinates for the three atoms of `POSITIONS`.
const COORDINATES: [Triple; 3] = [(0.5, -1.25, 2.0625), (1.0, 0.0, -0.5), (-3.75, 4.0, 0.0)];

/// The application with every format codec, the PNG decoder, and the bundled-font rasterizer and PDF
/// writer, so that each export these tests name is executable.
fn app(path: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(path))
        .with_ctfile_codec(V2000Codec)
        .with_interchange_codec(LocalInterchangeCodec)
        .with_smiles_codec(OpenSmilesCodec)
        .with_image_decoder(EmbeddedPngDecoder)
        .with_rasterizer(ResvgRasterizer::new())
        .with_pdf_writer(KrillaPdfWriter::new())
}

/// A fresh application over its own directory, with one empty document.
fn setup() -> TestResult<(App, TempDir, String)> {
    let directory = tempfile::tempdir()?;
    let application = app(directory.path());
    let id = new_document(&application, "setup")?;
    Ok((application, directory, id))
}

/// Runs one request through the application, as its JSON reply. Every request gets its own request
/// id, since a reused id names a different request.
fn call(app: &App, label: &str, operation: &str, parameters: Value) -> TestResult<Value> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let request_id = format!("{label}-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let body = json!({"contract": 1, "request_id": request_id, "profile": "preserve-semantics",
                      "operation": operation, "parameters": parameters});
    Ok(serde_json::to_value(
        app.execute(body.to_string().as_bytes()),
    )?)
}

fn new_document(app: &App, label: &str) -> TestResult<String> {
    let created = call(app, label, "document.create", json!({}))?;
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or_else(|| format!("no document id in {created}"))?;
    Ok(id.to_owned())
}

/// The document view of `id` as it stands, with its revision.
fn snapshot(app: &App, id: &str) -> TestResult<Value> {
    let reply = call(
        app,
        "snapshot",
        "document.snapshot",
        json!({"document_id": id}),
    )?;
    Ok(reply["result"]["document"].clone())
}

fn revision(app: &App, id: &str) -> TestResult<u64> {
    let document = snapshot(app, id)?;
    let revision = document["revision"]
        .as_u64()
        .ok_or("the snapshot has no revision")?;
    Ok(revision)
}

/// The id of the one scene instance of a document view.
fn instance_of(document: &Value) -> TestResult<String> {
    let id = document["scene"]["instances"][0]["id"]
        .as_str()
        .ok_or("the document has no scene instance")?;
    Ok(id.to_owned())
}

/// The array under `key` of `value`.
fn items<'a>(value: &'a Value, key: &str) -> TestResult<&'a [Value]> {
    let array = value[key]
        .as_array()
        .ok_or_else(|| format!("{key} is not an array"))?;
    Ok(array.as_slice())
}

/// The ids of the atoms of a document view, in atom order.
fn atom_ids(document: &Value) -> TestResult<Vec<String>> {
    let mut ids = Vec::new();
    for atom in items(document, "atoms")? {
        let id = atom["id"].as_str().ok_or("an atom has no id")?;
        ids.push(id.to_owned());
    }
    Ok(ids)
}

/// Applies `commands` to document `id` as one transaction at its current revision.
fn edit(app: &App, id: &str, commands: Value) -> TestResult<Value> {
    let expected_revision = revision(app, id)?;
    call(
        app,
        "edit",
        "document.transaction",
        json!({"document_id": id, "expected_revision": expected_revision, "commands": commands}),
    )
}

/// `add_atom` commands for `positions` (pt), each bonded to the atom before it.
fn chain_commands(positions: &[(f64, f64)]) -> Value {
    let mut commands = Vec::new();
    for (index, (x, y)) in positions.iter().enumerate() {
        let mut command = json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": y}});
        if index > 0 {
            command["bond_to"] = json!({"atom": format!("${}", index - 1), "order": "single"});
        }
        commands.push(command);
    }
    Value::Array(commands)
}

/// Draws `positions` (pt) as a chain of carbon atoms in document `id`.
fn drawn(app: &App, id: &str, positions: &[(f64, f64)]) -> TestResult {
    let reply = edit(app, id, chain_commands(positions))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(())
}

/// A `set_atom_coordinates_3d` command over `entries`: a triple stores it, `None` clears it.
fn set_xyz_command(instance: &str, entries: &[(&str, Option<Triple>)]) -> Value {
    let atoms: Vec<Value> = entries
        .iter()
        .map(|(atom, xyz)| {
            json!({"atom": atom, "xyz": xyz.map(|(x, y, z)| json!({"x": x, "y": y, "z": z}))})
        })
        .collect();
    json!({"op": "set_atom_coordinates_3d", "instance": instance, "atoms": atoms})
}

/// Stores `coordinates` on the atoms of document `id`, one per atom in atom order, in one
/// transaction. `None` clears the atom's stored coordinate.
fn store_xyz(app: &App, id: &str, coordinates: &[Option<Triple>]) -> TestResult<Value> {
    let document = snapshot(app, id)?;
    let instance = instance_of(&document)?;
    let ids = atom_ids(&document)?;
    assert_eq!(
        ids.len(),
        coordinates.len(),
        "one coordinate is given per atom of the drawing"
    );
    let entries: Vec<(&str, Option<Triple>)> = ids
        .iter()
        .zip(coordinates)
        .map(|(atom, xyz)| (atom.as_str(), *xyz))
        .collect();
    let reply = edit(app, id, json!([set_xyz_command(&instance, &entries)]))?;
    assert_eq!(reply["outcome"], "ok", "{reply}");
    Ok(reply)
}

/// The header line 2 of a record: `code` at bytes 20-21 for a 2D or 3D record, or an empty line.
fn program_line(code: &str) -> String {
    if code.is_empty() {
        return String::new();
    }
    format!("{:20}{code}", "")
}

/// A V2000 record with header line 2 `program`, the atoms, and the bonds, as the CTfile
/// description states them.
fn v2000_text(program: &str, atoms: &[Atom], bonds: &[Bond]) -> String {
    let mut text = format!(
        "\n{program}\n\n{:>3}{:>3}  0  0  0  0  0  0  0  0999 V2000\n",
        atoms.len(),
        bonds.len()
    );
    for (element, x, y, z) in atoms {
        text.push_str(&format!(
            "{x:>10.4}{y:>10.4}{z:>10.4} {element:<3} 0  0  0  0  0  0  0  0  0  0  0  0\n"
        ));
    }
    for (begin, end) in bonds {
        text.push_str(&format!("{begin:>3}{end:>3}  1  0  0  0  0\n"));
    }
    text.push_str("M  END\n");
    text
}

/// A V3000 record with header line 2 `program`, the atoms, and the bonds, as the CTfile description
/// states them.
fn v3000_text(program: &str, atoms: &[Atom], bonds: &[Bond]) -> String {
    let mut text = format!(
        "\n{program}\n\n  0  0  0     0  0            999 V3000\nM  V30 BEGIN CTAB\nM  V30 COUNTS {} {} 0 0 0\nM  V30 BEGIN ATOM\n",
        atoms.len(),
        bonds.len()
    );
    for (index, (element, x, y, z)) in atoms.iter().enumerate() {
        text.push_str(&format!(
            "M  V30 {} {element} {x:.4} {y:.4} {z:.4} 0\n",
            index + 1
        ));
    }
    text.push_str("M  V30 END ATOM\nM  V30 BEGIN BOND\n");
    for (index, (begin, end)) in bonds.iter().enumerate() {
        text.push_str(&format!("M  V30 {} 1 {begin} {end}\n", index + 1));
    }
    text.push_str("M  V30 END BOND\nM  V30 END CTAB\nM  END\n");
    text
}

/// The record of `atoms` and `bonds` in `dialect`, with header line 2 `program`.
fn mol_text(dialect: Dialect, program: &str, atoms: &[Atom], bonds: &[Bond]) -> String {
    match dialect {
        Dialect::V2000 => v2000_text(program, atoms, bonds),
        Dialect::V3000 => v3000_text(program, atoms, bonds),
    }
}

/// Previews record 1 of `source`, read as MOL, into document `id` at its current revision.
fn preview_mol(app: &App, id: &str, source: &str) -> TestResult<Value> {
    let expected_revision = revision(app, id)?;
    call(
        app,
        "preview",
        "document.import",
        json!({"document_id": id, "expected_revision": expected_revision, "format": "mol",
               "source": source, "record": 1, "preview": true}),
    )
}

/// Previews and then commits record 1 of `source` into document `id`, accepting its losses. A
/// refused preview is returned as it is.
fn import_mol(app: &App, id: &str, source: &str) -> TestResult<Value> {
    let previewed = preview_mol(app, id, source)?;
    let digest = previewed["result"]["preview_digest"].clone();
    if !digest.is_string() {
        return Ok(previewed);
    }
    let expected_revision = revision(app, id)?;
    call(
        app,
        "commit",
        "document.import",
        json!({"document_id": id, "expected_revision": expected_revision, "format": "mol",
               "source": source, "record": 1, "preview_digest": digest, "accept_loss": true}),
    )
}

/// Runs `document.export` with `parameters`. A reply that asks for consent to its losses is repeated
/// with the digest it names, so the reply returned is the one that carries the content.
fn export(app: &App, parameters: Value) -> TestResult<Value> {
    let first = call(app, "export", "document.export", parameters.clone())?;
    let digest = first["diagnostics"][0]["details"]["loss_digest"].clone();
    if first["outcome"] != "error" || !digest.is_string() {
        return Ok(first);
    }
    let mut accepted = parameters;
    accepted["accepted_losses"] = digest;
    call(app, "export-accepted", "document.export", accepted)
}

/// The export of document `id` as a MOL record in `dialect`.
fn ct_export(app: &App, id: &str, dialect: Dialect) -> TestResult<Value> {
    export(
        app,
        json!({"format": "mol", "records": [{"document_id": id}], "ctab": dialect.ctab_name()}),
    )
}

/// The export of document `id` as SMILES in the recorded style.
fn smiles_export(app: &App, id: &str) -> TestResult<Value> {
    export(
        app,
        json!({"format": "smiles", "document_id": id, "style": "recorded"}),
    )
}

/// The text of an export reply.
fn content(reply: &Value) -> TestResult<&str> {
    let text = reply["result"]["content"]
        .as_str()
        .ok_or_else(|| format!("the reply has no content: {reply}"))?;
    Ok(text)
}

/// Header line 2 of a written record.
fn header_line(text: &str) -> TestResult<&str> {
    let line = text
        .lines()
        .nth(1)
        .ok_or("the record has no program line")?;
    Ok(line)
}

fn number(token: &str) -> TestResult<f64> {
    let value: f64 = token.parse()?;
    Ok(value)
}

/// The coordinates of each atom of a written record, in file order, as the file states them.
fn written_atoms(text: &str, dialect: Dialect) -> TestResult<Vec<Triple>> {
    let mut atoms: Vec<Triple> = Vec::new();
    match dialect {
        Dialect::V2000 => {
            let counts = text.lines().nth(3).ok_or("the record has no counts line")?;
            let count_token = counts
                .split_whitespace()
                .next()
                .ok_or("the counts line is empty")?;
            let count: usize = count_token.parse()?;
            for line in text.lines().skip(4).take(count) {
                let tokens: Vec<&str> = line.split_whitespace().collect();
                let [x, y, z, ..] = tokens.as_slice() else {
                    return Err(format!("no coordinates in {line:?}").into());
                };
                atoms.push((number(x)?, number(y)?, number(z)?));
            }
        }
        Dialect::V3000 => {
            let mut inside = false;
            for line in text.lines() {
                match line {
                    "M  V30 BEGIN ATOM" => inside = true,
                    "M  V30 END ATOM" => inside = false,
                    _ if inside => {
                        let tokens: Vec<&str> = line.split_whitespace().collect();
                        let [_, _, _, _, x, y, z, ..] = tokens.as_slice() else {
                            return Err(format!("no coordinates in {line:?}").into());
                        };
                        atoms.push((number(x)?, number(y)?, number(z)?));
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(atoms)
}

/// The atom with `id` in a document view.
fn atom_by_id<'a>(document: &'a Value, id: &str) -> TestResult<&'a Value> {
    let atom = items(document, "atoms")?
        .iter()
        .find(|atom| atom["id"] == id)
        .ok_or_else(|| format!("atom {id} is not in the document"))?;
    Ok(atom)
}

/// The stored 3D coordinate of a JSON `xyz` value: `None` for `null` or an absent key.
fn xyz_triple(value: &Value) -> TestResult<Option<Triple>> {
    if value.is_null() {
        return Ok(None);
    }
    let x = value["x"].as_f64().ok_or("an xyz has no numeric x")?;
    let y = value["y"].as_f64().ok_or("an xyz has no numeric y")?;
    let z = value["z"].as_f64().ok_or("an xyz has no numeric z")?;
    Ok(Some((x, y, z)))
}

/// The stored 3D coordinate of each input atom of a committed import, in input order.
fn imported_xyz(reply: &Value) -> TestResult<Vec<Option<Triple>>> {
    let document = &reply["result"]["document"];
    let mut found = Vec::new();
    for id in items(&reply["result"]["import_mapping"], "atoms")? {
        let id = id.as_str().ok_or("an import mapping entry is not an id")?;
        found.push(xyz_triple(&atom_by_id(document, id)?["xyz"])?);
    }
    Ok(found)
}

/// The 2D position in pt of each input atom of a committed import, in input order.
fn imported_positions(reply: &Value) -> TestResult<Vec<(f64, f64)>> {
    let document = &reply["result"]["document"];
    let mut found = Vec::new();
    for id in items(&reply["result"]["import_mapping"], "atoms")? {
        let id = id.as_str().ok_or("an import mapping entry is not an id")?;
        let atom = atom_by_id(document, id)?;
        let x = atom["position"]["x"]
            .as_f64()
            .ok_or("an atom has no numeric x")?;
        let y = atom["position"]["y"]
            .as_f64()
            .ok_or("an atom has no numeric y")?;
        found.push((x, y));
    }
    Ok(found)
}

/// The feature of each loss of a reply, in report order.
fn features(reply: &Value) -> TestResult<Vec<&str>> {
    let mut names = Vec::new();
    for loss in items(reply, "loss_report")? {
        names.push(loss["feature"].as_str().ok_or("a loss has no feature")?);
    }
    Ok(names)
}

/// The losses of a reply named `feature`, in report order.
fn losses_named<'a>(reply: &'a Value, feature: &str) -> TestResult<Vec<&'a Value>> {
    let mut found = Vec::new();
    for loss in items(reply, "loss_report")? {
        if loss["feature"] == feature {
            found.push(loss);
        }
    }
    Ok(found)
}

/// Asserts that an import of a record with 3D coordinates was not laid out.
fn assert_no_layout(reply: &Value, context: &str) -> TestResult {
    let names = features(reply)?;
    assert!(
        !names.contains(&"generated_layout") && !names.contains(&"layout_not_covered"),
        "{context}: {reply}"
    );
    Ok(())
}

/// G-T1. A 3D-coded record keeps every atom's file coordinates as its stored 3D coordinate, in both
/// dialects. The 2D positions are derived as before, and no z_coordinate loss is reported. A 2D or
/// blank header with a nonzero z keeps them too, because one nonzero z makes the record 3D.
#[test]
fn import_keeps_3d() -> TestResult {
    let cases: [(&str, &str, [Atom; 3]); 3] = [
        ("header 3D, all z zero", "3D", FLAT),
        ("header 2D, one z 0.75", "2D", WITH_Z),
        ("blank header, one z 0.75", "", WITH_Z),
    ];
    for dialect in DIALECTS {
        for (label, code, atoms) in cases {
            let context = format!("{dialect:?}, {label}");
            let (app, _directory, id) = setup()?;
            let source = mol_text(dialect, &program_line(code), &atoms, &BONDS);
            let reply = import_mol(&app, &id, &source)?;
            assert!(
                matches!(reply["outcome"].as_str(), Some("ok" | "partial")),
                "{context}: {reply}"
            );
            let expected_xyz: Vec<Option<Triple>> =
                atoms.iter().map(|&(_, x, y, z)| Some((x, y, z))).collect();
            assert_eq!(imported_xyz(&reply)?, expected_xyz, "{context}: {reply}");
            let expected_positions: Vec<(f64, f64)> = atoms
                .iter()
                .map(|&(_, x, y, _)| (20.0 * x, -20.0 * y))
                .collect();
            assert_eq!(
                imported_positions(&reply)?,
                expected_positions,
                "{context}: {reply}"
            );
            assert!(
                losses_named(&reply, "z_coordinate")?.is_empty(),
                "{context}: {reply}"
            );
            assert_no_layout(&reply, &context)?;
        }
    }
    Ok(())
}

/// A 2D record whose coordinates are all zero is laid out, and no 3D coordinate is stored for it.
#[test]
fn a_2d_record_of_zeros_stores_none() -> TestResult {
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        let (app, _directory, id) = setup()?;
        let source = mol_text(dialect, &program_line("2D"), &ZERO, &BONDS);
        let reply = import_mol(&app, &id, &source)?;
        assert!(
            matches!(reply["outcome"].as_str(), Some("ok" | "partial")),
            "{context}: {reply}"
        );
        assert!(
            features(&reply)?.contains(&"generated_layout"),
            "{context}: the 2D zero record is laid out: {reply}"
        );
        assert!(!reply.to_string().contains("\"xyz\""), "{context}: {reply}");
        let document = snapshot(&app, &id)?;
        assert!(
            !document.to_string().contains("\"xyz\""),
            "{context}: {document}"
        );
    }
    Ok(())
}

/// A 3D coordinate beyond the bound refuses the whole import, in preview and in commit, and the
/// document does not change.
#[test]
fn z_beyond_the_bound_refuses_the_import() -> TestResult {
    let beyond: [Atom; 2] = [("C", 0.0, 0.0, 0.0), ("O", 1.5, 0.5, 10000.5)];
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        let (app, _directory, id) = setup()?;
        let before = snapshot(&app, &id)?;
        let source = mol_text(dialect, &program_line("3D"), &beyond, &[(1, 2)]);
        let previewed = preview_mol(&app, &id, &source)?;
        assert_eq!(previewed["outcome"], "error", "{context}: {previewed}");
        assert_eq!(
            previewed["diagnostics"][0]["code"], "coordinates_3d_invalid",
            "{context}: {previewed}"
        );
        let committed = call(
            &app,
            "commit",
            "document.import",
            json!({"document_id": id, "expected_revision": revision(&app, &id)?,
                   "format": "mol", "source": source, "record": 1,
                   "preview_digest": "0".repeat(64), "accept_loss": true}),
        )?;
        assert_eq!(committed["outcome"], "error", "{context}: {committed}");
        assert_eq!(
            committed["diagnostics"][0]["code"], "coordinates_3d_invalid",
            "{context}: {committed}"
        );
        assert_eq!(
            snapshot(&app, &id)?,
            before,
            "{context}: the refused import changed the document"
        );
    }
    Ok(())
}

/// A preview is bound to its source and to the target it was made for. Two sources that differ in one z
/// have different digests and identical loss reports. An edit of the target after a preview, here one
/// that stores a 3D coordinate, changes the target's views, so that preview is stale and a commit with
/// its digest is refused.
#[test]
fn preview_digest_binds_xyz() -> TestResult {
    let lower: [Atom; 3] = [
        ("C", 0.0, 0.0, 0.0),
        ("C", 1.5, 0.5, 0.5),
        ("O", 2.25, -0.75, 0.0),
    ];
    let higher: [Atom; 3] = [
        ("C", 0.0, 0.0, 0.0),
        ("C", 1.5, 0.5, 0.75),
        ("O", 2.25, -0.75, 0.0),
    ];
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        let (app, _directory, id) = setup()?;
        let first = preview_mol(
            &app,
            &id,
            &mol_text(dialect, &program_line("3D"), &lower, &BONDS),
        )?;
        let second = preview_mol(
            &app,
            &id,
            &mol_text(dialect, &program_line("3D"), &higher, &BONDS),
        )?;
        assert_ne!(
            first["result"]["preview_digest"], second["result"]["preview_digest"],
            "{context}: a source with another z must have another digest"
        );
        assert_eq!(
            first["loss_report"], second["loss_report"],
            "{context}: the losses of the two sources must be identical"
        );

        // The digest covers the target's views, which carry its revision and its stored 3D
        // coordinates. This edit is 3D-only but also advances the revision, so this checks staleness,
        // not the coordinate alone.
        let (app, _directory, id) = setup()?;
        drawn(&app, &id, &[(300.0, 300.0)])?;
        let source = mol_text(dialect, &program_line("3D"), &lower, &BONDS);
        let before_edit = preview_mol(&app, &id, &source)?;
        let document = snapshot(&app, &id)?;
        let instance = instance_of(&document)?;
        let atom = atom_ids(&document)?
            .into_iter()
            .next()
            .ok_or("the drawing has no atom")?;
        let stored = edit(
            &app,
            &id,
            json!([set_xyz_command(
                &instance,
                &[(atom.as_str(), Some((0.0, 0.0, 1.0)))]
            )]),
        )?;
        assert_eq!(stored["outcome"], "ok", "{context}: {stored}");
        let after_edit = preview_mol(&app, &id, &source)?;
        assert_ne!(
            before_edit["result"]["preview_digest"], after_edit["result"]["preview_digest"],
            "{context}: an edit of the target must change the preview digest"
        );
        let unchanged = snapshot(&app, &id)?;
        let stale = call(
            &app,
            "stale",
            "document.import",
            json!({"document_id": id, "expected_revision": revision(&app, &id)?,
                   "format": "mol", "source": source, "record": 1,
                   "preview_digest": before_edit["result"]["preview_digest"].clone(),
                   "accept_loss": true}),
        )?;
        assert_eq!(stale["outcome"], "error", "{context}: {stale}");
        assert_eq!(
            stale["diagnostics"][0]["code"], "preview_changed",
            "{context}: {stale}"
        );
        assert_eq!(
            snapshot(&app, &id)?,
            unchanged,
            "{context}: the stale import changed the document"
        );
    }
    Ok(())
}

/// Every atom with a stored 3D coordinate makes the record 3D: header line 2 states 3D, and the atom
/// coordinates are the stored values at four decimals.
#[test]
fn export_all_writes_3d() -> TestResult {
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        let (app, _directory, id) = setup()?;
        drawn(&app, &id, &POSITIONS)?;
        store_xyz(&app, &id, &COORDINATES.map(Some))?;
        let reply = ct_export(&app, &id, dialect)?;
        assert_ne!(reply["outcome"], "error", "{context}: {reply}");
        let text = content(&reply)?;
        assert_eq!(
            header_line(text)?,
            "                    3D",
            "{context}: {text}"
        );
        assert_eq!(
            written_atoms(text, dialect)?,
            COORDINATES.to_vec(),
            "{context}: {text}"
        );
        assert!(
            losses_named(&reply, "coordinates_3d_partial")?.is_empty(),
            "{context}: {reply}"
        );
        let not_written = losses_named(&reply, "coordinates_2d_not_written")?;
        let [loss] = not_written.as_slice() else {
            return Err(
                format!("{context}: expected one coordinates_2d_not_written in {reply}").into(),
            );
        };
        assert_eq!(loss["disposition"], "dropped", "{context}: {loss}");
        assert_eq!(loss["semantic_impact"], "geometry", "{context}: {loss}");
    }
    Ok(())
}

/// Clearing every stored 3D coordinate returns the drawing to the record it had before any was stored.
#[test]
fn export_none_is_unchanged() -> TestResult {
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        let (app, _directory, id) = setup()?;
        drawn(&app, &id, &POSITIONS)?;
        let before = ct_export(&app, &id, dialect)?;
        let before_text = content(&before)?.to_owned();
        assert_eq!(header_line(&before_text)?, "", "{context}: {before_text}");
        store_xyz(&app, &id, &COORDINATES.map(Some))?;
        let cleared: [Option<Triple>; 3] = [None; 3];
        store_xyz(&app, &id, &cleared)?;
        let after = ct_export(&app, &id, dialect)?;
        assert_eq!(content(&after)?, before_text, "{context}: the text changed");
        assert!(
            losses_named(&after, "coordinates_2d_not_written")?.is_empty(),
            "{context}: {after}"
        );
        assert_eq!(
            after["loss_report"], before["loss_report"],
            "{context}: the losses changed"
        );
    }
    Ok(())
}

/// With some atoms stored and not every atom, the record is written in 2D and reports the count.
#[test]
fn export_partial_writes_2d() -> TestResult {
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        let (app, _directory, id) = setup()?;
        drawn(&app, &id, &POSITIONS)?;
        let [first, second, _] = COORDINATES;
        store_xyz(&app, &id, &[Some(first), Some(second), None])?;
        let reply = ct_export(&app, &id, dialect)?;
        assert_ne!(reply["outcome"], "error", "{context}: {reply}");
        let text = content(&reply)?;
        assert_eq!(header_line(text)?, "", "{context}: {text}");
        assert_eq!(
            written_atoms(text, dialect)?,
            vec![(0.0, 0.0, 0.0), (1.5, -0.5, 0.0), (-1.0, -2.0, 0.0)],
            "{context}: {text}"
        );
        let partial = losses_named(&reply, "coordinates_3d_partial")?;
        let [loss] = partial.as_slice() else {
            return Err(
                format!("{context}: expected one coordinates_3d_partial in {reply}").into(),
            );
        };
        assert!(
            losses_named(&reply, "coordinates_2d_not_written")?.is_empty(),
            "{context}: {reply}"
        );
        assert_eq!(loss["disposition"], "dropped", "{context}: {loss}");
        assert_eq!(loss["semantic_impact"], "geometry", "{context}: {loss}");
        assert!(
            loss["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("2 of 3")),
            "{context}: {loss}"
        );
    }
    Ok(())
}

/// A drawing without atoms writes no 3D header, and a coordinate for an atom that the drawing does not
/// have is refused without changing the export.
#[test]
fn empty_drawing_export_is_unchanged() -> TestResult {
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        let (app, _directory, id) = setup()?;
        let before = ct_export(&app, &id, dialect)?;
        let before_text = content(&before)?.to_owned();
        assert_eq!(header_line(&before_text)?, "", "{context}: {before_text}");
        let instance = instance_of(&snapshot(&app, &id)?)?;
        let refused = edit(
            &app,
            &id,
            json!([set_xyz_command(&instance, &[("$0", Some((0.0, 0.0, 0.0)))])]),
        )?;
        assert_eq!(refused["outcome"], "error", "{context}: {refused}");
        let after = ct_export(&app, &id, dialect)?;
        assert_eq!(content(&after)?, before_text, "{context}: the text changed");
    }
    Ok(())
}

/// A coordinate that does not fit the ten columns of a V2000 record refuses that export, and the V3000
/// record of the same drawing writes it at four decimals.
#[test]
fn v2000_width_limit() -> TestResult {
    let (app, _directory, id) = setup()?;
    drawn(&app, &id, &[(0.0, 0.0)])?;
    store_xyz(&app, &id, &[Some((-10000.0, 0.0, 0.0))])?;
    let refused = ct_export(&app, &id, Dialect::V2000)?;
    assert_eq!(refused["outcome"], "error", "{refused}");
    assert_eq!(
        refused["diagnostics"][0]["code"], "invalid_coordinate",
        "{refused}"
    );
    let written = ct_export(&app, &id, Dialect::V3000)?;
    assert_ne!(written["outcome"], "error", "{written}");
    let text = content(&written)?;
    assert!(text.contains("-10000.0000"), "{text}");
    assert_eq!(
        written_atoms(text, Dialect::V3000)?,
        vec![(-10000.0, 0.0, 0.0)],
        "{text}"
    );
    Ok(())
}

/// A 3D record that is imported, written in its dialect, and read back into a fresh document keeps
/// every file coordinate at four decimals.
#[test]
fn round_trip_keeps_xyz() -> TestResult {
    let atoms: [Atom; 3] = [
        ("C", 0.0, 0.0, 0.0),
        ("C", 1.2345, -0.5, 0.75),
        ("O", 2.25, -0.75, -1.0625),
    ];
    let expected: Vec<Option<Triple>> = atoms.iter().map(|&(_, x, y, z)| Some((x, y, z))).collect();
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        let (app, _directory, id) = setup()?;
        let imported = import_mol(
            &app,
            &id,
            &mol_text(dialect, &program_line("3D"), &atoms, &BONDS),
        )?;
        assert!(
            matches!(imported["outcome"].as_str(), Some("ok" | "partial")),
            "{context}: {imported}"
        );
        assert_eq!(imported_xyz(&imported)?, expected, "{context}: {imported}");
        let written = ct_export(&app, &id, dialect)?;
        let text = content(&written)?;
        let (second, _second_directory, other) = setup()?;
        let read_back = import_mol(&second, &other, text)?;
        assert!(
            matches!(read_back["outcome"].as_str(), Some("ok" | "partial")),
            "{context}: {read_back}"
        );
        assert_eq!(
            imported_xyz(&read_back)?,
            expected,
            "{context}: {read_back}"
        );
    }
    Ok(())
}

/// The editor's own 3D export writes the dimensional code alone on header line 2. Reading it back
/// reports no source_header loss, because that line holds no program text.
#[test]
fn own_3d_export_reads_back_without_a_source_header_loss() -> TestResult {
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        let (app, _directory, id) = setup()?;
        drawn(&app, &id, &POSITIONS)?;
        store_xyz(&app, &id, &COORDINATES.map(Some))?;
        let written = ct_export(&app, &id, dialect)?;
        let text = content(&written)?;
        assert_eq!(
            header_line(text)?,
            "                    3D",
            "{context}: {text}"
        );
        let (second, _second_directory, other) = setup()?;
        let read_back = preview_mol(&second, &other, text)?;
        assert_ne!(read_back["outcome"], "error", "{context}: {read_back}");
        assert!(
            !features(&read_back)?.contains(&"source_header"),
            "{context}: {read_back}"
        );
    }
    Ok(())
}

/// Only a bare 3D dimensional code, with blanks around it, is exempt from the source_header loss.
/// Program text or other content on the line keeps the report, and so does a bare 2D code, since
/// this slice does not change 2D headers. An empty line reports nothing, as before.
#[test]
fn source_header_exempts_only_a_bare_3d_code() -> TestResult {
    let cases: [(&str, &str, bool); 7] = [
        ("bare 3D code", "                    3D", false),
        (
            "bare 3D code with trailing blanks",
            "                    3D   ",
            false,
        ),
        (
            "program text with a 3D code",
            "     RDKit          3D",
            true,
        ),
        ("3D code at columns 1-2", "3D", true),
        (
            "3D code followed by other text",
            "                    3D ChemDraw",
            true,
        ),
        ("bare 2D code", "                    2D", true),
        ("empty header line", "", false),
    ];
    for dialect in DIALECTS {
        for (label, program, reported) in cases {
            let context = format!("{dialect:?}, {label}");
            let (app, _directory, id) = setup()?;
            let reply = preview_mol(&app, &id, &mol_text(dialect, program, &FLAT, &BONDS))?;
            assert_ne!(reply["outcome"], "error", "{context}: {reply}");
            assert_eq!(
                features(&reply)?.contains(&"source_header"),
                reported,
                "{context}: {reply}"
            );
        }
    }
    Ok(())
}

/// A V3000 record with a 3D object block, or with a 3D count on its COUNTS line, is refused as
/// unsupported 3D, and the document does not change.
#[test]
fn three_d_blocks_stay_refused() -> TestResult {
    let plain = v3000_text(&program_line("3D"), &FLAT, &BONDS);
    let with_block = plain.replacen(
        "M  V30 END CTAB\n",
        "M  V30 BEGIN OBJ3D\nM  V30 END OBJ3D\nM  V30 END CTAB\n",
        1,
    );
    let with_count = plain.replacen("COUNTS 3 2 0 0 0", "COUNTS 3 2 0 1 0", 1);
    assert_ne!(
        with_block, plain,
        "fixture: the object block must be inserted"
    );
    assert_ne!(with_count, plain, "fixture: the 3D count must be set");
    for (label, source) in [("an OBJ3D block", with_block), ("a 3D count", with_count)] {
        let (app, _directory, id) = setup()?;
        let before = snapshot(&app, &id)?;
        let reply = preview_mol(&app, &id, &source)?;
        assert_eq!(reply["outcome"], "error", "{label}: {reply}");
        assert_eq!(
            reply["diagnostics"][0]["code"], "v3000_unsupported_3d",
            "{label}: {reply}"
        );
        assert_eq!(
            snapshot(&app, &id)?,
            before,
            "{label}: the refused import changed the document"
        );
    }
    Ok(())
}

/// A coordinate that four decimals cannot hold is reported as coordinate_precision, the same way for a
/// stored 3D coordinate as for a 2D position.
#[test]
fn precision_is_reported() -> TestResult {
    for dialect in DIALECTS {
        let context = format!("{dialect:?}");
        // 24.6912 pt is 1.23456 angstrom.
        let (app, _directory, id) = setup()?;
        drawn(&app, &id, &[(24.6912, 0.0)])?;
        let flat = ct_export(&app, &id, dialect)?;
        let (spatial_app, _spatial_directory, spatial_id) = setup()?;
        drawn(&spatial_app, &spatial_id, &[(0.0, 0.0)])?;
        store_xyz(&spatial_app, &spatial_id, &[Some((1.23456, 0.0, 0.0))])?;
        let spatial = ct_export(&spatial_app, &spatial_id, dialect)?;
        let flat_losses = losses_named(&flat, "coordinate_precision")?;
        let [flat_loss] = flat_losses.as_slice() else {
            return Err(format!("{context}: expected one 2D precision loss in {flat}").into());
        };
        let spatial_losses = losses_named(&spatial, "coordinate_precision")?;
        let [spatial_loss] = spatial_losses.as_slice() else {
            return Err(format!("{context}: expected one 3D precision loss in {spatial}").into());
        };
        for field in ["feature", "disposition", "semantic_impact"] {
            assert_eq!(
                spatial_loss[field], flat_loss[field],
                "{context}: {field} differs from the 2D loss"
            );
        }
        assert_eq!(
            spatial_loss["disposition"], "normalized",
            "{context}: {spatial_loss}"
        );
    }
    Ok(())
}

/// SMILES has no coordinates, so a drawing with stored 3D coordinates reports them as not written,
/// beside the coordinates loss that every SMILES export of atoms already reports.
#[test]
fn smiles_reports_not_written() -> TestResult {
    let (app, _directory, id) = setup()?;
    drawn(&app, &id, &POSITIONS)?;
    let flat = smiles_export(&app, &id)?;
    assert!(
        losses_named(&flat, "coordinates_3d_not_written")?.is_empty(),
        "{flat}"
    );
    store_xyz(&app, &id, &COORDINATES.map(Some))?;
    let spatial = smiles_export(&app, &id)?;
    assert_eq!(
        losses_named(&spatial, "coordinates_3d_not_written")?.len(),
        1,
        "{spatial}"
    );
    assert!(
        !losses_named(&spatial, "coordinates")?.is_empty(),
        "{spatial}"
    );
    Ok(())
}

/// CDXML and CDX write the stored 3D coordinates of every atom that has them (P37 S1b supersedes the
/// S1a expectation of a `coordinates_3d_not_written` loss for these two formats): neither export
/// reports that loss, and the CDXML nodes carry `xyz` in points, 20 per angstrom, with y and z negated.
#[test]
fn cdxml_and_cdx_write_xyz_without_loss() -> TestResult {
    for name in ["cdxml", "cdx"] {
        let (app, _directory, id) = setup()?;
        drawn(&app, &id, &POSITIONS)?;
        let flat = export(&app, json!({"format": name, "document_id": id}))?;
        assert!(
            losses_named(&flat, "coordinates_3d_not_written")?.is_empty(),
            "{name}: {flat}"
        );
        store_xyz(&app, &id, &COORDINATES.map(Some))?;
        let spatial = export(&app, json!({"format": name, "document_id": id}))?;
        assert!(
            losses_named(&spatial, "coordinates_3d_not_written")?.is_empty(),
            "{name}: {spatial}"
        );
        assert_ne!(
            content(&spatial)?,
            content(&flat)?,
            "{name}: the 3D coordinates are written"
        );
        if name == "cdxml" {
            for xyz in [
                r#"xyz="10 25 -41.25""#,
                r#"xyz="20 0 10""#,
                r#"xyz="-75 -80 0""#,
            ] {
                assert!(content(&spatial)?.contains(xyz), "{xyz}: {spatial}");
            }
        }
    }
    Ok(())
}

/// The image exports draw no 3D coordinate: a drawing with stored coordinates has the same losses as the
/// same drawing without them, and the SVG text is byte-identical.
#[test]
fn image_exports_are_unchanged() -> TestResult {
    for name in ["svg", "png", "pdf"] {
        let (app, _directory, id) = setup()?;
        drawn(&app, &id, &POSITIONS)?;
        let before = export(&app, json!({"format": name, "document_id": id}))?;
        store_xyz(&app, &id, &COORDINATES.map(Some))?;
        let after = export(&app, json!({"format": name, "document_id": id}))?;
        assert_ne!(after["outcome"], "error", "{name}: {after}");
        assert_eq!(
            after["loss_report"], before["loss_report"],
            "{name}: the losses changed"
        );
        assert!(
            features(&after)?
                .iter()
                .all(|feature| !feature.starts_with("coordinates_3d")),
            "{name}: {after}"
        );
        let fields: &[&str] = match name {
            "svg" => &["content"],
            "png" => &["width_px", "height_px"],
            _ => &["page_count"],
        };
        for field in fields {
            assert_eq!(
                after["result"][field], before["result"][field],
                "{name}: {field} changed"
            );
        }
    }
    Ok(())
}
