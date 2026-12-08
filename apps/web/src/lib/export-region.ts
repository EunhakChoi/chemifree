/**
 * The Region select of the Export card (P40 S5): which part of the drawing an SVG, PNG or PDF export draws. Pure, so
 * the node client checks load it. The service owns the region rules (CONTRACT.md); this module only names the choices
 * and shapes the region a preview sends.
 */
import { pageCellLabel } from '@/editor/page-setup'
import type { DocumentView, ExportRegion, SelectionView } from '@/lib/document-contract'
import { clipboardSelection } from '@/lib/document-contract/editing'

/** The whole drawing: the region of an export that names none. The client sends it as no region. */
export const DRAWING_REGION: ExportRegion = { kind: 'drawing' }

/** A Region select value: the whole drawing, the selection, or `page-N` for the page cell at row-major index N (from 0). */
export type RegionChoice = 'drawing' | 'selection' | `page-${number}`

export interface RegionOption {
  value: RegionChoice
  label: string
  disabled: boolean
}

const PAGE_CHOICE = /^page-(0|[1-9]\d*)$/

/** The number of page cells of the document's page setup: columns × rows, or 0 without one. */
function pageCellCount(document: DocumentView): number {
  const setup = document.page_setup
  return setup ? setup.columns * setup.rows : 0
}

/** 'Whole drawing', then 'Page N (row r, column c)' per page cell when a page setup exists (counted from 1), then 'Selection', disabled while `selectionEmpty`. */
export function regionOptions(document: DocumentView, selectionEmpty: boolean): RegionOption[] {
  const columns = document.page_setup?.columns ?? 1
  const pages = Array.from({ length: pageCellCount(document) }, (_, index): RegionOption => ({
    value: `page-${index}`,
    label: pageCellLabel({ index, column: index % columns, row: Math.floor(index / columns) }),
    disabled: false,
  }))
  return [{ value: 'drawing', label: 'Whole drawing', disabled: false }, ...pages, { value: 'selection', label: 'Selection', disabled: selectionEmpty }]
}

/** `choice` when the document still offers it, else 'drawing': a page that no longer exists falls back to the whole drawing. 'selection' is always kept; an unknown value gives 'drawing'. */
export function availableRegionChoice(choice: string, document: DocumentView): RegionChoice {
  if (choice === 'drawing' || choice === 'selection') return choice
  const page = PAGE_CHOICE.exec(choice)
  if (page !== null && Number(page[1]) < pageCellCount(document)) return `page-${Number(page[1])}`
  return 'drawing'
}

/** The region a preview requests for `choice`. `selection` is the selection frozen when the preview starts; it is copied. */
export function requestRegion(choice: RegionChoice, selection: SelectionView): ExportRegion {
  if (choice === 'drawing') return DRAWING_REGION
  if (choice === 'selection') {
    return { kind: 'selection', selection: clipboardSelection(selection) }
  }
  return { kind: 'page', index: Number(choice.slice('page-'.length)) }
}

/** Whether a selection names no object, atom or bond. */
export function selectionIsEmpty(selection: SelectionView): boolean {
  return selection.objects.length === 0 && selection.atoms.length === 0 && selection.bonds.length === 0
}
