# Architecture

This page describes the structure of the code as it is, the structural decisions of the
2026-11-10 architecture review, and what that review planned or deferred. Numbers were
measured at main `5a0dc579` and will drift. Behavior is defined by
[CONTRACT.md](CONTRACT.md), per-row status by the
[roadmap](roadmap/implementation-roadmap.json), and session state by
[HANDOFF.ko.md](HANDOFF.ko.md). [architecture.html](architecture.html) is a snapshot of the
scaffold (commit `119f477`) and does not describe the current code.

Nothing on this page marks a feature as implemented. "Planned" items below have not started.

## Layers

| Crate or app | Depends on | Holds |
| --- | --- | --- |
| `crates/domain` | nothing | Document model, commands, transactions, undo/redo, chemistry rules (valence, aromaticity, identity, substructure, stereo, CIP), layout (bounded chain and simple-ring preview and apply: `layout.rs` prepares and orders the components, `layout/chain.rs` roots, ranks and places a tree of units, `layout/ring.rs` holds the ring walks, codes and polygon geometry of the ring units in that tree, and, for P43, `layout/ring_catalog.rs` (cycle basis and catalog by REA behaviour) with `layout/ring_system.rs` (shared-bond systems and spiro junctions) `layout/ring_peel.rs` (per-system peel plan, refusals and central-reduction marks), and `layout/fused.rs`, `fused_frame.rs` and `fused_unit.rs` (P43 S3: fused-system refusals, regular-polygon frames built core first, and the ring-system unit in the chain tree)), scene objects |
| `crates/numerics` | `num-bigint`, `num-integer` | Exact rationals and stored number formats |
| `crates/application` | domain, numerics | Sessions, revisions, request replay, the operation surface, ports, the SVG layout, DATA registry and typed loaders |
| `crates/inchi-native` | domain | Optional native InChI binding |
| `crates/providers` | application, domain, inchi-native | File store, the data directory's server lock (`ServerLock`, `<data>/server.lock`, taken only by the API), codecs (MOL/SDF, CDXML, CDX, SMILES), PNG decoder, InChI provider, DATA directory source, capability catalog |
| `crates/host` | application, providers | Assembly of the local `Application` for entry adapters: the file stores of a data directory, the PNG decoder, the codecs, file preferences, the user-selected DATA registry and the optional InChI selection (`InchiArgs`), and a re-export of the providers' `ServerLock` |
| `crates/conformance` | application, host | Conformance runner |
| `apps/api` | application, host, providers | HTTP adapter (axum); with `--web-dir` it also serves a built web app (tower-http `ServeDir`) on the same origin, under one security-header layer |
| `apps/cli` | application, host, providers | CLI adapter |
| `apps/mcp` | providers (the lock record reader and the default data directory; application and domain come in only as its compile-time dependencies); `chemifree-api` and `chemifree-host` (the product's codecs, so export runs as shipped) as test-only dev-dependencies | Local MCP adapter (stdio, `rmcp`): an HTTP client of the running local API server. It embeds the generated command schema (`crates/application/tests/data/command-schema/commands.schema.json`, kept equal to the generator by the application's golden test) at compile time instead of enabling the application's `schema` feature. It never assembles an `Application` and never takes the server lock; it finds the server through `--server-url` or the data directory's `server.lock` record (P82) |
| `apps/web` | HTTP only | React/TypeScript editor; its text comes from the typed English/Korean catalogue in `apps/web/src/lib/i18n` (P90), and the page language is the service preference `ui.language` |

Dependencies point inward: a crate depends only on crates listed above it in this table,
never on one below it. The one exception is test-only: `application`'s tests use
`providers` as a dev-dependency to run against the real file store. Entry adapters keep their transport, data-directory resolution and host-only settings and
assemble the `Application` only through `crates/host`; a new root (a product server, an MCP
process that embeds `Application`) does the same. `domain` and
`application` do no file or network access; from the operating system they use the clock,
threads and the random source (`getrandom`).

**Ports.** The inner layers own the interfaces and `providers` implements them:

