//! Stored 3D node coordinates in the CDXML and CDX codecs, and the domain rule that keeps them
//! on nodes. A node's `xyz` (CDXML) and 0x0201 (CDX) are points in the same space as `p`. The
//! CDX byte order (z, y, x) and the axis orientation follow the REA analysis and are not
//! verified against a real node sample; these tests pin the mapping the codecs implement.

mod common;

use chemifree_application::interchange_codec::{
    InterchangeCodec, InterchangeError, InterchangeFormat, InterchangeWrite,
};
use chemifree_application::interchange_contract::{PropertyKindDto, PropertyValueDto};
use chemifree_application::{Loss, LossConsent, LossDisposition};
use chemifree_domain::interchange::{
    Content, Document, Object, ObjectKind, Property, PropertyKind, PropertyValue, ValidationError,
    XmlName,
};
use chemifree_providers::cdx;
use chemifree_providers::cdxml::{self, CdxmlError};
use chemifree_providers::interchange_codec::LocalInterchangeCodec;
use common::*;
use serde_json::{from_value, json, to_value};
use std::error::Error;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The offset of the first property of the node in `with_node`: the 28-byte header, then four
/// object headers of 6 bytes each (document, page, fragment, node).
const NODE_PROPERTY_OFFSET: u64 = 28 + 6 + 6 + 6 + 6;

/// Three INT32 values of a 0x0201 property, in the file's z, y, x order, in 1/65536 point. The
/// inputs must be exact in that unit. The bytes are built here, not by the codec under test.
fn xyz_bytes(x: f64, y: f64, z: f64) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(12);
    for value in [z, y, x] {
        let steps = value * 65536.0;
        assert!(
            steps.fract() == 0.0 && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&steps),
            "{value} point is not an exact INT32 in 1/65536 point"
        );
        bytes.extend_from_slice(&(steps as i32).to_le_bytes());
    }
    bytes
}

/// A CDX file with one page, one fragment, and one node carrying `node_parts`.
fn with_node(node_parts: &[Vec<u8>]) -> Vec<u8> {
    file(
        0,
        &[obj(
            0x8001,
            1,
            &[obj(0x8003, 2, &[obj(0x8004, 3, node_parts)])],
        )],
    )
}

fn read_cdx(bytes: &[u8]) -> Result<Object, cdx::CdxError> {
    cdx::read(bytes).map(|file| file.document().root().clone())
}

fn refused_cdx(bytes: &[u8]) -> TestResult<cdx::CdxError> {
    match read_cdx(bytes) {
        Err(error) => Ok(error),
        Ok(_) => Err("the CDX file must be refused".into()),
    }
}

/// A CDXML document with one node: `p` is its 2D position and `xyz` its stored 3D position.
fn node_text(p: &str, xyz: &str) -> String {
    format!(
        r#"<CDXML><page id="1"><fragment id="2"><n id="3" p="{p}" xyz="{xyz}"/></fragment></page></CDXML>"#
    )
}

fn refused_cdxml(text: &str) -> TestResult<CdxmlError> {
    match cdxml::read(text) {
        Err(error) => Ok(error),
        Ok(_) => Err(format!("the CDXML must be refused: {text}").into()),
    }
}

fn from_cdxml_text(text: &str) -> Result<Document, InterchangeError> {
    LocalInterchangeCodec
        .read(InterchangeFormat::Cdxml, text.as_bytes())
        .map(|read| read.document)
}

fn reread_cdx(bytes: &[u8]) -> Result<Document, InterchangeError> {
    LocalInterchangeCodec
        .read(InterchangeFormat::Cdx, bytes)
        .map(|read| read.document)
}

fn write_cdx(document: &Document) -> Result<InterchangeWrite, InterchangeError> {
    LocalInterchangeCodec.write(InterchangeFormat::Cdx, document, None, false)
}

