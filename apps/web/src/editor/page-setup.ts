/**
 * The page setup of the web editor: the input the Page setup card sends, its defaults and typed values, and the
 * sentences for the page list and the page edits. Pure, so the node client checks load it. The service owns the
 * rules (CONTRACT.md "Page setup (P40)" and "Page operations (P40 S2)"); this module only shapes what is sent and
 * says what came back.
 */
import { formatLength, fromDisplay, toDisplay, type Typed } from '@/editor/settings'
import type {
  DisplayUnit,
  DocumentView,
  PageCellLayout,
  PageEditKind,
  PageEditPlan,
  PagePreset,
  PageSetupInput,
  PageSetupView,
  ScenePages,
} from '@/lib/document-contract'

/** The size of each paper preset in pt, portrait. The service accepts either way round, within 0.01 pt. */
export const PAGE_PRESET_SIZES = {
  a4: { width: 595.2756, height: 841.8898 },
  letter: { width: 612, height: 792 },
} as const

/** The margin of every side of a new setup, in pt. */
export const DEFAULT_PAGE_MARGIN_PT = 36

export const PAGE_PRESET_NAMES: Readonly<Record<PagePreset, string>> = { a4: 'A4', letter: 'Letter', custom: 'Custom' }

/** The sentence for a plan or commit that the service refused because the drawing has moved on. */
export const PAGE_PLAN_STALE = 'The drawing changed after this plan. Try again.'

export type PageOrientation = 'portrait' | 'landscape'
export type PageLengthField = 'width' | 'height' | 'top' | 'right' | 'bottom' | 'left'
export type PageCountField = 'columns' | 'rows'

/** The input `set_page_setup` takes for a snapshot's setup. Orientation is derived from the size, so it is never sent. */
export function pageSetupInput(view: PageSetupView): PageSetupInput {
  return {
    preset: view.preset,
    size_pt: { width: view.size_pt.width, height: view.size_pt.height },
    margins_pt: { top: view.margins_pt.top, right: view.margins_pt.right, bottom: view.margins_pt.bottom, left: view.margins_pt.left },
    origin_pt: { x: view.origin_pt.x, y: view.origin_pt.y },
    columns: view.columns,
    rows: view.rows,
  }
}

/**
 * Whether the drawing has no ink: no atoms, and no scene object other than instances and groups. A caption,
 * graphic or image is ink, and a group only lists objects that are checked on their own.
 */
export function drawingIsEmpty(document: DocumentView): boolean {
  return document.atoms.length === 0 && (document.scene?.objects ?? []).every((object) => object.kind === 'instance' || object.kind === 'group')
}

/**
 * A new setup: A4 portrait with the default margins and one cell. Its origin puts the first printable area on the
 * top-left of the drawing's view box, so the drawing starts inside the first cell. An empty drawing, or no layout,
 * gives (0, 0).
 */
export function defaultPageSetup(viewBox: { x: number; y: number; width: number; height: number } | null, empty: boolean): PageSetupInput {
  const margins = { top: DEFAULT_PAGE_MARGIN_PT, right: DEFAULT_PAGE_MARGIN_PT, bottom: DEFAULT_PAGE_MARGIN_PT, left: DEFAULT_PAGE_MARGIN_PT }
  // `|| 0` turns the -0 that flooring a value at zero can give into 0.
  const origin = viewBox === null || empty
    ? { x: 0, y: 0 }
    : { x: Math.floor(viewBox.x - margins.left) || 0, y: Math.floor(viewBox.y - margins.top) || 0 }
  return {
    preset: 'a4',
    size_pt: { width: PAGE_PRESET_SIZES.a4.width, height: PAGE_PRESET_SIZES.a4.height },
    margins_pt: margins,
    origin_pt: origin,
    columns: 1,
    rows: 1,
  }
}

/** Landscape exactly when the width is greater than the height (CONTRACT.md "Page setup (P40)"). */
export function orientationOf(size: { width: number; height: number }): PageOrientation {
  return size.width > size.height ? 'landscape' : 'portrait'
}