| Port | Owner | Implementation |
| --- | --- | --- |
| `CapabilityCatalog` | application | `LocalCapabilities` |
| `DocumentRepository` | application | `FileDocumentRepository` |
| `PreferenceRepository` | application | `FilePreferenceStore` (`MemoryPreferences` in application) |
| `InterchangeCodec` | application | `LocalInterchangeCodec` (CDXML, CDX) |
| `CtCodec` | application | `V2000Codec` (MOL/SDF V2000 and V3000) |
| `SmilesCodec` | application | `OpenSmilesCodec` |
| `InchiProvider` | application | `RegisteredInchiProvider` |
| `DataSource` | application | `DirectoryDataSource` |
| `CipLabeler` | application | `BuiltinCip` (in application; the port exists so a host can replace it) |
| `PngDecoder` | domain | `EmbeddedPngDecoder` |
| `Rasterizer` | application | `ResvgRasterizer` (resvg over the SVG export, bundled fonts only; P39) |
| `PdfWriter` | application | `KrillaPdfWriter` (krilla-svg over the SVG export, one page per page cell, the same bundled fonts; P40 S4a) |
| `Interrupt` | domain | Deadline and cancel flags supplied by application |

## One operation surface

Every entry adapter calls the same `Application`:

- `Application::execute` (and `execute_with`, which adds a host stop signal) takes one
  operation request and returns one reply. Forty operation ids are registered; the ones with
  no implementation (for example `layout.reaction`,
  `chem.name_to_structure`, `prediction.evaluate`, `script.evaluate`) answer `unsupported`.
- HTTP exposes it as `POST /api/v1/operations`, next to the document REST routes.
- The CLI exposes it as `chemifree operations`, one JSON request per line in and one reply
  per line out, and calls the application library directly without HTTP.
- The web editor uses `/api/v1/operations` for chemistry, import and export, and the
  document routes for editing.

A new feature is a new operation or a new transaction command, not a new adapter path.
An operation may reuse another one's domain rules directly: the SMILES and MOL/SDF imports
(`operations/import_layout.rs`, with `smiles_layout.rs` and `molfile_layout.rs`) run the domain
layout of `layout.structure` on scratch documents of the read graph (application → domain
only, no new port).

## Sessions and locks

- The working copy of each open document lives in the API process (`Documents`), behind one
  `sessions` mutex. Work that touches a document's committed file or draft is serialized by
  a per-document turn. The lock order is the document turn, then `sessions`.
- The rule for heavy computation is: outside the lock on a copy of the graph, with a request
  time limit, a host cancel signal and a cap on concurrent computations, and a result that
  is applied only if the revision is unchanged. Today `chem.aromaticity_convert`,
  `layout.structure` (`mode: "apply"`) and `chem.cip` follow all of it, and `chem.aromaticity`,
  `chem.identity`, `chem.substructure`, `chem.properties`, `chem.stereo` and `layout.structure`
  (`mode: "preview"`) follow it except the cap on concurrent computations (CONTRACT.md, "Computation time limit and cancel"); those six
  commit nothing, so the revision rule does not apply to them. In the domain
  an interruptible computation is a `_with(…, interrupt)` function returning
  `Result<Result<T, ModelError>, Interrupted>`, and the existing function is its wrapper
  over `NEVER`; a stop is never a model error. Inside, the identity, mass, substructure and
  stereo-inspection models, CIP ranking and labelling, and `chem.properties` keep a stop apart
  from a refusal with the shared `budget::Halt<E>` (`budget::interruptible`/`uninterrupted` at
  the boundary); only aromaticity keeps its own `Halt`, because that enum and its `Reason`
  variant are public API used by the application and its tests. SMILES export follows the same
  rule: the `SmilesCodec` port has a required `write_interruptible` method (no default, so an
  implementor cannot silently ignore the limit), the provider reader and writer share
  `budget::Halt<SmilesError>` through a `smiles` module alias (the `From<SmilesError>` impl
  lives in the application crate, which owns `SmilesError`), and the
  reader has `parse_with` for the writer's read-back parses while import keeps the `NEVER`
  wrapper `parse`, because import has no time limit (CONTRACT.md lists the parts of a
  read-back parse that stay unchecked). `chem.stereo` has `stereo_inspection::inspect_with` and the same time limit and cancel as
  the four inspections. `chem.inchi` takes the same limit and cancel; the `InchiProvider` port
  takes the interrupt and returns `Result<Result<_, InchiError>, Interrupted>`, and the native
  binding asks it again once it holds its process-wide call mutex, right before the C call, which cannot be interrupted (its bound is the registered `-W` timeout); a
  real interruption would need process isolation, a separate decision. `chem.validate` computes under the lock (its work
  is linear in the document). Separately, creates, closes, copies and the file checks most
  requests make do storage I/O while holding `sessions`; draft writes do not (CONTRACT.md,
  "Slow storage"). What moved out of the table in T0 is the draft write's recovery lookup, and the analysis and save-as copies no longer copy undo and redo history (`Document::without_history`); the file store records its own commit in the stored-revision cache, so the first clean-copy check after a save is a stat. Left under the table, deliberately: the session refresh read, the first-open load, closed-document graph reads, the per-response draft lookup, and create/copy commits. Moving them needs new state (a generation for the sessions table, an epoch per document in the turns, a slot reservation against the cap), so they are a separate design-first change, started on the user's request. `chem.validate` stays under the lock: its copy would be as linear as its computation. A new
  operation does not inherit the protection; it has to be wired in.
