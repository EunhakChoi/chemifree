//! The MCP resources of the adapter: the advertised capabilities, the listing and its template, the reads against a
//! live API server, the command schema, the URIs that name no resource, and the errors of a read.
//!
//! A read goes through `resources::read`, the function that `read_resource` calls. A live case compares each read
//! with the reply that the API gives the same operation over HTTP, as the web editor's calls do. The failures that a
//! live server does not give (a reply over the size limit, an unsupported outcome) come from a small fake server, as
//! `live_server.rs` builds its fakes.

mod common;

use std::fs;

use axum::routing::{get, post};
use axum::{Json, Router};
use chemifree_api::SESSION_HEADER;
use chemifree_mcp::client::{ApiClient, ClientError, MAX_REPLY_BYTES};
use chemifree_mcp::discovery::{Discovery, ServerUrl};
use chemifree_mcp::resources::{self, CAPABILITIES_URI, COMMAND_SCHEMA_URI, DOCUMENTS_URI};
use chemifree_mcp::tools::ChemifreeServer;
use common::{Http, TestServer, closed_port, create_document};
use hyper::{Method, StatusCode};
use rmcp::ErrorData;
use rmcp::model::{ErrorCode, ReadResourceResult, ResourceContents};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// The fields of a listed document that the document list and the API must agree on. `recovery` and `saved_at_ms`
/// are left out, because an autosave draft can change between two calls.
const DOCUMENT_FIELDS: [&str; 7] = [
    "id",
    "title",
    "revision",
    "atom_count",
    "bond_count",
    "open",
    "unsaved_changes",
];

/// A client of the server at `url`, which has the form `http://127.0.0.1:<port>`.
fn client_for(url: &str) -> ApiClient {
    let url: ServerUrl = url.parse().expect("the test address is a loopback address");
    ApiClient::new(Discovery::new(Some(url), None))
}

/// A client of a loopback port with nothing listening on it, so that every call fails to connect.
fn closed_client() -> ApiClient {
    client_for(&format!("http://127.0.0.1:{}", closed_port()))
}

/// The text that a tool gives for a failed call: the error's own text, from the same client.
fn failure_text<T>(result: Result<T, ClientError>) -> String {
    match result {
        Ok(_) => panic!("the call to a closed port succeeded"),
        Err(error) => error.to_string(),
    }
}

/// The result of a read that must succeed.
async fn read_ok(client: &ApiClient, uri: &str) -> ReadResourceResult {
    match resources::read(client, uri).await {
        Ok(result) => result,
        Err(error) => panic!("the read of {uri} failed: {error:?}"),
    }
}

/// The error of a read that must fail.
async fn read_err(client: &ApiClient, uri: &str) -> ErrorData {
    match resources::read(client, uri).await {
        Ok(result) => panic!("the read of {uri} succeeded: {result:?}"),
        Err(error) => error,
    }
}

/// The text of a read's one content. The content must be text that names `uri` and has the JSON media type.
fn read_text<'a>(result: &'a ReadResourceResult, uri: &str) -> &'a str {
    let [content] = result.contents.as_slice() else {
        panic!("the read of {uri} has one content: {:?}", result.contents);
    };
    let ResourceContents::TextResourceContents {
        uri: content_uri,
        mime_type,
        text,
        ..
    } = content
    else {
        panic!("the content of {uri} is not text: {content:?}");
    };
    assert_eq!(
        content_uri.as_str(),
        uri,
        "the content names the requested uri"
    );
    assert_eq!(
        mime_type.as_deref(),
        Some("application/json"),
        "the content is JSON"
    );
    text.as_str()
}

/// The JSON of a read's one content.
async fn read_json(client: &ApiClient, uri: &str) -> Value {
    let result = read_ok(client, uri).await;
    serde_json::from_str(read_text(&result, uri)).expect("the content is JSON")
}

/// Each entry of a listing, reduced to `fields`, so that a test pins the fields it names and not the wording of the
/// rest.
fn kept_fields(listing: &Value, fields: &[&str]) -> Value {
    let Some(entries) = listing.as_array() else {
        panic!("a listing is an array: {listing}");
    };
    Value::Array(
        entries
            .iter()
            .map(|entry| {
                let kept: serde_json::Map<String, Value> = fields
                    .iter()
                    .map(|field| ((*field).to_owned(), entry[*field].clone()))
                    .collect();
                Value::Object(kept)
            })
            .collect(),
    )
}

