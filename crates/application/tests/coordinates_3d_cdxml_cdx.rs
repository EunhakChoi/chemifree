//! Stored 3D atom coordinates in CDXML and CDX (P37 S1b). A node's CDXML `xyz` attribute and its
//! CDX 0x0201 property import as the atom's stored coordinate in angstrom, with y and z negated
//! from the points the file states, and export from the same stored value. The orientation follows
//! the REA analysis and is unverified against a real ChemDraw node sample. Every expected value in
//! this file is hand-stated from that mapping: no test takes its expectation from the codec under
//! test. The round trips are consistency checks only. The fixtures are three carbons chained at
//! `POSITIONS` (points), with the file coordinates `POINTS_3D` (points) and the stored values
//! `ANGSTROM` (angstrom). The CDXML text and the CDX bytes are written here from the public layout,
//! through the helpers shared with the provider tests.

#[path = "../../providers/tests/common/mod.rs"]
mod common;

use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chemifree_application::{Application, ListQuery, transport_base64};
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use chemifree_providers::{FileDocumentRepository, LocalCapabilities};
use serde_json::{Value, json};
use tempfile::TempDir;

type App = Application<LocalCapabilities, FileDocumentRepository>;
/// The result of a test or helper, so that a failed read is an error rather than a panic.
type TestResult<T = ()> = Result<T, Box<dyn Error>>;
/// A stored 3D coordinate: x, y and z.
type Triple = (f64, f64, f64);
/// One fixture case: its name, the stored coordinates of the three atoms as the file states them,
/// and the stored coordinates the import must read back.
type Case = (&'static str, [Option<Triple>; 3], [Option<Triple>; 3]);

/// The two formats that carry stored 3D coordinates in this file.
#[derive(Clone, Copy, Debug)]
enum Format {
    Cdxml,
    Cdx,
}

const FORMATS: [Format; 2] = [Format::Cdxml, Format::Cdx];

impl Format {
    /// The `format` name that the interchange operations take.
    fn name(self) -> &'static str {
        match self {
            Self::Cdxml => "cdxml",
            Self::Cdx => "cdx",
        }
    }
}

/// A page and a fragment of a file, by the ids that file states.
#[derive(Clone, Copy, Debug)]
struct Part {
    page: u64,
    fragment: u64,
}

/// The page and fragment that every fixture of this file draws.
const FIXTURE: Part = Part {
    page: 1,
    fragment: 2,
};

/// The 2D positions of the three atoms of the chain, in points.
const POSITIONS: [(f64, f64); 3] = [(0.0, 0.0), (30.0, 10.0), (-20.0, 40.0)];
/// The stored 3D positions of the three atoms as the file states them, in points.
const POINTS_3D: [Triple; 3] = [(10.0, 25.0, -41.25), (20.0, 0.0, 10.0), (-75.0, -80.0, 0.0)];
/// The stored coordinates, in angstrom, that `POINTS_3D` maps to: x / 20, -y / 20 and -z / 20, with
/// a zero stored as +0.0.
const ANGSTROM: [Triple; 3] = [(0.5, -1.25, 2.0625), (1.0, 0.0, -0.5), (-3.75, 4.0, 0.0)];
/// The node ids of the CDXML chain.
const CDXML_IDS: [usize; 3] = [10, 11, 12];
/// The node ids of the CDX chain.
const CDX_IDS: [u32; 3] = [3, 4, 5];

/// A fresh application over `path`, with the interchange codec.
fn open(path: &Path) -> App {
    Application::new(LocalCapabilities, FileDocumentRepository::new(path))
        .with_interchange_codec(LocalInterchangeCodec)
}

/// A fresh application over its own directory, which the caller keeps alive while it is used.
fn fresh() -> TestResult<(App, TempDir)> {
    let directory = tempfile::tempdir()?;
    let application = open(directory.path());
    Ok((application, directory))
}

/// Runs one request through the application, as its JSON reply. Every request gets its own id.
fn call(app: &App, operation: &str, parameters: Value) -> TestResult<Value> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let request_id = format!("g2-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let body = json!({"contract": 1, "request_id": request_id, "profile": "preserve-semantics",
                      "operation": operation, "parameters": parameters});
    Ok(serde_json::to_value(
        app.execute(body.to_string().as_bytes()),
    )?)
}

