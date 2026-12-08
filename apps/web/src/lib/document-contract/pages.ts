import { API_VERSION } from '@/lib/contract'
import { operationDataReply } from '@/lib/document-contract/editing'
import { isFiniteNumber, isRecord } from '@/lib/document-contract/guards'
import type { SelectionView } from '@/lib/document-contract/model'
import { ApiError, type DocumentResponse } from '@/lib/document-contract/responses'
import { documentResponse } from '@/lib/document-contract/transport'

/** The two page edits; each has a read-only plan and a commit (CONTRACT.md "Page operations (P40 S2)"). */
export type PageEditKind = 'move' | 'duplicate'

/** What a page plan or commit takes. Cell indices are row-major and 0-based, as the service numbers them. */
export interface PageEditInput {
  document_id: string
  expected_revision: number
  from: number
  to: number
  selection_before?: SelectionView
}

/** The offset in pt that the units of cell `from` move or copy by. */
export interface PageDelta {
  dx: number
  dy: number
}

/** A read-only page edit at the exact revision of `source`; `unchanged` marks a no-op on empty cells. */
export interface PageEditPlan {
  kind: PageEditKind
  input: PageEditInput
  source: DocumentResponse
  snapshot: DocumentResponse
  delta: PageDelta
  unchanged: boolean
}

/** A committed page edit; `unchanged` marks a no-op with no revision or history change. */
export interface PageEditCommit {
  kind: PageEditKind
  input: PageEditInput
  snapshot: DocumentResponse
  delta: PageDelta
  unchanged: boolean
}

/** The operation a page edit sends: its read-only `_plan` form, or the commit. */
export function pageEditOperation(kind: PageEditKind, plan: boolean): string {
  return `document.page_${kind}${plan ? '_plan' : ''}`
}

/**
 * Reads the plan reply for `request` (CONTRACT.md "Page operations (P40 S2)"). The source must be
 * the document at `input.expected_revision`. Throws the service's refusal, or an
 * `incompatible_response` error when the reply is not the candidate for `input`.
 */
export function readPagePlanReply(value: unknown, request: string, kind: PageEditKind, input: PageEditInput): PageEditPlan {
  const { result, revision, losses } = operationDataReply(value, request, pageEditOperation(kind, true))
  const { snapshot, delta } = readPageEditResult(result, losses, input)
  if (!isRecord(result.source)) throw incompatiblePageEdit()
  const source = documentResponse({ api_version: API_VERSION, ...result.source })
  if (source.document.id !== input.document_id || source.document.revision !== input.expected_revision || revision !== input.expected_revision) {
    throw incompatiblePageEdit()
  }
  return {
    kind,
    input: structuredClone(input),
    source,
    snapshot,
    delta,
    unchanged: snapshot.document.revision === input.expected_revision,
  }
}

/**
 * Reads the commit reply for `request` (CONTRACT.md "Page operations (P40 S2)"). A commit carries no
 * source, and its envelope revision is the revision of the snapshot. Throws like `readPagePlanReply`.
 */
export function readPageCommitReply(value: unknown, request: string, kind: PageEditKind, input: PageEditInput): PageEditCommit {
  const { result, revision, losses } = operationDataReply(value, request, pageEditOperation(kind, false))
  const { snapshot, delta } = readPageEditResult(result, losses, input)
  if (result.source !== undefined || revision !== snapshot.document.revision) throw incompatiblePageEdit()
  return {
    kind,
    input: structuredClone(input),
    snapshot,
    delta,
    unchanged: snapshot.document.revision === input.expected_revision,
  }
}

/** The checks both replies share: no losses, the same cells, a finite delta, and a snapshot that is unchanged or one revision on. */
function readPageEditResult(result: Record<string, unknown>, losses: unknown[], input: PageEditInput): { snapshot: DocumentResponse; delta: PageDelta } {
  if (losses.length !== 0 || result.from !== input.from || result.to !== input.to || !isRecord(result.snapshot)) throw incompatiblePageEdit()
  const delta = result.delta
  if (!isRecord(delta) || !isFiniteNumber(delta.dx) || !isFiniteNumber(delta.dy)) throw incompatiblePageEdit()
  const snapshot = documentResponse({ api_version: API_VERSION, ...result.snapshot })
  const revision = snapshot.document.revision
  if (snapshot.document.id !== input.document_id || (revision !== input.expected_revision && revision !== input.expected_revision + 1)) {
    throw incompatiblePageEdit()
  }
  return { snapshot, delta: { dx: delta.dx, dy: delta.dy } }
}

function incompatiblePageEdit(): ApiError {
  return new ApiError('incompatible_response', 'The local service returned an incompatible page edit.', 200)
}
