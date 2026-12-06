//! The MCP resources (P82 S3): read-only views, under the `chemifree` scheme, of what the read tools return.
//!
//! The resources are the operation catalog (`chemifree://capabilities`), the document list
//! (`chemifree://documents`) and the generated command schema that the adapter embeds
//! (`chemifree://schema/commands`). A template, `chemifree://documents/{document_id}`, gives one document's
//! snapshot. The first two and the template hold the JSON that the read tool of the same view returns as its
//! structured content. The schema is the embedded file itself. Listing makes no server call: the list is fixed,
//! and the documents that the server holds are listed by `chemifree://documents`.
//!
//! A read goes through the same `ApiClient` as the tools, so it has the same session, 401 retry, server identity
//! check, 8 MiB reply bound and error texts. A read of the catalog or a snapshot sends a new request id (the document
//! list is a GET with none, and the schema makes no request). Nothing is pushed: there are no
//! subscriptions and no `listChanged` notification, so a client learns of a change by reading again, and a
//! snapshot's revision shows an edit.
//!
//! A URI is matched exactly, scheme and case included. A document id must follow the server's rule before any
//! request is built: 1 to 64 characters of `a-z`, `0-9` and `-`, starting with `a-z` or `0-9` (`DocumentId::parse`
//! in `chemifree-domain`). So another path segment, a query, a fragment or percent-encoding names no resource.
//!
//! The errors are:
//!
//! - An unknown URI, or an invalid document id, is `ErrorData::resource_not_found` (-32002), with `{"uri": ...}`
//!   as its data. rmcp sends it as -32602 `INVALID_PARAMS` to a peer that negotiated protocol 2026-07-28 or newer.
//! - A failed server call is `ErrorData::internal_error` (-32603), with the `ClientError` text that the tools
//!   give for the same failure, and no data.
//! - An operation reply that the tools report as a tool error (`operation_is_error`) has its summary line
//!   (`operation_summary`) as its message, and the reply unchanged as its data. The error is `resource_not_found`
//!   when a diagnostic is `document_not_found`, because a document that the server does not hold is a missing
//!   resource, and `internal_error` otherwise.

use rmcp::ErrorData;
use rmcp::model::{ReadResourceResult, Resource, ResourceContents, ResourceTemplate};
use serde_json::{Value, json};

use crate::client::{ApiClient, ClientError};
use crate::tools::{COMMAND_SCHEMA, operation_is_error, operation_summary};

/// The URI of the operation catalog: the reply of `capabilities.inspect`.
pub const CAPABILITIES_URI: &str = "chemifree://capabilities";
/// The URI of the document list: the reply of `GET /api/v1/documents`.
pub const DOCUMENTS_URI: &str = "chemifree://documents";
/// The URI of the generated command schema that the adapter embeds.
pub const COMMAND_SCHEMA_URI: &str = "chemifree://schema/commands";
/// The URI template of one document's snapshot: the reply of `document.snapshot`.
pub const SNAPSHOT_URI_TEMPLATE: &str = "chemifree://documents/{document_id}";
/// The media type of every resource, the schema included.
pub const MIME_TYPE: &str = "application/json";

/// The prefix that every document snapshot URI starts with, before the document id.
const SNAPSHOT_URI_PREFIX: &str = "chemifree://documents/";
/// The longest document id that the server's `DocumentId::parse` accepts.
const MAX_DOCUMENT_ID_CHARS: usize = 64;

/// The resource that a URI names.
enum Target<'a> {
    Capabilities,
    Documents,
    CommandSchema,
    /// A document snapshot, by the id after the prefix, which `is_document_id` has accepted.
    Snapshot(&'a str),
}

/// The resource that `uri` names, matched exactly (scheme and case included), or `None` when it names none.
fn target(uri: &str) -> Option<Target<'_>> {
    match uri {
        CAPABILITIES_URI => Some(Target::Capabilities),
        DOCUMENTS_URI => Some(Target::Documents),
        COMMAND_SCHEMA_URI => Some(Target::CommandSchema),
        _ => uri
            .strip_prefix(SNAPSHOT_URI_PREFIX)
            .filter(|id| is_document_id(id))
            .map(Target::Snapshot),
    }
}