/// The number of documents the application holds.
fn count(app: &App) -> TestResult<usize> {
    Ok(app.list_documents(&ListQuery::default())?.documents.len())
}

/// The document view of `id` as it stands.
fn snapshot(app: &App, id: &str) -> TestResult<Value> {
    let reply = call(app, "document.snapshot", json!({"document_id": id}))?;
    Ok(reply["result"]["document"].clone())
}

/// The revision of document `id` as it stands.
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
        "document.transaction",
        json!({"document_id": id, "expected_revision": expected_revision, "commands": commands}),
    )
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

/// The atom with `id` in a document view.
fn atom_by_id<'a>(document: &'a Value, id: &str) -> TestResult<&'a Value> {
    let atom = items(document, "atoms")?
        .iter()
        .find(|atom| atom["id"] == id)
        .ok_or_else(|| format!("atom {id} is not in the document"))?;
    Ok(atom)
}

/// The stored 3D coordinate of each atom in `ids`, read from the atoms of `document`.
fn xyz_of_atoms(document: &Value, ids: &[String]) -> TestResult<Vec<Option<Triple>>> {
    let mut found = Vec::new();
    for id in ids {
        found.push(xyz_triple(&atom_by_id(document, id)?["xyz"])?);
    }
    Ok(found)
}

/// The atom ids of a created or re-read drawing, in mapping order (the order of the source).
fn mapped_ids(reply: &Value) -> TestResult<Vec<String>> {
    let mut ids = Vec::new();
    for mapping in items(&reply["result"]["interchange_mapping"], "atoms")? {
        let id = mapping["target_id"]
            .as_str()
            .ok_or("a mapping entry has no target_id")?;
        ids.push(id.to_owned());
    }
    Ok(ids)
}

/// The stored 3D coordinate of each atom of a created or re-read drawing, in mapping order.
fn mapped_xyz(reply: &Value) -> TestResult<Vec<Option<Triple>>> {
    xyz_of_atoms(&reply["result"]["document"], &mapped_ids(reply)?)
}

/// The stored 3D coordinate of each atom in `ids`, read from the positions of a native version 38
/// file. A position names its atom by id.
fn file_xyz(raw: &Value, ids: &[String]) -> TestResult<Vec<Option<Triple>>> {
    let positions = items(&raw["document"], "positions")?;
    let mut found = Vec::new();
    for id in ids {
        let position = positions
            .iter()
            .find(|position| position["atom"] == id.as_str())
            .ok_or_else(|| format!("no stored position for atom {id}"))?;
        found.push(xyz_triple(&position["xyz"])?);
    }
    Ok(found)
}

/// The bit patterns of stored coordinates, so that a signed zero is a difference.
fn bit_patterns(values: &[Option<Triple>]) -> Vec<Option<[u64; 3]>> {
    values
        .iter()
        .copied()
        .map(|value| value.map(|(x, y, z)| [x.to_bits(), y.to_bits(), z.to_bits()]))
        .collect()
}

/// Runs `document.export` with `parameters`. A reply that asks for consent to its losses is
/// repeated with the digest it names, so the reply returned is the one that carries the content.
fn export(app: &App, parameters: Value) -> TestResult<Value> {
    let first = call(app, "document.export", parameters.clone())?;
    let digest = first["diagnostics"][0]["details"]["loss_digest"].clone();
    if first["outcome"] != "error" || !digest.is_string() {
        return Ok(first);
    }
    let mut accepted = parameters;
    accepted["accepted_losses"] = digest;
    call(app, "document.export", accepted)
}