/** `setup` turned to `orientation`: the width and height swap when the orientation differs. */
export function withOrientation(setup: PageSetupInput, orientation: PageOrientation): PageSetupInput {
  if (orientationOf(setup.size_pt) === orientation) return { ...setup }
  return { ...setup, size_pt: { width: setup.size_pt.height, height: setup.size_pt.width } }
}

/** `setup` with `preset`. A4 and Letter take their size in the orientation the setup has; Custom keeps its size. */
export function withPreset(setup: PageSetupInput, preset: PagePreset): PageSetupInput {
  if (preset === 'custom') return { ...setup, preset }
  const { width, height } = PAGE_PRESET_SIZES[preset]
  const size_pt = orientationOf(setup.size_pt) === 'landscape' ? { width: height, height: width } : { width, height }
  return { ...setup, preset, size_pt }
}

/** `setup` with one length set, in pt: a side of the size, or a margin. */
export function withLength(setup: PageSetupInput, field: PageLengthField, pt: number): PageSetupInput {
  if (field === 'width' || field === 'height') return { ...setup, size_pt: { ...setup.size_pt, [field]: pt } }
  return { ...setup, margins_pt: { ...setup.margins_pt, [field]: pt } }
}

/** `setup` with the number of columns or rows set. The service checks the range and the cell limit. */
export function withCount(setup: PageSetupInput, field: PageCountField, value: number): PageSetupInput {
  return field === 'columns' ? { ...setup, columns: value } : { ...setup, rows: value }
}

/**
 * What `text`, typed in `unit` into a length that is `current` pt, asks for. Blank text or a value that is not a
 * finite number is invalid, and the value already shown is no change. There is no range check: the service
 * refuses a size or margin it does not allow, and names the field.
 */
export function typedLength(text: string, current: number, unit: DisplayUnit): Typed {
  const typed = text.trim() === '' ? Number.NaN : Number(text)
  if (!Number.isFinite(typed)) return { kind: 'invalid' }
  if (typed === toDisplay(current, unit)) return { kind: 'unchanged' }
  const pt = fromDisplay(typed, unit)
  return pt === current ? { kind: 'unchanged' } : { kind: 'set', pt }
}

/** What `text` asks for as a count of columns or rows that is `current` now: a whole number, or invalid. */
export function typedCount(text: string, current: number): { kind: 'unchanged' } | { kind: 'invalid' } | { kind: 'set'; value: number } {
  const value = text.trim() === '' ? Number.NaN : Number(text)
  if (!Number.isSafeInteger(value)) return { kind: 'invalid' }
  return value === current ? { kind: 'unchanged' } : { kind: 'set', value }
}

/** The name of a page in the list and in messages. It counts from 1 as people do; the service numbers cells from 0. */
export function pageCellLabel(cell: Pick<PageCellLayout, 'index' | 'column' | 'row'>): string {
  return `Page ${cell.index + 1} (row ${cell.row + 1}, column ${cell.column + 1})`
}

/** The crossing and off-grid counts of a page grid as sentences, or null when no unit crosses and none lies off the grid. */
export function pageGridStatus(pages: ScenePages): string | null {
  const sentences: string[] = []
  for (const cell of pages.cells) {
    const count = cell.crossing.length
    if (count > 0) sentences.push(`${pageCellLabel(cell)}: ${count} ${count === 1 ? 'item crosses' : 'items cross'} the printable area.`)
  }
  const outside = pages.offGrid.length
  if (outside > 0) sentences.push(`${outside} ${outside === 1 ? 'item lies' : 'items lie'} outside every page.`)
  return sentences.length > 0 ? sentences.join(' ') : null
}

/**
 * The sentence for a refused plan or commit. The service gives the reason in `stateReason`; a reason without a
 * sentence here shows the service's message.
 */