- This fits a local single-user server. Per-document locks instead of one table lock are
  needed only for a multi-user service (roadmap S rows, not scheduled).

## Document model and file format

- A document holds one chemical graph (`MOLECULE_ID`) and one page (`PAGE_ID`), with ordered
  scene instances and scene objects (caption, instance, group, graphic, image) on that page.
  The single graph and single page are constants, not assumptions spread through the code.
- **Decision:** multi-page documents (P40) and reaction roles (P49) each start with a
  model-widening PR that includes the file-format migration, before any feature work.
- The native file format is version 40 (measurement objects, P37 S3a; geometry objects since v39; stored 3D atom coordinates since v38; image crop since v37; orbital objects since v36, symbol objects since v35, graphic style since v34, arrow appearance since v33, page setup since v32, image orientation since v31). Older versions, including their undo history, are
  migrated in memory when read.
- Page geometry has one home: `crates/application/src/svg/pages.rs` computes the S2 units, their laid-out ink and the
  cell membership that `render.scene`, the page operations and the PDF pages use, and `svg/region.rs` (P40 S5) reuses
  those helpers for the export region (a page cell or the whole units a selection touches). The SVG, PNG and PDF
  exports share `operations/region.rs` for the `region` parameter, its refusals and the `region_crossing` loss, so a
  region only changes the view box or the single PDF page, never the drawn markup.

## Rendering

The roadmap row P38 asks for a common renderer. Today there are two implementations:

- the web editor's TypeScript geometry (`apps/web/src/editor/`, about 1,800 lines for
  bonds, labels, marks, captions and images), which draws the canvas, and
- its Rust port (`crates/application/src/svg*`, about 4,900 lines), which produces the
  bounded SVG export.

They share no code (P38a refused WASM and a JavaScript runtime in the service) and are tied
by a parity fixture of nineteen golden documents
(`crates/application/tests/fixtures/svg/parity.json`, `scripts/svg-parity-client-check.mjs`).
The Rust side does not draw label typography, fragment displays or Et displays with a custom
label (radical dots and attachment marks since T3 R3a, the plain `Et` display since T3 R3b), and it measures label widths from a bundled advance table
where the browser measures text. Each new kind of drawn object would have to be implemented
twice and compared.

**Status (2026-12-08):** P38 is done with documented limits (docs/verification/p38-completion.md): steps 1 and 3 below are delivered for scene graphics, images and the label marks and plain Et display; the font engine (P38b3) and general vector output have no open owning row; clip and layers moved to P36.

**PNG (P39 S1, 2026-12-08):** the PNG export rasterizes the SVG the export already writes, through the application's `Rasterizer` port (`crates/application/src/raster.rs`), implemented in providers with resvg and four bundled OFL fonts; no second painter and no system fonts.

**Plan (track T3, started 2026-12-07; order approved by the user):** the Rust layout
becomes the single source for new object kinds. Text-bearing atom, bond and label geometry
stays in TypeScript until the font engine (P38b3), because the Rust layout measures text from
an advance table where the browser measures it.