fn write_cdxml(document: &Document) -> Result<InterchangeWrite, InterchangeError> {
    LocalInterchangeCodec.write(InterchangeFormat::Cdxml, document, None, false)
}

/// The refusal of a write. A write that succeeds fails the test.
fn refusal(result: Result<InterchangeWrite, InterchangeError>) -> TestResult<InterchangeError> {
    match result {
        Err(error) => Ok(error),
        Ok(written) => Err(format!(
            "the write must be refused, but it produced {} bytes",
            written.bytes.len()
        )
        .into()),
    }
}

fn precision_losses(written: &InterchangeWrite) -> Vec<&Loss> {
    written
        .loss_report
        .iter()
        .filter(|loss| loss.feature == "precision")
        .collect()
}

/// Every object of a tree, the root first, in document order.
fn descendants(root: &Object) -> Vec<&Object> {
    let mut found = vec![root];
    for child in &root.children {
        if let Content::Object(child) = child {
            found.extend(descendants(child));
        }
    }
    found
}

fn first_of_kind<'a>(root: &'a Object, kind: &ObjectKind) -> TestResult<&'a Object> {
    descendants(root)
        .into_iter()
        .find(|object| &object.kind == kind)
        .ok_or_else(|| format!("no {kind:?} object in the tree").into())
}

fn has_kind(root: &Object, kind: &PropertyKind) -> bool {
    descendants(root).iter().any(|object| {
        object
            .properties
            .iter()
            .any(|property| &property.kind == kind)
    })
}

fn value_of<'a>(object: &'a Object, kind: &PropertyKind) -> Option<&'a PropertyValue> {
    object
        .properties
        .iter()
        .find(|property| &property.kind == kind)
        .map(|property| &property.value)
}

#[test]
fn cdx_reads_node_3d_position_in_z_y_x_order() -> TestResult {
    let bytes = with_node(&[
        prop(0x0200, &point(10.0, 20.0)),
        prop(
            0x0201,
            &[i32le(-2_703_360), i32le(1_638_400), i32le(655_360)].concat(),
        ),
    ]);
    let root = read_cdx(&bytes)?;
    let node = first_of_kind(&root, &ObjectKind::Node)?;
    assert_eq!(
        value_of(node, &PropertyKind::Position3d),
        Some(&PropertyValue::Point3d {
            x: 10.0,
            y: 25.0,
            z: -41.25,
        }),
        "the first INT32 is z, the second y and the third x, in 1/65536 point"
    );
    Ok(())
}

#[test]
fn cdx_3d_position_of_wrong_width_is_refused_with_offset() -> TestResult {
    for data in [&[0_u8; 8][..], &[0_u8; 16][..]] {
        let error = refused_cdx(&with_node(&[prop(0x0201, data)]))?;
        assert_eq!(
            error.code,
            "invalid_property",
            "a 0x0201 of {} bytes",
            data.len()
        );
        assert_eq!(
            error.offset,
            Some(NODE_PROPERTY_OFFSET),
            "a 0x0201 of {} bytes",
            data.len()
        );
    }
    Ok(())
}

