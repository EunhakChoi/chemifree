import { useRef, useState } from 'react'

import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldGroup, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field'
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { PAGE_PLAN_STALE, pageCellLabel, pageEditDoneText, pageEditPlanText, pageEditRefusalSentence } from '@/editor/page-setup'
import { pageListView, type SceneLayoutState } from '@/editor/scene-layout'
import { selectionSnapshot } from '@/editor/scene-selection'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import {
  ApiError,
  settingsOf,
  type DocumentView,
  type PageCellLayout,
  type PageEditInput,
  type PageEditKind,
  type PageEditPlan,
} from '@/lib/document-contract'

/** What the page operations show: nothing yet, a plan or commit in flight, or the outcome of the last one. */
type PageOperation =
  | { kind: 'idle' }
  | { kind: 'planning' }
  | { kind: 'planned'; plan: PageEditPlan; generation: number }
  | { kind: 'committing'; plan: PageEditPlan }
  | { kind: 'refused'; documentId: string; text: string; reason: string | null }
  | { kind: 'done'; documentId: string; revision: number; text: string }

/**
 * The page list of a drawing with a page setup, and its Move and Duplicate page edits (CONTRACT.md "Page operations
 * (P40 S2)"). Each edit is planned read-only at the revision on screen; only the Confirm of that plan commits it,
 * with the plan's own input. The list shows the pages of the last layout of this drawing; while there are none, it shows
 * the status that `pageListView` gives: the wait for the first answer, or the failure of its request.
 */