/// Asserts that each entry of a listing has a description with some text in it.
fn assert_described(listing: &Value) {
    let Some(entries) = listing.as_array() else {
        panic!("a listing is an array: {listing}");
    };
    for entry in entries {
        assert!(
            entry["description"]
                .as_str()
                .is_some_and(|text| !text.trim().is_empty()),
            "each entry has a description: {entry}"
        );
    }
}

/// Runs one operation over HTTP, as the web editor's calls do, and returns the reply. The reply must be HTTP 200.
async fn api_operation(http: &Http, request_id: &str, operation: &str, parameters: Value) -> Value {
    let envelope = json!({
        "contract": 1,
        "request_id": request_id,
        "profile": "preserve-semantics",
        "operation": operation,
        "parameters": parameters
    });
    let (status, reply) = http
        .request(Method::POST, "/api/v1/operations", Some(&envelope))
        .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{operation} answers HTTP 200: {reply}"
    );
    reply
}

/// One unsaved edit, sent over HTTP as the web editor sends it: a carbon atom at the origin, at revision 0.
async fn add_one_atom(http: &Http, document_id: &str) {
    let body = json!({
        "request_id": "resources-edit-1",
        "expected_revision": 0,
        "commands": [{"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}}]
    });
    let (status, reply) = http
        .request(
            Method::POST,
            &format!("/api/v1/documents/{document_id}/transactions"),
            Some(&body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "the edit is applied: {reply}");
}

/// A router served on a loopback port. The server stops when the value is dropped.
struct Served {
    url: String,
    task: JoinHandle<()>,
}

impl Served {
    async fn start(router: Router) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a loopback port is free");
        let port = listener
            .local_addr()
            .expect("the listener has an address")
            .port();
        let task = tokio::spawn(async move {
            axum::serve(listener, router)
                .await
                .expect("the fake server runs until it is dropped");
        });
        Self {
            url: format!("http://127.0.0.1:{port}"),
            task,
        }
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// A session reply with the API's header and a fixed token. It names no instance, because the fake has no process.
async fn fixed_session() -> Json<Value> {
    Json(json!({"api_version": "v1", "header": SESSION_HEADER, "token": "fixed-token"}))
}

/// A document list that is one byte larger than the client's reply limit.
async fn oversized_documents() -> Vec<u8> {
    vec![b' '; MAX_REPLY_BYTES + 1]
}

/// The reply of an operation that the server does not implement.
fn unsupported_reply() -> Value {
    json!({
        "envelope": "operation_result",
        "operation": "capabilities.inspect",
        "outcome": "unsupported",
        "diagnostics": [{"code": "not_implemented"}]
    })
}

async fn unsupported_operation() -> Json<Value> {
    Json(unsupported_reply())
}

#[tokio::test]
async fn resources_are_advertised_without_subscriptions_or_list_changes() {
    let server = ChemifreeServer::new(closed_client());
    let info = rmcp::ServerHandler::get_info(&server);
    let capabilities =
        serde_json::to_value(&info.capabilities).expect("the capabilities serialize");
    assert_eq!(
        capabilities["resources"],
        json!({}),
        "resources are advertised with neither subscribe nor listChanged: {capabilities}"
    );
    assert_eq!(
        capabilities["tools"],
        json!({}),
        "tools stay advertised next to resources, without listChanged: {capabilities}"
    );
    assert!(
        capabilities.get("prompts").is_none(),
        "no prompts are advertised: {capabilities}"
    );
    assert_eq!(
        info.server_info.name, "chemifree",
        "the server is named chemifree"
    );
}

#[test]
fn the_resource_list_and_the_template_are_fixed() {
    let listed = serde_json::to_value(resources::listed_resources()).expect("the list serializes");
    assert_eq!(
        kept_fields(&listed, &["uri", "name", "mimeType"]),
        json!([
            {"uri": "chemifree://capabilities", "name": "capabilities", "mimeType": "application/json"},
            {"uri": "chemifree://documents", "name": "documents", "mimeType": "application/json"},
            {"uri": "chemifree://schema/commands", "name": "command_schema", "mimeType": "application/json"}
        ]),
        "the resources, in this order"
    );
    assert_described(&listed);

    let templates = serde_json::to_value(resources::listed_resource_templates())
        .expect("the templates serialize");
    assert_eq!(
        kept_fields(&templates, &["uriTemplate", "name", "mimeType"]),
        json!([
            {"uriTemplate": "chemifree://documents/{document_id}", "name": "document_snapshot", "mimeType": "application/json"}
        ]),
        "the one template"
    );
    assert_described(&templates);
}

#[tokio::test]
async fn each_resource_reads_what_the_api_returns_and_changes_nothing() {
    let server = TestServer::start().await;
    let http = server.http();
    let client = client_for(&server.url);
    let document_id = create_document(&http, "resources-create-1").await;
    add_one_atom(&http, &document_id).await;

    let catalog = read_json(&client, CAPABILITIES_URI).await;
    let api_catalog = api_operation(
        &http,
        "resources-catalog",
        "capabilities.inspect",
        json!({}),
    )
    .await;
    assert_eq!(catalog["operation"], "capabilities.inspect", "{catalog}");
    assert_eq!(catalog["outcome"], "ok", "{catalog}");
    assert!(
        catalog["result"].is_object(),
        "the catalog has a result: {catalog}"
    );
    assert_eq!(
        catalog["result"], api_catalog["result"],
        "the catalog is the API's"
    );

    let listed = read_json(&client, DOCUMENTS_URI).await;
    let (status, api_list) = http.request(Method::GET, "/api/v1/documents", None).await;
    assert_eq!(status, StatusCode::OK, "{api_list}");
    assert_eq!(
        listed["truncated"], api_list["truncated"],
        "the truncation flag is the API's"
    );
    assert_eq!(
        listed["unreadable"], api_list["unreadable"],
        "the unreadable entries are the API's"
    );
    let documents = kept_fields(&listed["documents"], &DOCUMENT_FIELDS);
    assert_eq!(
        documents,
        kept_fields(&api_list["documents"], &DOCUMENT_FIELDS),
        "the listed documents are the API's"
    );
    let Some([document]) = documents.as_array().map(Vec::as_slice) else {
        panic!("the one created document is listed: {listed}");
    };
    assert_eq!(
        document["id"], document_id,
        "the listed document is the created one"
    );
    assert_eq!(document["revision"], 1, "the edit made revision 1");
    assert_eq!(document["atom_count"], 1, "the unsaved atom is counted");
    assert_eq!(
        document["unsaved_changes"].as_bool(),
        Some(true),
        "the edit is unsaved"
    );

    let uri = format!("chemifree://documents/{document_id}");
    let snapshot = read_json(&client, &uri).await;
    let api_snapshot = api_operation(
        &http,
        "resources-snapshot",
        "document.snapshot",
        json!({"document_id": document_id}),
    )
    .await;
    assert_eq!(snapshot["outcome"], "ok", "{snapshot}");
    assert_eq!(
        snapshot["document_revision"], 1,
        "the snapshot is at revision 1: {snapshot}"
    );
    assert_eq!(
        snapshot["result"]["document"], api_snapshot["result"]["document"],
        "the snapshot's document is the API's"
    );
    assert_eq!(
        snapshot["result"]["document"]["atoms"]
            .as_array()
            .map(Vec::len),
        Some(1),
        "the unsaved atom is in the snapshot"
    );

    let after = api_operation(
        &http,
        "resources-after",
        "document.snapshot",
        json!({"document_id": document_id}),
    )
    .await;
    assert_eq!(
        after["document_revision"], 1,
        "the reads left the revision at 1"
    );
    assert_eq!(
        after["result"]["session"]["saved_revision"], 0,
        "the reads saved nothing"
    );
    assert_eq!(
        after["result"]["session"]["unsaved_changes"].as_bool(),
        Some(true),
        "the reads left the edit unsaved"
    );
}

#[tokio::test]
async fn the_command_schema_resource_is_the_golden_file_and_needs_no_server() {
    let result = read_ok(&closed_client(), COMMAND_SCHEMA_URI).await;
    let text = read_text(&result, COMMAND_SCHEMA_URI);
    let golden = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/application/tests/data/command-schema/commands.schema.json"
    ))
    .expect("the golden command schema is readable");
    assert_eq!(
        text, golden,
        "the schema resource is the golden file, byte for byte"
    );
}

#[tokio::test]
async fn a_document_the_server_does_not_hold_is_resource_not_found() {
    let server = TestServer::start().await;
    let client = client_for(&server.url);
    let error = read_err(&client, "chemifree://documents/no-such-document").await;
    assert_eq!(
        error.code,
        ErrorCode::RESOURCE_NOT_FOUND,
        "a missing document is a missing resource: {error:?}"
    );
    assert_eq!(
        error.message, "document.snapshot: outcome error, revision n/a",
        "the message is the snapshot tool's summary line"
    );
    let data = error.data.expect("the reply is the data of the error");
    assert_eq!(data["outcome"], "error", "{data}");
    assert_eq!(
        data["diagnostics"][0]["code"], "document_not_found",
        "{data}"
    );
}

#[tokio::test]
async fn uris_outside_the_listed_forms_are_refused_before_any_request() {
    // The client answers every call with INTERNAL_ERROR, so a refusal with RESOURCE_NOT_FOUND shows that no call was made.
    let client = closed_client();
    let too_long_id = format!("chemifree://documents/{}", "a".repeat(65));
    let refused = [
        "",
        "chemifree://",
        "chemifree://unknown",
        "chemifree://capabilities/",
        "chemifree://capabilities?x=1",
        "chemifree://documents/",
        "chemifree://documents?x=1",
        "chemifree://schema/commands#x",
        "CHEMIFREE://capabilities",
        "chemifree:capabilities",
        "file:///etc/passwd",
        "chemifree://documents/Doc",
        "chemifree://documents/-doc",
        "chemifree://documents/doc_1",
        "chemifree://documents/doc.1",
        too_long_id.as_str(),
        "chemifree://documents/doc/atoms",
        "chemifree://documents/doc/",
        "chemifree://documents/doc?revision=1",
        "chemifree://documents/doc#atoms",
        "chemifree://documents/d%6fc",
        "chemifree://documents/doc%2Fx",
        "chemifree://documents/ doc",
        "chemifree://documents/dóc",
        "chemifree://documents/{document_id}",
    ];
    for uri in refused {
        let error = read_err(&client, uri).await;
        assert_eq!(
            error.code,
            ErrorCode::RESOURCE_NOT_FOUND,
            "{uri:?} is refused as a resource that does not exist: {error:?}"
        );
        assert!(
            error.message.contains(uri),
            "{uri:?}: the message names the uri, got {:?}",
            error.message
        );
        assert_eq!(
            error.data,
            Some(json!({"uri": uri})),
            "{uri:?}: the data names the uri"
        );
    }
}

#[tokio::test]
async fn a_failed_server_call_is_an_internal_error_with_the_tool_text() {
    let client = closed_client();
    let mut cases = vec![
        (
            CAPABILITIES_URI.to_owned(),
            failure_text(
                client
                    .run_operation("capabilities.inspect", json!({}), None)
                    .await,
            ),
        ),
        (
            DOCUMENTS_URI.to_owned(),
            failure_text(client.list_documents().await),
        ),
    ];
    // The accepted boundaries of the id rule: the longest id, a single digit, and a letter then a hyphen.
    for document_id in ["0".to_owned(), "z-".to_owned(), "a".repeat(64)] {
        let text = failure_text(
            client
                .run_operation(
                    "document.snapshot",
                    json!({"document_id": document_id}),
                    None,
                )
                .await,
        );
        cases.push((format!("chemifree://documents/{document_id}"), text));
    }
    for (uri, expected) in cases {
        let error = read_err(&client, &uri).await;
        assert_eq!(
            error.code,
            ErrorCode::INTERNAL_ERROR,
            "{uri}: a failed call is an internal error: {error:?}"
        );
        assert_eq!(
            error.message, expected,
            "{uri}: the message is the text that the tool gives"
        );
        assert_eq!(error.data, None, "{uri}: a failed call has no data");
    }
}

#[tokio::test]
async fn an_oversized_reply_is_an_internal_error_with_the_client_text() {
    let served = Served::start(
        Router::new()
            .route("/api/v1/session", get(fixed_session))
            .route("/api/v1/documents", get(oversized_documents)),
    )
    .await;
    let error = read_err(&client_for(&served.url), DOCUMENTS_URI).await;
    assert_eq!(error.code, ErrorCode::INTERNAL_ERROR, "{error:?}");
    assert_eq!(
        error.message,
        ClientError::ReplyTooLarge.to_string(),
        "the message is the client's text for an oversized reply"
    );
    assert_eq!(error.data, None, "a failed read carries no data");
}

#[tokio::test]
async fn an_unsupported_outcome_is_an_internal_error_with_the_summary_and_the_reply() {
    let served = Served::start(
        Router::new()
            .route("/api/v1/session", get(fixed_session))
            .route("/api/v1/operations", post(unsupported_operation)),
    )
    .await;
    let error = read_err(&client_for(&served.url), CAPABILITIES_URI).await;
    assert_eq!(error.code, ErrorCode::INTERNAL_ERROR, "{error:?}");
    assert_eq!(
        error.message, "capabilities.inspect: outcome unsupported, revision n/a",
        "the message is the summary line that the tool gives"
    );
    assert_eq!(
        error.data,
        Some(unsupported_reply()),
        "the data is the reply, unchanged"
    );
}