#[test]
fn node_3d_position_on_other_objects_stays_opaque() -> TestResult {
    // CDX: a 0x0201 on a text object is kept as the bytes it was written with.
    let data = xyz_bytes(1.0, 2.0, 3.0);
    let label = obj(
        0x8006,
        6,
        &[
            prop(0x0200, &point(40.0, 50.0)),
            prop(0x0201, &data),
            prop(0x0700, &styled(&[(3, 1, 200, 2, b"A")])),
        ],
    );
    let bytes = file(
        0,
        &[
            prop(0x0100, &font_table(1, &[(3, 1252, "Arial")])),
            prop(
                0x0300,
                &color_table(&[[65535, 65535, 65535], [0, 0, 0], [65535, 0, 0]]),
            ),
            obj(0x8001, 1, &[label]),
        ],
    );
    let root = read_cdx(&bytes)?;
    let text = first_of_kind(&root, &ObjectKind::Text)?;
    assert_eq!(
        value_of(text, &PropertyKind::UnknownBinary(0x0201)),
        Some(&PropertyValue::Bytes(data)),
        "0x0201 on a text object is uninterpreted and kept as written"
    );
    assert!(
        !has_kind(&root, &PropertyKind::Position3d),
        "a text object must not carry a Position3d"
    );

    // CDXML: xyz on a text object is an unknown attribute, kept as written.
    let text_xml =
        r#"<CDXML><page id="1"><t id="5" p="1 2" xyz="1 2 3"><s>A</s></t></page></CDXML>"#;
    let document = cdxml::read(text_xml)?;
    let root = document.document().root();
    let text = first_of_kind(root, &ObjectKind::Text)?;
    let unknown_xyz = PropertyKind::UnknownXml(XmlName {
        namespace: None,
        local: "xyz".to_owned(),
    });
    assert_eq!(
        value_of(text, &unknown_xyz),
        Some(&PropertyValue::Text("1 2 3".to_owned())),
        "xyz on a text object stays an unknown attribute, as written"
    );
    assert!(
        !has_kind(root, &PropertyKind::Position3d),
        "a text object must not carry a Position3d"
    );

    // CDXML: a namespaced xyz on a node is an unknown attribute in its namespace.
    let namespaced_xml = r#"<CDXML xmlns:q="urn:example:q"><page id="1"><fragment id="2"><n id="3" p="0 0" q:xyz="1 2 3"/></fragment></page></CDXML>"#;
    let document = cdxml::read(namespaced_xml)?;
    let root = document.document().root();
    let node = first_of_kind(root, &ObjectKind::Node)?;
    let namespaced_xyz = PropertyKind::UnknownXml(XmlName {
        namespace: Some("urn:example:q".to_owned()),
        local: "xyz".to_owned(),
    });
    assert_eq!(
        value_of(node, &namespaced_xyz),
        Some(&PropertyValue::Text("1 2 3".to_owned())),
        "a namespaced xyz stays an unknown attribute in its namespace"
    );
    assert!(
        !has_kind(root, &PropertyKind::Position3d),
        "a namespaced xyz must not become a Position3d"
    );
    Ok(())
}

#[test]
fn cdxml_reads_node_xyz_as_points() -> TestResult {
    let document = cdxml::read(&node_text("0 0", "10 25 -41.25"))?;
    let node = first_of_kind(document.document().root(), &ObjectKind::Node)?;
    assert_eq!(
        value_of(node, &PropertyKind::Position3d),
        Some(&PropertyValue::Point3d {
            x: 10.0,
            y: 25.0,
            z: -41.25,
        }),
        "xyz is read in points, with no conversion and no sign change"
    );
    Ok(())
}

#[test]
fn cdxml_malformed_xyz_is_refused() -> TestResult {
    for value in ["1 2", "1 2 3 4", "a b c", "NaN 0 0", "inf 0 0", ""] {
        let error = refused_cdxml(&node_text("0 0", value))?;
        assert_eq!(error.code, "invalid_property", "xyz={value:?}");
    }
    Ok(())
}

#[test]
fn cdx_writes_node_3d_position_in_z_y_x_order() -> TestResult {
    let document = from_cdxml_text(&node_text("10 20", "10 25 -41.25"))?;
    let written = write_cdx(&document)?;
    let expected = [
        prop(0x0200, &point(10.0, 20.0)),
        prop(0x0201, &xyz_bytes(10.0, 25.0, -41.25)),
    ]
    .concat();
    assert!(
        written
            .bytes
            .windows(expected.len())
            .any(|window| window == expected.as_slice()),
        "the 3D property must follow the 2D property immediately, as z, y, x"
    );
    assert!(
        precision_losses(&written).is_empty(),
        "exact values need no rounding loss, got {:?}",
        written.loss_report
    );
    assert_eq!(
        reread_cdx(&written.bytes)?,
        document,
        "the CDX file must reread to the document it was written from"
    );
    Ok(())
}

