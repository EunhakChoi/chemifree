# P82 S3: read-only MCP resources

P82 stays `in_progress` until its completion record (S6). This slice gives the row title's "리소스" (resources): `chemifree-mcp` now offers MCP resources beside its 18 tools.

## Decisions (planner, taken because the user asked to follow its recommendations)

- R1. Resources are read-only views of what the read tools and HTTP already return. A read goes through the adapter's existing `ApiClient`, so it has the same session, 401 retry, server identity check, 8 MiB reply bound and error texts. No API code changes; the 18 tools and their schemas are unchanged.
- R2. One scheme, `chemifree://`, with three fixed resources and one template:
  - `chemifree://capabilities` — the reply of `capabilities.inspect` (as `chemifree_capabilities` returns it);
  - `chemifree://documents` — the reply of `GET /api/v1/documents` (as `chemifree_documents_list` returns it);
  - `chemifree://schema/commands` — the generated command schema that the adapter embeds since S4 PR3, verbatim (a client can read it without loading the transaction tool's input schema);
  - `chemifree://documents/{document_id}` (template) — the reply of `document.snapshot` (as `chemifree_document_snapshot` returns it).
  Every resource has a name, a title, a description and `mimeType: application/json` (the schema too).
- R3. `resources/list` is fixed: it makes no server call and lists no document, so it cannot fail or go stale. The documents that the server holds are listed by `chemifree://documents`, and each is read through the template.
- R4. No subscriptions and no `listChanged`: the adapter has no push channel from the server, so a client learns of a change by reading again, and a snapshot's revision shows an edit. The capability advertises resources without either.
- R5. A URI is matched exactly, scheme and case included. A document id must follow the server's rule (`DocumentId::parse`: 1 to 64 characters of `a-z`, `0-9` and `-`, starting with `a-z` or `0-9`) before any request is built, so another path segment, a query, a fragment or percent-encoding names no resource. The rule is repeated in `apps/mcp/src/resources.rs` rather than taken from `chemifree-domain`, because the adapter's dependency row lists providers only; boundary tests pin the copy, but no test compares it with `DocumentId::parse`, so a change of the domain rule would not be detected.
- R6. Errors: an unknown URI or an invalid id is `resource_not_found` (-32002, with `{"uri": ...}` as data; rmcp sends -32602 to a peer that negotiated protocol 2026-07-28); a failed server call is `internal_error` (-32603) with the text the tools give for the same failure; an operation reply that the tools report as a tool error has the tools' summary line as its message and the reply as its data, as `resource_not_found` when a diagnostic is `document_not_found` and `internal_error` otherwise.
- R7. A read of the catalog or a snapshot sends a new request id (a URI cannot carry one, since queries are refused), so such a read and the tool call differ only in `request_id`; the document list is a GET without one, and the schema makes no request. A `partial` reply is content, as it is for the tools.
- R8. `get_info` is written by hand, because the one `tool_handler` generates advertises tools only; the server name, version and instructions are unchanged byte for byte (`tests/stdio.rs` pins them).

## Checks run

- `apps/mcp/tests/resources.rs` (9 tests: two against a live `chemifree-api`, four against a closed port, two against a scripted fake server, one with no call): the capability without `subscribe` or `listChanged`; the fixed list and the template; each resource read equals the API's reply and leaves the revision and unsaved state unchanged; the schema resource equals the golden file and needs no server; a document the server does not hold is `resource_not_found`; URIs outside the forms (another segment, a query, a fragment, percent-encoding, uppercase, a 65-character or `-`-led id) are refused before any request; a failed server call, an oversized reply and an unsupported outcome give the errors of R6. A mutation that let any non-empty id through was caught.
- `apps/mcp/tests/stdio.rs` (after review): the handler's `resources/list`, `resources/templates/list` and a `resources/read` of the schema over stdio, and the tools capability pinned to `{}`.
- `scripts/mcp-resource-check.mjs`, called from `scripts/mcp-client-check.mjs` (`npm run test:mcp`, CI browser job): the SDK client (1.32.2) sees the capability, lists the three resources and the template, reads each one and compares it with the API's reply (for the document list and the snapshot, the fields of each document, not the autosave draft fields, which the service can change between the two reads), and gets -32002 for refused URIs and an unknown document. Five mutations were caught (for example `listChanged` advertised, `invalid_params` instead of `resource_not_found`, `document_not_found` not mapped).
- `npm run check` and `npm run test:mcp -- --profile debug` in the sandbox before the PR (results in the PR).

## Limits

- A resource read is as read-only as the tool it mirrors: reading a snapshot opens a closed document in the server's session table (which may close the lowest-id clean session when the table is full), and the document list reconciles clean sessions with storage, exactly as `chemifree_document_snapshot`, `chemifree_documents_list` and HTTP do. No document is changed.
- The document list resource carries the server's own bound (1,000 stored documents, then `truncated: true`).
- The JS check asserts -32002, which holds while the SDK negotiates protocol 2025-11-25.
- `apps/mcp/src/tools.rs` and `resources.rs` import from each other (the embedded schema and the summary helpers); no behavior depends on it.
- The id rule is a copy of the domain's; see R5.
- A cursor given to `resources/list` is ignored (the list is complete), as for `tools/list`.
