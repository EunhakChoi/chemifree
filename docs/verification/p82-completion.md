# P82 completion: local MCP tools and resources adapter

Roadmap scope: "Rust Application의 등록 연산을 로컬 MCP로 제공한다. schema·문서 handle·revision·요약/상세 결과·안정적인 도구 목록을 두고 원본 앱 UI 자동화에 의존하지 않는다." Acceptance: "실제 MCP client로 현재 등록된 연산과 문서 handle·revision을 확인한다. 편집·저장부터 검증하고 분석·export는 엔진 PR마다 추가한다. 중복 호출·큰 결과·미지원 모델은 HTTP/CLI와 같은 정책을 따른다." Closed within the scope documented in docs/CONTRACT.md ("Local MCP adapter") by #294 (S1 read tools), #295 (S2 edit and save tools), #296 (S5 analysis and export tools), #297, #299, #300, #301 (S4 generated command schema and drift checks) and #302 (S3 resources). Slice records: `p82-s1-read-only-mcp.md`, `p82-s2-edit-save-mcp.md`, `p82-s5-analysis-export-mcp.md`, `p82-s4-command-schema.md`, `p82-s3-mcp-resources.md`.

## How the scope is read

- "요약/상세 결과" (summary/detail results) is met by the one-line summary in `content` plus the server's full reply as `structuredContent`; there is no MCP-only summary/detail split (user decision, 2026-12-06; planner recommendation in S5, because HTTP and the CLI have none and the acceptance asks for the same policy).
- "등록 연산을 로컬 MCP로 제공" (offer the registered operations) is read as: every operation is discoverable through `chemifree_capabilities` and `chemifree://capabilities`, and every operation the catalog marks executable is a tool or is named with its reason in `NOT_EXPOSED` (15 today), which a test enforces. This reading is the planner's; the user can reverse it by asking for more tools.
- "schema" is met by tool argument schemas and, for `commands`, the schema generated from the Rust DTOs and checked against serde, ajv and the web `Command` type (S4).

## Criterion → evidence

| Criterion | Evidence |
|---|---|
| A real MCP client sees the registered operations, document handles and revisions | `scripts/mcp-client-check.mjs` (`npm run test:mcp`, CI browser job; MCP SDK 1.32.2): the catalog equals the API's `capabilities.inspect` reply, the document list contains the document created over HTTP, and a snapshot with its revision equals the API's; resources are listed and read through `scripts/mcp-resource-check.mjs` (S3). Rust: `apps/mcp/tests/live_server.rs`, `stdio.rs`, `resources.rs`. |
| Editing and saving first | S2 (#295) merged before the analysis tools (#296): create replayed by `request_id`, `revision_conflict` in both directions (agent then web, web then agent), save, close, reread after an API restart (`apps/mcp/tests/edit_tools.rs`, the client check). |
| Analysis and export added per engine PR | S5's `every_executable_operation_is_a_tool_or_named_with_its_reason` (`apps/mcp/tests/analysis_tools.rs`) fails when an engine PR makes an operation executable without a tool or a `NOT_EXPOSED` reason. This is an ongoing rule that the test keeps enforcing after P82 is done. |
| Repeated calls: same policy as HTTP/CLI | The server replays a request by `request_id` (the last 64 per open document); the same id with other arguments is `request_id_reused`; an edit whose reply was lost names its `request_id` so the caller asks again (S2). |
| Large results: same policy as HTTP/CLI | Each operation's own bounds (document list `truncated` at 1,000, substructure mapping limit, 500 commands, CDX 1 MiB, the 256 KiB request body) and the full reply; the 8 MiB reply bound is the adapter's own transport safety (S5, CONTRACT). |
| Unsupported models: same policy as HTTP/CLI | An `unsupported` reply passes through unchanged as a tool error, for example `chem.inchi` without a provider (S5, the client check). |
| Stable tool list | The 18 tool names are pinned by `apps/mcp/tests/stdio.rs`; the `tools/list` result stays within 64 KiB (`apps/mcp/tests/transaction_commands_schema.rs`, S4 PR3). |
| No UI automation of the original application | `apps/mcp` is an HTTP client of the running local server (ARCHITECTURE dependency row: providers only; it never assembles an `Application` or takes the server lock). |
| Resources (row title) | Three read-only resources and one template (S3), with the same client and error texts as the tools. |

## Documented limits (not done)

- Not exposed: the 15 operations in `NOT_EXPOSED` (eight of them read-only plans or copies, such as `selection_scope`, `transform_plan`, `clipboard_copy` and `template_inspect`; every reason still begins "Not exposed yet", which a later code change should reword), save as, rename, delete, recovery, closing with `discard_unsaved`, and selections. No open roadmap row owns them (traceability `API-01.rest` names them under its catch-all); they need P82 to reopen or a new row.
- Only `commands` uses the generated schema; the analysis and export tools' argument schemas are written by hand.
- The web's reply guards that share payload types with commands (S4 D8) are not checked for drift; no open row owns that check.
- No resource subscriptions and no live display of an agent's edit in an open web editor (it learns of it through `revision_conflict`).
- The real-client checks (`npm run test:mcp`) run in the CI browser job, not in `npm run check`.
- Clients that validate arguments against the transaction tool's input schema before calling, and model tool modes that support only part of JSON Schema, were not tested (the client check itself compiles the received schema with ajv).