#[test]
fn cdx_3d_range_is_refused_not_clamped() -> TestResult {
    for value in ["32768 0 0", "0 -32768.5 0"] {
        let error = refusal(write_cdx(&from_cdxml_text(&node_text("0 0", value))?))?;
        assert_eq!(error.code, "out_of_range", "xyz={value}");
        assert!(
            error.message.contains("3D coordinate"),
            "xyz={value} must name the 3D coordinate: {}",
            error.message
        );
    }
    // -32768 point is the lower bound of the INT32 range and is stored, not clamped.
    let written = write_cdx(&from_cdxml_text(&node_text("0 0", "0 0 -32768"))?)?;
    let expected = prop(0x0201, &xyz_bytes(0.0, 0.0, -32768.0));
    assert!(
        written
            .bytes
            .windows(expected.len())
            .any(|window| window == expected.as_slice()),
        "z -32768 point must be stored as the lower INT32 bound"
    );
    Ok(())
}

#[test]
fn cdx_3d_rounding_joins_the_coordinate_precision_loss() -> TestResult {
    for (text, rounded) in [
        (node_text("10 20", "0.1 0 0"), 1),
        (node_text("0.1 20", "0.1 0 0"), 2),
    ] {
        let written = write_cdx(&from_cdxml_text(&text)?)?;
        let losses = precision_losses(&written);
        let [loss] = losses.as_slice() else {
            return Err(format!(
                "{text}: one precision loss expected, found {}",
                losses.len()
            )
            .into());
        };
        assert_eq!(loss.disposition, LossDisposition::Normalized, "{text}");
        assert_eq!(loss.consent, LossConsent::Required, "{text}");
        let prefix = format!("{rounded} coordinate value(s)");
        assert!(
            loss.reason.starts_with(&prefix),
            "{text}: the reason must start with {prefix:?}, got {:?}",
            loss.reason
        );
    }
    Ok(())
}