/// Whether `id` is a document id by the server's rule, `DocumentId::parse` in chemifree-domain: "1-64 characters
/// of `[a-z0-9-]`, starting alphanumeric". The rule is repeated here because the adapter does not depend on the
/// domain crate; the resource tests pin its boundaries.
fn is_document_id(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    // The length is in bytes. A valid id is ASCII, so its bytes are its characters, and any other id fails below.
    id.len() <= MAX_DOCUMENT_ID_CHARS
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The resources that `resources/list` offers, in this order. The list is fixed, so making it calls no server.
#[must_use]
pub fn listed_resources() -> Vec<Resource> {
    vec![
        Resource::new(CAPABILITIES_URI, "capabilities")
            .with_title("Operation catalog")
            .with_description(
                "The operation catalog of the running Chemifree server: the reply of operation capabilities.inspect, the JSON that chemifree_capabilities returns as structuredContent. Read-only.",
            )
            .with_mime_type(MIME_TYPE),
        Resource::new(DOCUMENTS_URI, "documents")
            .with_title("Document list")
            .with_description(
                "The documents that the running Chemifree server holds: the reply of GET /api/v1/documents, the JSON that chemifree_documents_list returns as structuredContent. Each document's id and revision are here; read its snapshot at chemifree://documents/{id}. Read-only.",
            )
            .with_mime_type(MIME_TYPE),
        Resource::new(COMMAND_SCHEMA_URI, "command_schema")
            .with_title("Transaction command schema")
            .with_description(
                "The JSON Schema (2020-12) of one document.transaction command, generated by chemifree-application: the schema of the items of chemifree_document_transaction's commands, with its $defs. Static: it needs no server and changes only with the adapter's build.",
            )
            .with_mime_type(MIME_TYPE),
    ]
}

/// The resource templates that `resources/templates/list` offers: one document snapshot, by its id. The documents
/// themselves are listed by [`DOCUMENTS_URI`].
#[must_use]
pub fn listed_resource_templates() -> Vec<ResourceTemplate> {
    vec![
        ResourceTemplate::new(SNAPSHOT_URI_TEMPLATE, "document_snapshot")
            .with_title("Document snapshot")
            .with_description(
                "A document snapshot with its revision, unsaved edits included: the reply of operation document.snapshot, the JSON that chemifree_document_snapshot returns as structuredContent. document_id is an id from chemifree://documents: 1 to 64 characters of a-z, 0-9 and -, starting with a letter or digit. A document that the server does not hold is resource-not-found. Read-only.",
            )
            .with_mime_type(MIME_TYPE),
    ]
}

/// Reads the resource that `uri` names.
///
/// # Errors
///
/// Returns `resource_not_found` for a URI that names no resource, which builds no request, and for a document that
/// the server does not hold. Returns `internal_error` for a failed server call, and for any other operation reply
/// that the tools report as an error. The module documentation gives the messages and the data.
pub async fn read(client: &ApiClient, uri: &str) -> Result<ReadResourceResult, ErrorData> {
    let text = match target(uri) {
        None => return Err(unknown_uri(uri)),
        Some(Target::CommandSchema) => COMMAND_SCHEMA.to_owned(),
        Some(Target::Documents) => client
            .list_documents()
            .await
            .map_err(|error| failed_call(&error))?
            .reply
            .to_string(),
        Some(Target::Capabilities) => operation_text(
            "capabilities.inspect",
            client
                .run_operation("capabilities.inspect", json!({}), None)
                .await,
        )?,
        Some(Target::Snapshot(document_id)) => operation_text(
            "document.snapshot",
            client
                .run_operation(
                    "document.snapshot",
                    json!({"document_id": document_id}),
                    None,
                )
                .await,
        )?,
    };
    Ok(ReadResourceResult::new(vec![
        ResourceContents::text(text, uri).with_mime_type(MIME_TYPE),
    ]))
}

/// The text of an operation reply, or the error of a read whose call failed or whose reply is a tool error.
fn operation_text(operation: &str, reply: Result<Value, ClientError>) -> Result<String, ErrorData> {
    let reply = reply.map_err(|error| failed_call(&error))?;
    if !operation_is_error(&reply) {
        return Ok(reply.to_string());
    }
    let message = operation_summary(operation, &reply);
    if has_document_not_found_diagnostic(&reply) {
        Err(ErrorData::resource_not_found(message, Some(reply)))
    } else {
        Err(ErrorData::internal_error(message, Some(reply)))
    }
}

/// Whether a reply has a `document_not_found` diagnostic, which the operations give for a missing document.
fn has_document_not_found_diagnostic(reply: &Value) -> bool {
    reply
        .get("diagnostics")
        .and_then(Value::as_array)
        .is_some_and(|diagnostics| {
            diagnostics.iter().any(|diagnostic| {
                diagnostic.get("code").and_then(Value::as_str) == Some("document_not_found")
            })
        })
}

/// The error of a read whose server call failed. Its message is the text that the read tools give for the same
/// failure.
fn failed_call(error: &ClientError) -> ErrorData {
    ErrorData::internal_error(error.to_string(), None)
}

/// The error of a URI that names no resource. No request is built for it.
fn unknown_uri(uri: &str) -> ErrorData {
    ErrorData::resource_not_found(
        format!(
            "{uri:?} names no Chemifree resource. The resources are chemifree://capabilities, chemifree://documents and chemifree://schema/commands, and a document snapshot is chemifree://documents/{{document_id}} with an id from chemifree://documents: 1 to 64 characters of a-z, 0-9 and -, starting with a letter or digit, and nothing after it."
        ),
        Some(json!({"uri": uri})),
    )
}