export function pageEditRefusalSentence(
  kind: PageEditKind,
  error: { code: string; message: string; stateReason?: string },
  from: number,
  to: number,
  pages: ScenePages | null,
): string {
  if (error.code === 'revision_conflict') return PAGE_PLAN_STALE
  if (error.code !== 'invalid_command') return error.message
  switch (error.stateReason) {
    case 'page_setup_missing':
      return 'The drawing has no page setup. Turn pages on first.'
    case 'page_index_out_of_range':
      return 'That page is not in the grid. Choose pages from the list.'
    case 'page_same_cell':
      return 'Choose two different pages.'
    case 'page_crossing_unit': {
      // The service checks `from` first, then `to` for a move, so name the first of them that has a crossing unit.
      const candidates = kind === 'move' ? [from, to] : [from]
      const index = candidates.find((candidate) => crossingCount(pages, candidate) > 0) ?? from
      return `${cellName(pages, index)} has an item that crosses its printable area. Move it inside the dashed rectangle first.`
    }
    case 'page_coordinate_limit':
      return 'The move would put items beyond the document coordinate limit (100,000 pt).'
    case 'page_target_not_empty':
      return `${cellName(pages, to)} is not empty. Duplicate into an empty page.`
    default:
      return error.message
  }
}

/**
 * The sentence that describes a plan before its commit: the offset, or that nothing would change. A move between two
 * pages with units exchanges them; with an empty page only the units of the other page move, by the offset or its
 * inverse, so the sentence names the page that holds them (CONTRACT.md "Page operations (P40 S2)").
 */
export function pageEditPlanText(plan: Pick<PageEditPlan, 'kind' | 'unchanged' | 'delta' | 'input'>, unit: DisplayUnit, pages: ScenePages): string {
  if (plan.unchanged) return nothingText(plan.kind)
  const { kind, delta, input } = plan
  const across = formatLength(delta.dx, unit)
  const down = formatLength(delta.dy, unit)
  if (kind === 'move') {
    const fromHolds = holdsUnits(pages, input.from)
    const toHolds = holdsUnits(pages, input.to)
    if (fromHolds && toHolds) {
      return `Page ${input.from + 1} and page ${input.to + 1} exchange their content: page ${input.from + 1}'s moves by ${across} across and ${down} down, page ${input.to + 1}'s by the opposite. Confirm to apply it as one edit.`
    }
    if (fromHolds) {
      return `Page ${input.from + 1}'s content moves by ${across} across and ${down} down onto empty page ${input.to + 1}. Confirm to apply it as one edit.`
    }
    if (toHolds) {
      // The service moves the units of `to` by the inverse of the offset; a zero offset reads as 0 whatever its sign.
      const backAcross = formatLength(-delta.dx, unit)
      const backDown = formatLength(-delta.dy, unit)
      return `Page ${input.to + 1}'s content moves by ${backAcross} across and ${backDown} down onto empty page ${input.from + 1}. Confirm to apply it as one edit.`
    }
    // Two empty pages move nothing, which the service reports as unchanged.
    return nothingText(kind)
  }
  return `Page ${input.from + 1}'s content is copied onto page ${input.to + 1}, offset by ${across} across and ${down} down. Confirm to add the copies as one edit.`
}

/** The sentence after a commit. */
export function pageEditDoneText(kind: PageEditKind, unchanged: boolean): string {
  if (unchanged) return nothingText(kind)
  return kind === 'move'
    ? 'Moved as one edit. Undo restores the pages.'
    : 'Copied as one edit; the copies are selected. Undo removes them.'
}

function nothingText(kind: PageEditKind): string {
  return kind === 'move' ? 'Nothing to move.' : 'Nothing to copy.'
}

/** The number of crossing units of cell `index`; zero when the grid is not known or has no such cell. */
function crossingCount(pages: ScenePages | null, index: number): number {
  return pages?.cells[index]?.crossing.length ?? 0
}

/** Whether cell `index` holds units; a grid without that cell holds none, as `crossingCount` reads it. */
function holdsUnits(pages: ScenePages, index: number): boolean {
  return (pages.cells[index]?.members.length ?? 0) > 0
}

/** The label of cell `index`, or its 1-based number when the grid does not hold that cell. */
function cellName(pages: ScenePages | null, index: number): string {
  const cell = pages?.cells[index]
  return cell ? pageCellLabel(cell) : `Page ${index + 1}`
}