#[test]
fn cdxml_writes_xyz_after_p_with_the_p_number_format() -> TestResult {
    let written = write_cdxml(&from_cdxml_text(&node_text("10 20", "10 25 -41.25"))?)?;
    assert!(
        written
            .loss_report
            .iter()
            .all(|loss| loss.consent == LossConsent::NotRequired),
        "the xyz output needs no consent: {:?}",
        written.loss_report
    );
    let text = String::from_utf8(written.bytes)?;
    assert!(
        text.contains(r#"p="10 20" xyz="10 25 -41.25""#),
        "xyz is written directly after p: {text}"
    );

    let written = write_cdxml(&from_cdxml_text(&node_text(
        "24.689999999999998 0.5",
        "24.689999999999998 0.5 1",
    ))?)?;
    let text = String::from_utf8(written.bytes)?;
    assert!(
        text.contains(r#"p="24.689999999999998 0.5" xyz="24.689999999999998 0.5 1""#),
        "p and the first two xyz values share one number format: {text}"
    );
    Ok(())
}

#[test]
fn cdxml_cdx_cdxml_keeps_point3d() -> TestResult {
    let first = from_cdxml_text(&node_text("10 20", "10 25 -41.25"))?;
    let cdx_bytes = write_cdx(&first)?.bytes;
    let reread = reread_cdx(&cdx_bytes)?;
    let text = String::from_utf8(write_cdxml(&reread)?.bytes)?;
    assert!(text.contains(r#"xyz="10 25 -41.25""#), "{text}");
    assert_eq!(
        from_cdxml_text(&text)?,
        first,
        "the CDXML written from the CDX reread must read back unchanged"
    );
    Ok(())
}

fn object(
    kind: ObjectKind,
    id: Option<u32>,
    properties: Vec<Property>,
    children: Vec<Content>,
) -> Object {
    Object {
        kind,
        id,
        properties,
        children,
    }
}

fn position3d(value: PropertyValue) -> Property {
    Property {
        kind: PropertyKind::Position3d,
        value,
    }
}

/// A document whose only page holds `children`.
fn document_with_page(children: Vec<Content>) -> Object {
    let page = object(ObjectKind::Page, Some(1), Vec::new(), children);
    object(
        ObjectKind::Document,
        None,
        Vec::new(),
        vec![Content::Object(page)],
    )
}

/// A document whose only page has one fragment holding one node with `properties`.
fn document_with_node(properties: Vec<Property>) -> Object {
    let node = object(ObjectKind::Node, Some(3), properties, Vec::new());
    let fragment = object(
        ObjectKind::Fragment,
        Some(2),
        Vec::new(),
        vec![Content::Object(node)],
    );
    document_with_page(vec![Content::Object(fragment)])
}

/// A text object, which is not a node, carrying a Position3d and one style run.
fn text_with_position3d() -> Object {
    let run = object(
        ObjectKind::StyleRun,
        None,
        Vec::new(),
        vec![Content::Text("A".to_owned())],
    );
    let text = object(
        ObjectKind::Text,
        Some(4),
        vec![position3d(PropertyValue::Point3d {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        })],
        vec![Content::Object(run)],
    );
    document_with_page(vec![Content::Object(text)])
}

#[test]
fn domain_validation_of_position3d() -> TestResult {
    let point3d = |z: f64| PropertyValue::Point3d { x: 1.0, y: 2.0, z };
    let cases = [
        (
            "on a text object",
            text_with_position3d(),
            ValidationError::InvalidProperty,
        ),
        (
            "with a 2D point value",
            document_with_node(vec![position3d(PropertyValue::Point { x: 1.0, y: 2.0 })]),
            ValidationError::InvalidProperty,
        ),
        (
            "with z NaN",
            document_with_node(vec![position3d(point3d(f64::NAN))]),
            ValidationError::InvalidProperty,
        ),
        (
            "with z infinite",
            document_with_node(vec![position3d(point3d(f64::INFINITY))]),
            ValidationError::InvalidProperty,
        ),
        (
            "twice on one node",
            document_with_node(vec![position3d(point3d(3.0)), position3d(point3d(4.0))]),
            ValidationError::DuplicateProperty,
        ),
    ];
    for (case, root, expected) in cases {
        assert_eq!(
            Document::new(root).err(),
            Some(expected),
            "a Position3d {case} must be refused"
        );
    }
    Ok(())
}

#[test]
fn one_position3d_on_a_node_is_accepted_and_kept() -> TestResult {
    let root = document_with_node(vec![position3d(PropertyValue::Point3d {
        x: 1.0,
        y: 2.0,
        z: 3.0,
    })]);
    let document = Document::new(root.clone())?;
    assert_eq!(
        document.root(),
        &root,
        "the node keeps its Position3d exactly"
    );
    Ok(())
}

#[test]
fn wire_dto_names_round_trip() -> TestResult {
    let kind = to_value(PropertyKindDto::from(PropertyKind::Position3d))?;
    assert_eq!(kind, json!({"type": "position3d"}));
    let kind_dto: PropertyKindDto = from_value(json!({"type": "position3d"}))?;
    assert_eq!(PropertyKind::from(kind_dto), PropertyKind::Position3d);

    let value = PropertyValue::Point3d {
        x: 1.0,
        y: 2.0,
        z: 3.0,
    };
    let wire = to_value(PropertyValueDto::from(value.clone()))?;
    assert_eq!(
        wire,
        json!({"type": "point3d", "value": {"x": 1.0, "y": 2.0, "z": 3.0}})
    );
    let value_dto: PropertyValueDto =
        from_value(json!({"type": "point3d", "value": {"x": 1.0, "y": 2.0, "z": 3.0}}))?;
    assert_eq!(PropertyValue::from(value_dto), value);
    Ok(())
}
