# P41 completion (documented limit): compute outside the session lock, time limits, cancel and revision guard

Roadmap scope: "배치·검색·예측을 편집 세션의 전역 잠금 밖에서 실행하는 작업 경계를 둔다. 취소·시간·메모리 예산·진행 상태와 결과 적용을 정의한다." Acceptance: "계산 중 다른 문서를 편집할 수 있고 오래된 revision의 결과는 자동 적용되지 않는다. 취소·실패 시 문서가 바뀌지 않고 API·CLI가 동일 상태를 보고한다." Closed as a documented limit by user decision (2026-12-06), recorded in the P82 S6 completion PR. Delivered by #105, #234, #248, #252, #253, #254, #255, #263, #264, #265, #266 and #267 (the earlier ones before the tracks were set on 2026-11-10; the later ones in track T0, issue #106). The same boundary was reused by `layout.structure` (P42, #272/#273), which is P42's delivery, not P41's.

Slice records: `p41-compute-gate.md`, `p41-read-only-time-limit.md`, `p41-lock-placement.md`, `p41-web-stop-display.md`, `p26-cip-time-limit.md`; CONTRACT "Computation time limit and cancel" and the "Slow storage" item.

## Criterion → evidence

| Criterion | Evidence |
|---|---|
| Other documents can be edited during a computation | `chem.aromaticity_convert` computes on a copy outside the session lock (#105; `crates/application/tests/compute_budget.rs` `convert_does_not_hold_the_session_lock`); the read-only inspections and SMILES export hold no lock while they compute (#252, #253); a bounded concurrency gate for the conversion and `chem.cip` (#248, `crates/application/tests/compute_gate.rs`). Traceability `API-01.5`. |
| A result for an old revision is not applied | The conversion is refused with `revision_conflict` when the revision moved during the computation (`stale_conversion_is_refused_not_applied`); the inspections commit nothing. |
| Cancel or failure leaves the document unchanged; API and CLI report the same | A stopped computation changes nothing and is computed again when retried (`cancelled_conversion_changes_nothing_and_is_computed_again_when_retried`); `time_limit` is the same diagnostic over HTTP and the CLI (conformance case `compute-time-limit-refused`, contract smoke). `cancelled` comes from HTTP (a closed connection) or the host's stop; the web shows both as a stop notice (#255). |
| Time budget | `time_limit_ms` (default 5 s, at most 8 s) for the conversion, `chem.cip` (#234), `chem.aromaticity`, `chem.identity`, `chem.substructure`, `chem.properties` (#252), SMILES export (#253), `chem.stereo` (#265) and `chem.inchi` (#266); one deadline per request. |

## Documented limits (not done)

- No job resource, progress reporting or memory budget: computations are bounded by time and stopped by the client or the host, not tracked as jobs. Batch work (P83) and prediction engines do not exist yet, so the scope's "배치·예측" have nothing to run.
- The CLI cannot cancel: its only stop is the time limit (CONTRACT), so API/CLI parity holds for `time_limit`, not for `cancelled`.
- Storage I/O that still runs under the session lock (session refresh reads, first-open loads, closed-document graph reads, per-reply draft lookups, create/copy commits) needs new state and a design first; `chem.validate` stays under the lock (its copy would cost as much as the check). See the CONTRACT "Slow storage" item and ARCHITECTURE.
- `chem.inchi` checks the deadline before the native call and once the native-call lock is held, but does not interrupt the call; a per-request `-W` (option B) and process isolation (option D) are user decisions.
- Operations other than those above and `layout.structure` (P42) have no time limit or cancel (traceability `API-01.rest`, follow-ups P83, P84, P86).
- No open roadmap row owns the lock-in storage moves; P86 (large documents, caches, memory) is the closest. Issue #106 keeps the detailed list; the items start only on the user's request.
