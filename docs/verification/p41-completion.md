# P41 completion (documented limit): compute outside the session lock, time limits, cancel and revision guard

Roadmap scope: "배치·검색·예측을 편집 세션의 전역 잠금 밖에서 실행하는 작업 경계를 둔다. 취소·시간·메모리 예산·진행 상태와 결과 적용을 정의한다." Acceptance: "계산 중 다른 문서를 편집할 수 있고 오래된 revision의 결과는 자동 적용되지 않는다. 취소·실패 시 문서가 바뀌지 않고 API·CLI가 동일 상태를 보고한다." Closed as a documented limit by user decision (2026-12-06), recorded in the P82 S6 completion PR. Delivered by #105, #234, #248, #252, #253, #254, #255, #263, #264, #265, #266 and #267 (track T0, issue #106).

## Criterion → evidence

| Criterion | Evidence |
|---|---|
| Other documents can be edited during a computation | `chem.aromaticity_convert` and `chem.cip` compute on a copy outside the session lock (#105, #234); the read-only inspections and SMILES export take no lock for the computation (#252, #253); a bounded concurrency gate (#248). Traceability `API-01.5`. |
| A result for an old revision is not applied | The conversion is refused with `revision_conflict` when the revision moved during the computation (#105); inspections commit nothing. |
| Cancel or failure leaves the document unchanged; API and CLI report the same | `time_limit` and `cancelled` diagnostics with no partial result, the same over HTTP and the CLI (conformance case `compute-time-limit-refused`, contract smoke); the web shows them as a stop notice (#255). |
| Time budget | `time_limit_ms` (default 5 s, at most 8 s) for the conversion, `chem.cip`, `chem.aromaticity`, `chem.identity`, `chem.substructure`, `chem.properties`, `chem.stereo`, `chem.inchi` and SMILES export; one deadline per request (#105–#266). |

## Documented limits (not done)

- No job resource, progress reporting or memory budget: computations are bounded by time and stopped by the client or the host, not tracked as jobs.
- Storage I/O that still runs under the session lock (session refresh reads, first-open loads, closed-document graph reads, per-reply draft lookups, create/copy commits) needs new state and a design first; `chem.validate` stays under the lock (its copy would cost as much as the check). See CONTRACT "Slow storage" and ARCHITECTURE.
- `chem.inchi` checks the deadline before the native call and once the native-call lock is held, but does not interrupt the call; a per-request `-W` (option B) and process isolation (option D) are user decisions.
- Operations other than those listed have no time limit or cancel (traceability `API-01.rest`, follow-ups P83, P84, P86).
- No open roadmap row owns the lock-in storage moves; P86 (large documents, caches, memory) is the closest. Issue #106 keeps the detailed list; the items start only on the user's request.