export function PageOperations({ document, editor, scene }: { document: DocumentView; editor: DocumentEditor; scene: SceneLayoutState }) {
  const view = pageListView(scene, document, editor.serviceGeneration)
  const unit = settingsOf(document).display_unit
  const [from, setFrom] = useState(0)
  const [to, setTo] = useState(1)
  const [operation, setOperation] = useState<PageOperation>({ kind: 'idle' })
  // Only the latest press writes state, so a plan that answers after a newer press is dropped.
  const presses = useRef(0)

  if (view.kind === 'status') return <p role="status">{view.text}</p>
  const pages = view.pages

  // A page chosen for a larger grid is clamped to the cells there are now, so the shown choice is always a cell.
  const lastCell = Math.max(pages.cells.length - 1, 0)
  const shownFrom = Math.min(from, lastCell)
  const shownTo = Math.min(to, lastCell)

  async function plan(kind: PageEditKind) {
    const input: PageEditInput = {
      document_id: document.id,
      expected_revision: document.revision,
      from: shownFrom,
      to: shownTo,
      selection_before: selectionSnapshot(editor.selection, document),
    }
    const generation = editor.serviceGeneration
    const pressed = ++presses.current
    setOperation({ kind: 'planning' })
    try {
      const answer = await editor.planPageEdit(kind, input)
      if (pressed === presses.current) setOperation({ kind: 'planned', plan: answer, generation })
    } catch (error: unknown) {
      if (pressed === presses.current) {
        setOperation({ kind: 'refused', documentId: document.id, text: pageEditRefusalSentence(kind, refusalOf(error), shownFrom, shownTo, pages), reason: reasonOf(error) })
      }
    }
  }

  function confirm(planned: PageEditPlan, generation: number) {
    setOperation({ kind: 'committing', plan: planned })
    // A null commit was not sent: the document or the service process changed after the plan, so the plan is stale.
    void editor.commitPageEdit(planned, generation).then(
      (commit) => setOperation(commit === null
        ? { kind: 'refused', documentId: planned.input.document_id, text: PAGE_PLAN_STALE, reason: null }
        : { kind: 'done', documentId: commit.snapshot.document.id, revision: commit.snapshot.document.revision, text: pageEditDoneText(planned.kind, commit.unchanged) }),
      (error: unknown) => setOperation({
        kind: 'refused',
        documentId: planned.input.document_id,
        text: pageEditRefusalSentence(planned.kind, refusalOf(error), planned.input.from, planned.input.to, pages),
        reason: reasonOf(error),
      }),
    )
  }

  // A plan answers only the drawing it was made for: the same document, revision and service process as on screen.
  const shownPlan = operation.kind === 'planned' ? operation : null
  const plannedCurrent = shownPlan !== null && shownPlan.plan.input.document_id === document.id &&
    shownPlan.plan.input.expected_revision === document.revision && shownPlan.generation === editor.serviceGeneration
  const refused = operation.kind === 'refused' && operation.documentId === document.id ? operation : null
  const done = operation.kind === 'done' && operation.documentId === document.id && operation.revision === document.revision ? operation : null
  const blocked = editor.busy || operation.kind === 'planning' || pages.cells.length < 2

  return (
    <>
      <FieldSet>
        <FieldLegend variant="label">Page list</FieldLegend>
        <ul data-testid="page-list" className="flex flex-col gap-1">
          {pages.cells.map((cell) => (
            <li key={cell.index} data-page-index={cell.index}>
              {`${pageCellLabel(cell)}: ${cell.members.length} on the page, ${cell.crossing.length} crossing the printable area`}
            </li>
          ))}
        </ul>
        <p data-testid="page-off-grid">{pages.offGrid.length} outside every page</p>
      </FieldSet>
      <FieldSet>
        <FieldLegend variant="label">Move or copy a page</FieldLegend>
        <FieldGroup className="gap-3">
          <PageSelect id="page-from" label="From" cells={pages.cells} value={shownFrom} disabled={editor.busy} onChoose={setFrom} />
          <PageSelect id="page-to" label="To" cells={pages.cells} value={shownTo} disabled={editor.busy} onChoose={setTo} />
        </FieldGroup>
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" size="sm" disabled={blocked} onClick={() => void plan('move')}>Move</Button>
          <Button variant="outline" size="sm" disabled={blocked} onClick={() => void plan('duplicate')}>Duplicate</Button>
        </div>
        {pages.cells.length < 2 && <FieldDescription>Add a column or row to move or copy between pages.</FieldDescription>}
        {operation.kind === 'planning' && <p role="status">Checking the page edit…</p>}
        {operation.kind === 'committing' && <p role="status">{operation.plan.kind === 'move' ? 'Moving the pages…' : 'Copying the page…'}</p>}
        {shownPlan !== null && !plannedCurrent && <p data-testid="page-op-stale">{PAGE_PLAN_STALE}</p>}
        {shownPlan !== null && plannedCurrent && <p data-testid="page-op-result" aria-live="polite">{pageEditPlanText(shownPlan.plan, unit, pages)}</p>}
        {shownPlan !== null && plannedCurrent && !shownPlan.plan.unchanged && (
          <Button size="sm" disabled={editor.busy} onClick={() => confirm(shownPlan.plan, shownPlan.generation)}>
            {shownPlan.plan.kind === 'move' ? 'Confirm move' : 'Confirm duplicate'}
          </Button>
        )}
        {refused !== null && (
          <Alert variant="destructive" data-testid="page-op-refusal" data-page-reason={refused.reason ?? undefined}>
            <AlertDescription>{refused.text}</AlertDescription>
          </Alert>
        )}
        {done !== null && <p data-testid="page-op-done" role="status">{done.text}</p>}
      </FieldSet>
    </>
  )
}

/** One page choice of the Move or Copy controls: its items are the cells, and a choice reports the cell's index. */
function PageSelect({ id, label, cells, value, disabled, onChoose }: {
  id: string
  label: string
  cells: readonly PageCellLayout[]
  value: number
  disabled: boolean
  onChoose: (index: number) => void
}) {
  const items = Object.fromEntries(cells.map((cell): [string, string] => [String(cell.index), pageCellLabel(cell)]))
  return (
    <Field data-disabled={disabled || undefined}>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Select items={items} value={String(value)} disabled={disabled} onValueChange={(next) => {
        const chosen = cells.find((cell) => String(cell.index) === next)
        if (chosen) onChoose(chosen.index)
      }}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {cells.map((cell) => <SelectItem key={cell.index} value={String(cell.index)}>{pageCellLabel(cell)}</SelectItem>)}
          </SelectGroup>
        </SelectContent>
      </Select>
    </Field>
  )
}

/** A failure as the page sentences read it: a service refusal as it is, any other failure by its message. */
function refusalOf(error: unknown): { code: string; message: string; stateReason?: string } {
  if (error instanceof ApiError) return error
  return { code: 'failed', message: error instanceof Error ? error.message : String(error) }
}

/** The reason the service gave for a refusal, or its code when it gave none; null for a failure that is not a refusal. */
function reasonOf(error: unknown): string | null {
  return error instanceof ApiError ? error.stateReason ?? error.code : null
}