/// The text of an export reply: CDXML text, or the CDX file in base64.
fn content(reply: &Value) -> TestResult<&str> {
    let text = reply["result"]["content"]
        .as_str()
        .ok_or_else(|| format!("the reply has no content: {reply}"))?;
    Ok(text)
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

/// `text` with each ` xyz="..."` attribute removed.
fn without_xyz(text: &str) -> TestResult<String> {
    let mut stripped = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(" xyz=\"") {
        stripped.push_str(before);
        let (_, tail) = after
            .split_once('"')
            .ok_or("an xyz attribute has no closing quote")?;
        rest = tail;
    }
    stripped.push_str(rest);
    Ok(stripped)
}

/// A value in points as the CDX 1/65536 pt INT32. Every value the fixtures write is exact in this
/// form.
fn fixed(points: f64) -> i32 {
    (points * 65536.0) as i32
}

/// One CDXML node: its id, its 2D position in points (`p`) and its stored 3D position in points
/// (`xyz`), each written when given. The `xyz` attribute follows `p`, as a file writes it.
fn cdxml_node(id: usize, position: Option<(f64, f64)>, xyz: Option<Triple>) -> String {
    let mut node = format!("<n id=\"{id}\"");
    if let Some((x, y)) = position {
        node += &format!(" p=\"{x} {y}\"");
    }
    if let Some((x, y, z)) = xyz {
        node += &format!(" xyz=\"{x} {y} {z}\"");
    }
    node + " Element=\"6\"/>"
}

/// A CDXML file of page 1 and fragment 2 holding `nodes`, with a single bond between each pair of
/// node ids in `bonds`.
fn cdxml_file(nodes: &[String], bonds: &[(usize, usize)]) -> String {
    let mut text = String::from("<CDXML><page id=\"1\"><fragment id=\"2\">");
    for node in nodes {
        text.push_str(node);
    }
    for (index, (begin, end)) in bonds.iter().enumerate() {
        text += &format!(
            "<b id=\"{}\" B=\"{begin}\" E=\"{end}\" Order=\"1\"/>",
            100 + index
        );
    }
    text + "</fragment></page></CDXML>"
}

/// One CDX node: its id, its 2D position (0x0200) and its stored 3D position (0x0201), each
/// written when given. The element is carbon.
fn cdx_node(id: u32, position: Option<(f64, f64)>, xyz: Option<Triple>) -> Vec<u8> {
    let mut parts = Vec::new();
    if let Some((x, y)) = position {
        parts.push(common::prop(0x0200, &common::point(x, y)));
    }
    parts.push(common::prop(0x0402, &common::i16le(6)));
    if let Some((x, y, z)) = xyz {
        // The public layout states the three INT32 values in the order z, y, x.
        let mut bytes = common::i32le(fixed(z)).to_vec();
        bytes.extend(common::i32le(fixed(y)));
        bytes.extend(common::i32le(fixed(x)));
        parts.push(common::prop(0x0201, &bytes));
    }
    common::obj(0x8004, id, &parts)
}

/// A CDX single bond from node `begin` to node `end`.
fn cdx_bond(id: u32, begin: u32, end: u32) -> Vec<u8> {
    let parts = [
        common::prop(0x0604, &common::u32le(begin)),
        common::prop(0x0605, &common::u32le(end)),
        common::prop(0x0600, &common::u16le(1)),
    ];
    common::obj(0x8005, id, &parts)
}

/// A CDX file, base64 as the import reads it, of page 1 and fragment 2 holding `nodes`, with a
/// single bond between each pair of node ids in `bonds`.
fn cdx_file(nodes: &[Vec<u8>], bonds: &[(u32, u32)]) -> String {
    let mut children = nodes.to_vec();
    for (id, (begin, end)) in (6_u32..).zip(bonds) {
        children.push(cdx_bond(id, *begin, *end));
    }
    let fragment = common::obj(0x8003, 2, &children);
    let page = common::obj(0x8001, 1, &[fragment]);
    transport_base64::encode(&common::file(0, &[page]))
}

/// The three-carbon chain in `format`, with the 2D positions `positions` (points; `None` omits
/// one) and the stored 3D positions `xyz` (points; `None` omits one). The first two atoms and the
/// last two are bonded.
fn chain(format: Format, positions: [Option<(f64, f64)>; 3], xyz: [Option<Triple>; 3]) -> String {
    match format {
        Format::Cdxml => {
            let nodes: Vec<String> = CDXML_IDS
                .into_iter()
                .zip(positions)
                .zip(xyz)
                .map(|((id, position), stored)| cdxml_node(id, position, stored))
                .collect();
            cdxml_file(&nodes, &[(10, 11), (11, 12)])
        }
        Format::Cdx => {
            let nodes: Vec<Vec<u8>> = CDX_IDS
                .into_iter()
                .zip(positions)
                .zip(xyz)
                .map(|((id, position), stored)| cdx_node(id, position, stored))
                .collect();
            cdx_file(&nodes, &[(3, 4), (4, 5)])
        }
    }
}

/// A CDXML file of one carbon at the origin with the stored 3D position `xyz` (points).
fn single_atom(xyz: Triple) -> String {
    cdxml_file(&[cdxml_node(10, Some((0.0, 0.0)), Some(xyz))], &[])
}

/// Previews `part` of `source` in `format`.
fn preview(app: &App, format: Format, source: &str, part: Part) -> TestResult<Value> {
    call(
        app,
        "document.import",
        json!({"mode": "preview", "format": format.name(), "source": source, "title": "S",
               "page_id": part.page, "fragment_id": part.fragment}),
    )
}

/// Creates the drawing `part` of `source` from the preview that `digest` names. `accept_loss` is
/// the caller's consent to the losses that creation reports.
fn create(
    app: &App,
    format: Format,
    source: &str,
    part: Part,
    digest: &str,
    accept_loss: bool,
) -> TestResult<Value> {
    call(
        app,
        "document.import",
        json!({"mode": "create", "format": format.name(), "source": source, "title": "S",
               "page_id": part.page, "fragment_id": part.fragment, "preview_digest": digest,
               "accept_loss": accept_loss}),
    )
}

/// The preview digest of a preview reply, or the refusal it is when there is none.
fn digest_of(previewed: &Value) -> TestResult<String> {
    let digest = previewed["result"]["preview_digest"]
        .as_str()
        .ok_or_else(|| format!("the preview was refused: {previewed}"))?;
    Ok(digest.to_owned())
}

/// Previews `part` of `source` and creates it, accepting its losses. Returns the preview and the
/// creation, which is `null` when the preview was refused.
fn import(app: &App, format: Format, source: &str, part: Part) -> TestResult<(Value, Value)> {
    let previewed = preview(app, format, source, part)?;
    let digest = previewed["result"]["preview_digest"]
        .as_str()
        .map(str::to_owned);
    let Some(digest) = digest else {
        return Ok((previewed, Value::Null));
    };
    let created = create(app, format, source, part, &digest, true)?;
    Ok((previewed, created))
}

/// Reads the first drawing of `source` in `format` and creates it, accepting its losses. The page
/// and fragment come from the read, so that a file this codec wrote is read back as it states them.
fn reimport(app: &App, format: Format, source: &str) -> TestResult<Value> {
    let read = call(
        app,
        "document.import",
        json!({"mode": "read", "format": format.name(), "source": source}),
    )?;
    let choice = &read["result"]["choices"][0];
    let part = Part {
        page: choice["page_id"]
            .as_u64()
            .ok_or("the file has no page id")?,
        fragment: choice["fragment_id"]
            .as_u64()
            .ok_or("the file has no fragment id")?,
    };
    let (_, created) = import(app, format, source, part)?;
    Ok(created)
}

/// The id of the drawing that a creation reply made.
fn document_id(created: &Value) -> TestResult<String> {
    let id = created["result"]["document"]["id"]
        .as_str()
        .ok_or_else(|| format!("no created document in {created}"))?;
    Ok(id.to_owned())
}

/// Asserts that a creation reply made a drawing.
fn assert_created(created: &Value, context: &str) {
    assert!(
        matches!(created["outcome"].as_str(), Some("ok" | "partial")),
        "{context}: {created}"
    );
}

/// The stored coordinates of the all, partial and none fixtures are the angstrom values of the
/// mapping for the atoms that carry a position, and absent for the others. The partial import
/// reports exactly one retained loss that states its count, and the other imports report none.
#[test]
fn import_stores_xyz_all_partial_none() -> TestResult {
    let cases: [Case; 3] = [
        ("all", POINTS_3D.map(Some), ANGSTROM.map(Some)),
        (
            "partial",
            [Some(POINTS_3D[0]), Some(POINTS_3D[1]), None],
            [Some(ANGSTROM[0]), Some(ANGSTROM[1]), None],
        ),
        ("none", [None; 3], [None; 3]),
    ];
    for format in FORMATS {
        for (case, xyz, expected) in cases {
            let context = format!("{}, {case}", format.name());
            let (app, _directory) = fresh()?;
            let source = chain(format, POSITIONS.map(Some), xyz);
            let (_, created) = import(&app, format, &source, FIXTURE)?;
            assert_created(&created, &context);
            let stored = mapped_xyz(&created)?;
            assert_eq!(
                bit_patterns(&stored),
                bit_patterns(&expected),
                "{context}: stored {stored:?}"
            );
            let partial = losses_named(&created, "coordinates_3d_partial")?;
            if case == "partial" {
                let [loss] = partial.as_slice() else {
                    return Err(format!("{context}: one partial loss expected in {created}").into());
                };
                let reason = loss["reason"].as_str().ok_or("the loss has no reason")?;
                assert!(reason.contains("2 of 3 atoms"), "{context}: {reason}");
                assert_eq!(loss["disposition"], "retained", "{context}: {loss}");
                assert_eq!(loss["semantic_impact"], "geometry", "{context}: {loss}");
            } else {
                assert!(partial.is_empty(), "{context}: {created}");
            }
            assert!(
                losses_named(&created, "unprojected_property")?.is_empty(),
                "{context}: {created}"
            );
            if case == "none" {
                assert!(
                    !created.to_string().contains("\"xyz\""),
                    "{context}: {created}"
                );
            }
        }
    }
    Ok(())
}

/// The stored coordinate is x / 20, -y / 20 and -z / 20, and a zero that the mapping produces is
/// stored as +0.0, in both formats.
#[test]
fn import_axis_mapping_and_positive_zero() -> TestResult {
    for format in FORMATS {
        let context = format.name();
        let (app, _directory) = fresh()?;
        let source = chain(format, POSITIONS.map(Some), POINTS_3D.map(Some));
        let (_, created) = import(&app, format, &source, FIXTURE)?;
        let stored = mapped_xyz(&created)?;
        let [first, second, third] = stored.as_slice() else {
            return Err(format!("{context}: three atoms expected, got {stored:?}").into());
        };
        assert_eq!(
            *first,
            Some(ANGSTROM[0]),
            "{context}: the first atom has y and z negated"
        );
        let Some((_, second_y, _)) = *second else {
            return Err(format!("{context}: the second atom has no stored coordinate").into());
        };
        assert_eq!(
            second_y.to_bits(),
            0.0_f64.to_bits(),
            "{context}: a zero y is stored as +0.0"
        );
        let Some((_, _, third_z)) = *third else {
            return Err(format!("{context}: the third atom has no stored coordinate").into());
        };
        assert_eq!(
            third_z.to_bits(),
            0.0_f64.to_bits(),
            "{context}: a zero z is stored as +0.0"
        );
    }
    Ok(())
}

/// A stored coordinate of 10000 angstrom is inside the bound. A coordinate of 10000.5 is refused in
/// each axis, with the code of the refusal and nothing created, in the preview and in the creation.
#[test]
fn import_bound_is_inclusive_at_10000_angstrom() -> TestResult {
    let (app, _directory) = fresh()?;
    let (_, created) = import(
        &app,
        Format::Cdxml,
        &single_atom((200000.0, 0.0, 0.0)),
        FIXTURE,
    )?;
    assert_created(&created, "the bound is inclusive");
    assert_eq!(
        bit_patterns(&mapped_xyz(&created)?),
        bit_patterns(&[Some((10000.0, 0.0, 0.0))]),
        "{created}"
    );
    for beyond in [
        (200010.0, 0.0, 0.0),
        (0.0, -200010.0, 0.0),
        (0.0, 0.0, 200010.0),
    ] {
        let (app, _directory) = fresh()?;
        let source = single_atom(beyond);
        let previewed = preview(&app, Format::Cdxml, &source, FIXTURE)?;
        assert_eq!(previewed["outcome"], "error", "{beyond:?}: {previewed}");
        assert_eq!(
            previewed["diagnostics"][0]["code"], "coordinates_3d_invalid",
            "{beyond:?}: {previewed}"
        );
        assert!(previewed["result"].is_null(), "{beyond:?}: {previewed}");
        let refused = create(&app, Format::Cdxml, &source, FIXTURE, &"0".repeat(64), true)?;
        assert_eq!(
            refused["diagnostics"][0]["code"], "coordinates_3d_invalid",
            "{beyond:?}: {refused}"
        );
        assert_eq!(
            count(&app)?,
            0,
            "{beyond:?}: a refused import created a document"
        );
    }
    Ok(())
}

/// A stored coordinate on a node without a 2D position keeps the refusal `missing_position`, and
/// nothing is created. The 2D position is never derived from the 3D one.
#[test]
fn xyz_without_p_keeps_missing_position() -> TestResult {
    for format in FORMATS {
        let context = format.name();
        let (app, _directory) = fresh()?;
        let positions = [None, Some(POSITIONS[1]), Some(POSITIONS[2])];
        let source = chain(format, positions, [Some(POINTS_3D[0]), None, None]);
        let previewed = preview(&app, format, &source, FIXTURE)?;
        assert_eq!(
            previewed["diagnostics"][0]["code"], "missing_position",
            "{context}: {previewed}"
        );
        assert!(previewed["result"].is_null(), "{context}: {previewed}");
        assert_eq!(
            count(&app)?,
            0,
            "{context}: a refused import created a document"
        );
    }
    Ok(())
}

/// The partial drawing's one loss is a retained notice that needs no consent, so its creation
/// does not need `accept_loss`. This records the spec for the stated import behavior; it fails
/// while the creation gate refuses every reported loss without acceptance.
#[test]
fn partial_import_needs_the_same_consent_as_other_import_losses() -> TestResult {
    for format in FORMATS {
        let context = format.name();
        let (app, _directory) = fresh()?;
        let source = chain(
            format,
            POSITIONS.map(Some),
            [Some(POINTS_3D[0]), Some(POINTS_3D[1]), None],
        );
        let previewed = preview(&app, format, &source, FIXTURE)?;
        let digest = digest_of(&previewed)?;
        let refused = create(&app, format, &source, FIXTURE, &digest, false)?;
        assert_eq!(
            refused["diagnostics"][0]["code"], "loss_consent_required",
            "{context}: every reported import loss needs accept_loss: {refused}"
        );
        let created = create(&app, format, &source, FIXTURE, &digest, true)?;
        assert!(
            matches!(created["outcome"].as_str(), Some("ok" | "partial")),
            "{context}: the accepted partial import is created: {created}"
        );
    }
    Ok(())
}

/// A drawing with stored coordinates exports them in CDXML and CDX with no 3D loss, writes only the
/// atoms that carry one, and reads back the same bits on the same atoms.
#[test]
fn export_round_trip_writes_xyz_without_3d_loss() -> TestResult {
    let cases: [Case; 2] = [
        ("all", POINTS_3D.map(Some), ANGSTROM.map(Some)),
        (
            "partial",
            [Some(POINTS_3D[0]), Some(POINTS_3D[1]), None],
            [Some(ANGSTROM[0]), Some(ANGSTROM[1]), None],
        ),
    ];
    for format in FORMATS {
        for (case, xyz, expected) in cases {
            let context = format!("{}, {case}", format.name());
            let (app, _directory) = fresh()?;
            let source = chain(format, POSITIONS.map(Some), xyz);
            let (_, created) = import(&app, format, &source, FIXTURE)?;
            let id = document_id(&created)?;
            let exported = export(&app, json!({"format": format.name(), "document_id": id}))?;
            assert!(
                matches!(exported["outcome"].as_str(), Some("ok" | "partial")),
                "{context}: {exported}"
            );
            assert!(
                losses_named(&exported, "coordinates_3d_not_written")?.is_empty(),
                "{context}: {exported}"
            );
            assert!(
                losses_named(&exported, "coordinates_3d_partial")?.is_empty(),
                "{context}: {exported}"
            );
            let text = content(&exported)?;
            if matches!(format, Format::Cdxml) {
                let with_xyz = expected.iter().filter(|xyz| xyz.is_some()).count();
                assert_eq!(
                    text.matches(" xyz=\"").count(),
                    with_xyz,
                    "{context}: {text}"
                );
                assert!(text.contains("xyz=\"10 25 -41.25\""), "{context}: {text}");
            }
            let reread = reimport(&app, format, text)?;
            assert_eq!(
                bit_patterns(&mapped_xyz(&reread)?),
                bit_patterns(&expected),
                "{context}: {reread}"
            );
        }
    }
    Ok(())
}

/// Without stored coordinates an export is byte-identical, also after coordinates were stored and
/// cleared, and its losses are unchanged.
#[test]
fn exports_without_xyz_are_byte_identical() -> TestResult {
    for format in FORMATS {
        let context = format.name();
        let (app, _directory) = fresh()?;
        let source = chain(format, POSITIONS.map(Some), [None; 3]);
        let (_, created) = import(&app, format, &source, FIXTURE)?;
        let id = document_id(&created)?;
        let before = export(&app, json!({"format": format.name(), "document_id": id}))?;
        store_xyz(&app, &id, &ANGSTROM.map(Some))?;
        let stored = export(&app, json!({"format": format.name(), "document_id": id}))?;
        assert_ne!(
            content(&stored)?,
            content(&before)?,
            "{context}: storing the coordinates changed nothing"
        );
        store_xyz(&app, &id, &[None; 3])?;
        let after = export(&app, json!({"format": format.name(), "document_id": id}))?;
        assert_eq!(
            content(&after)?,
            content(&before)?,
            "{context}: the export changed after the coordinates were cleared"
        );
        assert_eq!(
            after["loss_report"], before["loss_report"],
            "{context}: the losses changed"
        );
        if matches!(format, Format::Cdxml) {
            assert!(!content(&before)?.contains("xyz="), "{context}: {before}");
        }
    }
    Ok(())
}

/// Storing 3D coordinates leaves the 2D drawing of the CDXML export as it was: with each `xyz`
/// attribute removed, the export is the flat export, and the stored attribute follows the `p`
/// attribute of its own atom.
#[test]
fn export_keeps_2d_when_xyz_is_added() -> TestResult {
    let (app, _directory) = fresh()?;
    let source = chain(Format::Cdxml, POSITIONS.map(Some), [None; 3]);
    let (_, created) = import(&app, Format::Cdxml, &source, FIXTURE)?;
    let id = document_id(&created)?;
    let flat = export(&app, json!({"format": "cdxml", "document_id": id}))?;
    store_xyz(&app, &id, &ANGSTROM.map(Some))?;
    let spatial = export(&app, json!({"format": "cdxml", "document_id": id}))?;
    let spatial_text = content(&spatial)?;
    assert!(
        spatial_text.contains("p=\"0 0\" xyz=\"10 25 -41.25\""),
        "{spatial_text}"
    );
    assert_eq!(
        without_xyz(spatial_text)?,
        content(&flat)?,
        "the 2D drawing changed when the coordinates were stored"
    );
    Ok(())
}

/// A CDX export whose 3D coordinate needs more than 32 bits refuses with `out_of_range`, names the
/// 3D coordinate, and changes nothing. The CDXML export of the same drawing writes the value, and a
/// CDX export of 1600 angstrom, which fits, succeeds.
#[test]
fn cdx_export_beyond_int32_refuses_naming_3d() -> TestResult {
    let (app, _directory) = fresh()?;
    let source = chain(Format::Cdx, POSITIONS.map(Some), [None; 3]);
    let (_, created) = import(&app, Format::Cdx, &source, FIXTURE)?;
    let id = document_id(&created)?;
    store_xyz(&app, &id, &[Some((1700.0, 0.0, 0.0)), None, None])?;
    let before = revision(&app, &id)?;
    let refused = call(
        &app,
        "document.export",
        json!({"format": "cdx", "document_id": id}),
    )?;
    assert_eq!(refused["outcome"], "error", "{refused}");
    assert_eq!(
        refused["diagnostics"][0]["code"], "out_of_range",
        "{refused}"
    );
    let message = refused["diagnostics"][0]["message"]
        .as_str()
        .ok_or("the refusal has no message")?;
    assert!(message.contains("3D coordinate"), "{refused}");
    assert!(refused["result"].is_null(), "{refused}");
    assert_eq!(
        revision(&app, &id)?,
        before,
        "the refused export changed the document"
    );
    let cdxml = export(&app, json!({"format": "cdxml", "document_id": id}))?;
    assert!(content(&cdxml)?.contains("xyz=\"34000 0 0\""), "{cdxml}");
    store_xyz(&app, &id, &[Some((1600.0, 0.0, 0.0)), None, None])?;
    let fits = export(&app, json!({"format": "cdx", "document_id": id}))?;
    assert!(
        matches!(fits["outcome"].as_str(), Some("ok" | "partial")),
        "{fits}"
    );
    Ok(())
}

/// A CDX 3D coordinate that the 1/65536 pt grid rounds needs the precision consent before its
/// content is returned, and the value it reads back as is the rounded one.
#[test]
fn cdx_rounding_of_3d_needs_precision_consent() -> TestResult {
    let (app, _directory) = fresh()?;
    let source = chain(Format::Cdx, POSITIONS.map(Some), [None; 3]);
    let (_, created) = import(&app, Format::Cdx, &source, FIXTURE)?;
    let id = document_id(&created)?;
    store_xyz(&app, &id, &[Some((0.00001, 0.0, 0.0)), None, None])?;
    let first = call(
        &app,
        "document.export",
        json!({"format": "cdx", "document_id": id}),
    )?;
    assert_eq!(
        first["diagnostics"][0]["code"], "loss_consent_required",
        "{first}"
    );
    let features: Vec<&str> = items(&first["diagnostics"][0]["details"], "features")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(features.contains(&"precision"), "{first}");
    assert!(
        features
            .iter()
            .all(|feature| !feature.starts_with("coordinates_3d")),
        "{first}"
    );
    let digest = first["diagnostics"][0]["details"]["loss_digest"]
        .as_str()
        .ok_or("the refusal has no loss_digest")?;
    let mut accepted = json!({"format": "cdx", "document_id": id});
    accepted["accepted_losses"] = json!(digest);
    let reply = call(&app, "document.export", accepted)?;
    let reread = reimport(&app, Format::Cdx, content(&reply)?)?;
    let rounded = (13.0 / 65536.0) / 20.0;
    assert_eq!(
        bit_patterns(&mapped_xyz(&reread)?),
        bit_patterns(&[Some((rounded, 0.0, 0.0)), None, None]),
        "{reread}"
    );
    Ok(())
}

/// Two sources that differ only in the stored z of one atom have different preview digests. A
/// creation of the second under the first digest is refused as changed, and creates nothing.
#[test]
fn preview_digest_binds_xyz() -> TestResult {
    let (app, _directory) = fresh()?;
    let rest = [Some(POINTS_3D[1]), Some(POINTS_3D[2])];
    let first_source = chain(
        Format::Cdxml,
        POSITIONS.map(Some),
        [Some((10.0, 25.0, -41.25)), rest[0], rest[1]],
    );
    let second_source = chain(
        Format::Cdxml,
        POSITIONS.map(Some),
        [Some((10.0, 25.0, -40.0)), rest[0], rest[1]],
    );
    let first = preview(&app, Format::Cdxml, &first_source, FIXTURE)?;
    let second = preview(&app, Format::Cdxml, &second_source, FIXTURE)?;
    let first_digest = digest_of(&first)?;
    let second_digest = digest_of(&second)?;
    assert_ne!(
        first_digest, second_digest,
        "the digest does not bind the stored z"
    );
    let before = count(&app)?;
    let refused = create(
        &app,
        Format::Cdxml,
        &second_source,
        FIXTURE,
        &first_digest,
        true,
    )?;
    assert_eq!(
        refused["diagnostics"][0]["code"], "preview_changed",
        "{refused}"
    );
    assert_eq!(
        count(&app)?,
        before,
        "the refused creation created a document"
    );
    Ok(())
}

/// An imported 3D CDXML is saved as version 38 with the stored coordinate of each of its atoms, and
/// a second application over the same directory reads the same bits back.
#[test]
fn native_v38_save_of_imported_3d_cdxml() -> TestResult {
    let (app, directory) = fresh()?;
    let source = chain(Format::Cdxml, POSITIONS.map(Some), POINTS_3D.map(Some));
    let (_, created) = import(&app, Format::Cdxml, &source, FIXTURE)?;
    let id = document_id(&created)?;
    let ids = mapped_ids(&created)?;
    let expected = bit_patterns(&ANGSTROM.map(Some));
    let path = directory
        .path()
        .join("documents")
        .join(format!("{id}.json"));
    let raw: Value = serde_json::from_slice(&fs::read(&path)?)?;
    assert_eq!(raw["format_version"], 38, "{}", path.display());
    assert_eq!(
        bit_patterns(&file_xyz(&raw, &ids)?),
        expected,
        "{}",
        path.display()
    );
    let reopened = open(directory.path());
    let document = snapshot(&reopened, &id)?;
    assert_eq!(
        bit_patterns(&xyz_of_atoms(&document, &ids)?),
        expected,
        "{document}"
    );
    Ok(())
}