1. `render.scene` returns the layout (`DrawingLayout`) as data (done in T3 R1,
   `crates/application/src/operations/render_scene.rs`), and the web canvas paints scene
   graphics and images from it (T3 R2: `apps/web/src/editor/scene-layout.ts`,
   `hooks/use-scene-layout.ts`, `editor/scene-graphic.tsx`), asking only for snapshots that hold
   a graphic or an image. `editor/graphic-marks.ts` stays only for creation previews and the
   endpoint-drag preview of a selected line, arrow, rectangle or ellipse. The web still runs no
   Rust: it receives data.
2. New object kinds are laid out only in Rust. Graphic arrow heads and variants (P36 S1a,
   `chemifree-svg-7` / `chemifree-scene-6`, graphic styles, P36 S2a, `chemifree-svg-8` / `chemifree-scene-7`, symbols, P36 S3a, `chemifree-svg-9` / `chemifree-scene-8`, whose marks come from `svg/symbol.rs`, orbitals, P36 S4a, `chemifree-svg-10` / `chemifree-scene-9`, whose `path` marks come from `svg/orbital.rs`, image crop, P36 S5a, `chemifree-svg-11` / `chemifree-scene-10`, drawn as a nested `<svg>` clip, geometry marks, P37 S2a2, `chemifree-svg-12` / `chemifree-scene-11`, whose marks come from `svg/geometry_marks.rs`, and measurements, P37 S3b, `chemifree-svg-13` / `chemifree-scene-12`, from `svg/measurement_marks.rs` with the label box from `svg/caption.rs`) are laid out in `svg/scene.rs`, with the style's paint and dash written by `svg/writer.rs`; the web's local
   `graphic-marks.ts` repeats that geometry only for previews and drags, and a client check
   ties the two. The arrow form (P36 S1b, `graphic-arrow-form.tsx`) only builds
   `set_graphic_arrow` commands through `editor/graphic-arrow.ts`; it draws nothing itself. The style
   form (P36 S2b, `graphic-style-form.tsx`) likewise builds `set_graphic_style` through
   `editor/graphic-style.ts`; both share the `choice-select.tsx` control.
3. The existing TypeScript atom, bond and label geometry is frozen at its current scope
   until the font engine (P38b3) lands; then it is moved to Rust and the parity fixture is
   removed. Until then the Rust port closes its gaps against that frozen geometry, tied by
   the parity fixture: radical dots, the unknown-radical `?` and attachment marks (T3 R3a,
   `crates/application/src/svg/label.rs`, model `chemifree-svg-4` / `chemifree-scene-2`);
   the plain `Et` display (T3 R3b, `chemifree-svg-5` / `chemifree-scene-3`), and the image
   orientation, drawn by the SVG export, `render.scene` and the canvas and changed by quarter turns and reflections (T3 R4a, R4b,
   `chemifree-svg-6` / `chemifree-scene-4`). Displays the
   canvas measures with browser fonts (custom labels, fragment displays, styled labels) wait
   for the font engine (P38b3) or a later decision. The canvas keeps drawing these from
   TypeScript.

Cost and limits: three to four PRs at the head of track T3; no change to what the canvas
shows today; a drag preview of a new object kind translates its last layout until the
service answers. Running the same Rust code in the browser through WASM remains possible
later and would build on step 1. Keeping two implementations is the alternative; under it
every new object kind is implemented twice and compared, and the estimate for track T8 is
50–80 PRs instead of 42–70.

## Findings of the 2026-11-10 review

**Kept as is:** the layering and ports, the single operation surface, the session and lock
model, the versioned file format with in-memory migration.

**Planned changes (track T0, no behavior change):**

| Finding | Evidence | Change |
| --- | --- | --- |
| Hub files are edited by almost every feature | In the last 150 non-merge commits: `apps/web/src/lib/document-contract.ts` (4,177 lines) 45 times, `crates/application/src/contract.rs` (3,067) 32, `crates/application/src/operations.rs` (3,225) 26; a single new shape (#213) also touched `crates/domain/src/document.rs` (4,049) and `crates/providers/src/file_format.rs` (3,736) | Split each file by concern, one PR per file. Split for `apps/web/src/lib/document-contract.ts` (T0, seventh PR; the figures in the Evidence cell are from before the split): it is now a named re-export barrel over `apps/web/src/lib/document-contract/{model,guards,responses,readers,inspection,editing,interchange,transport,client}.ts`; `DocumentClient` stays one class in `client.ts` (about 2,000 lines), so feature edits to its methods still land in one file; decomposing it is a follow-up. Split for `crates/application/src/contract.rs` (T0, eighth PR; its Evidence figure is also from before the split): it is now a 55-line module root over `crates/application/src/contract/{request,chemistry,stereo,settings,scene,parse,command,view,convert,response}.rs`; `to_command` stays one function in `convert.rs` (about 560 lines), so a new transaction command still edits it; decomposing it is a follow-up. Split for `crates/application/src/operations.rs` (T0, ninth PR; its Evidence figure is also from before the split): it is now a 553-line module root beside nine new children (`reply`, `catalog_table`, `catalog`, `backend`, `molfile`, `chem_properties`, `chem_aromaticity`, `dispatch`, `property_tests`) and the fourteen earlier ones; `dispatch` stays one function in `dispatch.rs` (about 370 lines), so a new operation still edits it. Split for `crates/domain/src/document.rs` (T0, tenth PR; its Evidence figure is also from before the split): it is now a 302-line module root beside ten new children (`entities`, `command`, `error`, `change_set`, `content`, `history`, `accessors`, `lifecycle`, `draft`, `apply`) and the three earlier ones; `Draft::apply` stays one function in `apply.rs` (about 700 lines, the file is 771), so a new command still edits it. Split for `crates/providers/src/file_format.rs` (T0, eleventh PR; its Evidence figure is also from before the split): it is now a 569-line module root (schema versions) beside ten children (`settings`, `records`, `scene`, `graph`, `objects`, `changes`, `migrate`, `checks`, `write`, `read`). All five hub files are split |
| The composition root exists three times | `apps/api/src/main.rs`, `apps/cli/src/main.rs` and `crates/conformance/src/runner.rs` repeat the same builder chain; `inchi_config.rs` (188 lines) is identical in api and cli; an MCP adapter would be the fourth | Done in T0 (sixth PR): `crates/host` holds `local_application`, `with_selected_providers` and the shared `InchiArgs`; API, CLI and the conformance runner assemble through it (what differs stays in the adapters: the API and the runner prune stale temporaries, the CLI does not; the runner sets the compute limits to the cap and never selects DATA or InChI) |
| Status text lives in five places and the roadmap page is synced by hand | Of the same 150 commits: HANDOFF 86, CONTRACT 85, README 74, roadmap JSON 59 and its HTML copy 52 | Done in T0 (fifth PR): `scripts/roadmap-html.mjs` writes the page's data from the JSON and `npm run test:roadmap` checks that they agree |

**Web contract mirror layout (done in T0, seventh PR).** `apps/web/src/lib/document-contract.ts` is the only import entry for the rest of the web code and the Node client checks; it holds explicit `export {}` / `export type {}` lists and no code. The files in `apps/web/src/lib/document-contract/` import one another only as `@/lib/document-contract/<file>` and never through the barrel, in the order model → guards → responses → readers → {inspection, editing} → interchange → transport → client. There is no `index.ts`: the Node alias hook (`scripts/lib/web-alias-hooks.mjs`) appends `.ts` and does no directory lookup. Known and left: `scene-clipboard-contract.ts` still imports the barrel (a cycle that is safe only while neither side uses the other at module top level), and `DocumentClient` is still one large class.

**Rust contract layout (done in T0, eighth PR).** `crates/application/src/contract.rs` holds the module doc, ten private child modules and the re-export lists (`pub use` for the public DTOs, `pub(crate) use` for the parse, convert, settings and stereo helpers the operations use); callers keep the `crate::contract::<Name>` and `chemifree_application::<Name>` paths. Children refer to each other only as `super::<child>::<item>`; helpers one child lends another are `pub(super)`, and the wire DTOs stay `pub`. Leaf files are `request`, `chemistry` and `stereo`; `settings` uses `request` and `scene` uses `settings`; the wire shapes `command`, `view` and `response` and the wire-to-domain `parse` use those; `convert` (`to_commands`/`to_command`) uses `command`, `parse`, `scene` and `settings`. The split dropped three crate-internal re-exports nothing used (`FragmentDisplayRunDto`, `FragmentDisplayView`, `GROUP_NUMBER_RANGE`; `lib.rs` never exported them); the items remain inside their child, and `GROUP_NUMBER_RANGE` is now private to `parse`.

**Rust operations layout (done in T0, ninth PR).** `crates/application/src/operations.rs` keeps the module doc, the private child modules, the re-export lists and the kernel the operation files reach as `super::<item>`: `OPERATION_CONTRACT`, `ENVELOPE_FIELDS`, `parameters`, the failure and diagnostic helpers, `Known`, the request entry (`execute`, `execute_with`) and the time-limit helpers (`start_time_limit`, `start_time_limit_or_refuse`, `compute_read_only`). A few helpers with a single user stayed where they were (`indexed_failure`, used by `Known`; `ct_mapping`, used by `import.rs`); moving them is a follow-up. Each child that adds methods opens its own `impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R>` block, as the earlier children do. New children import explicitly (`use super::{..}` for the kernel, `use super::<child>::{..}` for siblings; no globs). The reply and result DTOs are in `reply.rs`, which uses the root's `diagnostic` and `protocol_error` (so root and `reply` depend on each other, as the root and the earlier children always did); `catalog_table.rs` uses `reply`, and the root imports its `entry`; `catalog.rs` uses `catalog_table`, `reply` and `cip`; `dispatch.rs` imports the parameter types of the operation files and reaches `row` and `operation_catalog` as methods. The results of chem.validate, chem.properties, chem.aromaticity, chem.identity and MOL/SDF stayed in `reply.rs` beside `OperationResult`; moving each into its operation's file, as the earlier children do, is a follow-up. Cross-child items are `pub(super)` (25, each forced by the compiler); no item became `pub` or `pub(crate)`. Eight crate paths nothing used are gone: seven result types defined in the old root (`ValenceResult`, `ValenceAtom`, `PropertiesResult`, `PropertyValenceWarning`, `CtPreviewResult`, `CtExportResult`, `CtExportMapping`) are now reachable only inside `operations` because their `crate::operations::<Name>` re-export would be an unused `pub use` (an error under `-D warnings`), and the alias `TemplateReplacement` was dropped; `lib.rs` never exported any of them. `property_tests` is a child file with the same module path, so test IDs are unchanged.

**Domain document layout (done in T0, tenth PR).** `crates/domain/src/document.rs` is a public module, so every one of the 27 public items that moved is re-exported by name and all `chemifree_domain::document::<Name>` and `crate::document::<Name>` paths are unchanged. The root keeps the module doc, the 18 constants, `DocumentId`, the `serial_id` macro with `AtomId`, `BondId`, `ObjectId` and `GroupId`, and the definitions whose private fields or tuple constructors the children use: `Content`, `Draft`, `Created`, `Direction`, `unique`, `DocumentParts`, `RestoreError` and `Document`; its one unit test stays inline. Value types are in `entities`, the command vocabulary in `command`, edit and history errors in `error`, `Change`/`ChangeSet`/`replay` in `change_set`, `impl Content` in `content`, `Document::apply*`/`undo`/`redo` in `history`, `Numbering` and the read accessors in `accessors`, construction/`restore`/`to_parts` in `lifecycle`, the `Draft` helpers in `draft`, and `Draft::apply` in `apply`; each child that adds methods opens its own `impl Document` or `impl Draft` block. Children import public items through the root path (`use super::{Atom, EditError}`), as the three earlier children do, and `pub(super)` helpers as `super::<child>::<item>` (only `history` → `change_set` and `lifecycle` → `history`). Value types and errors refer to each other (`Atom::validate` returns `EditError`, which carries `AtomRef`/`BondRef`/`GroupRef`). 42 items gained `pub(super)`, each forced by the compiler; no item became `pub` or `pub(crate)`. `apply.rs` is the one child over about 600 lines; splitting `Draft::apply` by command family is a follow-up.

**Native file format layout (done in T0, eleventh PR).** `crates/providers/src/file_format.rs` is private to the providers crate; its 13 crate-visible names (`encode`, `encode_draft`, `decode`, `decode_draft`, `decode_revision`, `decode_draft_info`, `earlier_version`, `earlier_draft_version` and the five stored settings enums) are re-exported with `pub(crate) use`, so `file_store.rs` and `preference_store.rs` are unchanged. The root keeps the version registry: the module doc, the format and version constants, the inline legacy modules `v6`, `v5`, `v4`, `v2` and `v1` (byte-identical), `required_option`, the header and `Version` parsing and `earlier`. A format bump still also edits `scene` (the current shapes), `checks` (version-gated fields) and `read` (the per-version dispatch), and the root privately imports the `records`, `scene` and `settings` names the inline legacy modules use through `use super::{..}`, so root and children depend on each other. Stored shapes are in `settings` (settings and their conversions), `records` (graph, stereo and history records shared across versions, the version 2 and 3 shells and the record traits; the version 4 to 6 shells stay in the inline modules) and `scene` (the version 30 document); codecs in `graph` (atoms, bonds, stereo, groups, value parsers), `objects` (scene objects, references, selection, fragment displays) and `changes` (change sets); `migrate` turns versions 1 to 6 into current parts (the unmarked-to-marked bond conversion stays beside its types in `records`, and the record-trait impls for the legacy records are in `graph`), `checks` holds the version-gated raw-JSON field checks, and `write`/`read` are the entry points. The stored shapes are plain serde data whose fields the codecs build and read, so unlike the domain split the structs moved out of the root and their fields became `pub(super)` where the compiler required it: 163 fields and 97 items (records 64 fields and 33 items, scene 99 and 27, the other children only items); visibility stays inside `file_format`, and no item became `pub` or `pub(crate)`. The stale "1 to 26" doc comments and the hand-listed version list in the `version` error text were left as they were (the error text is pinned by tests); the doc comments were corrected to 1 to 29 during review; the error text and a `Version` registry that needs one edit per format bump are follow-ups.

**Deferred, with the point at which each is taken up:**

| Item | Evidence | When |
| --- | --- | --- |
| DATA loaders for engines that do not exist yet sit in `application` | About 17,300 of its 50,800 source lines: `phase4_*`, `phase6_profiles.rs`, `naming_*`, `prediction_*`, `nmr_profile.rs`, `prepared_*`, `nickname_data.rs`, `layout_data_binding.rs`, `active_data.rs` and `active_data/`. The general DATA registry (`data.rs`, `data_formats.rs`, `data_profiles.rs`, `active_registry.rs`) and the `mass_*` files, about 3,300 lines, serve the implemented mass and isotope operation and stay | Move to a separate crate and rename when the first engine that reads them is built (planned at the start of track T7) |
| The contract is written twice by hand | 85 Rust DTO types and the TypeScript validators | At P82: generate a schema from the Rust types for the MCP tool list and use it to check the TypeScript validators for drift. Not in P82 S1, S2 and S5: the tools' schemas come from the adapter's own argument types (S5's analysis and export arguments are hand-written copies of the parameter structs, typed at the JSON level), and the S2 transaction tool gave `commands` an open schema (until S4 PR3), which the server validates. Generating the command schemas from the Rust DTOs, with a drift check against serde and the TypeScript validators, is P82 S4: the `schema` feature of `chemifree-application` derives the command schema, checked in as `crates/application/tests/data/command-schema/commands.schema.json` with a serde corpus (S4 PR1), and `npm run check` runs the corpus through ajv against that schema, with an accept and a reject case for every command (S4 PR2, `scripts/command-schema-check.mjs`); the MCP transaction tool's `commands` uses that schema within a 64 KiB `tools/list` budget (S4 PR3); and the corpus is compiled against the web's `Command` type with the web's TypeScript options, with every web/serde difference that a corpus case exercises recorded as a web override (S4 PR4, `scripts/command-schema-web-check.mjs`). S4 is done; the web's reply guards that share payload types with commands (S4 D8) have no owning roadmap row |
| About 190 integration test binaries | The shared build cache is about 41 GiB | P86 |
| How a local MCP adapter runs | A separate process embedding `Application`, like the CLI, would not show an agent's unsaved edits in the open web editor | Done in P82 (S1 read tools, S2 edit and save tools, S5 analysis and export tools, S4 the generated command schema, S3 read-only resources, S6 the completion record): `apps/mcp` is a stdio MCP server that calls the running local server's HTTP API, so every edit goes through that server's `Application` (P87 came first) |

## Order of work

The execution order after the first batch (through P15) is recorded as tracks T0–T9 in the roadmap's `tracks` field
and shown on the roadmap page. PR counts there are rough and are re-cut when a track starts.
A track starts on the user's request.
