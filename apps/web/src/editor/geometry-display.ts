// Display helpers for geometry objects (P37): the state labels, values to two decimals with their units, the basis text,
// and the rule that decides whether a document.geometry_inspect reply may be shown. The service evaluates geometry; these
// helpers only format the states and values it returned.
import { samePropertySnapshot, type DocumentView } from '@/lib/document-contract'
import type { GeometryBasis } from '@/lib/document-contract/model'
import type { GeometryState } from '@/lib/document-contract/render-scene'
import type {
  GeometryInspection,
  GeometryInspectionItem,
  GeometryPoint,
  GeometrySpace,
  GeometryValue,
} from '@/lib/document-contract/geometry-inspection'

export const GEOMETRY_2D_UNIT = 'pt'
export const GEOMETRY_3D_UNIT = 'angstrom'

/** The label of a geometry state. The switch has a `never` default, so a new state fails the build until it is labelled. */
export function geometryStateLabel(state: GeometryState): string {
  switch (state) {
    case 'ok':
      return 'OK'
    case 'coincident_points':
      return 'Coincident points'
    case 'collinear_points':
      return 'Collinear points'
    case 'needs_3d':
      return 'Needs 3D coordinates'
    case 'mixed_instances':
      return 'Bases in different placements'
    case 'not_applicable':
      return 'Not applicable'
    case 'basis_degenerate':
      return 'Degenerate basis'
    default: {
      const unhandled: never = state
      throw new Error(`Unhandled geometry state ${String(unhandled)}`)
    }
  }
}

/** Two decimals; negative zero is written 0.00. */
export function formatGeometryNumber(value: number): string {
  const text = value.toFixed(2)
  return text === '-0.00' ? '0.00' : text
}

/** `(x, y)` or `(x, y, z)`. */
export function formatGeometryPoint(point: GeometryPoint): string {
  const z = point.z === undefined ? '' : `, ${formatGeometryNumber(point.z)}`
  return `(${formatGeometryNumber(point.x)}, ${formatGeometryNumber(point.y)}${z})`
}

/** A point with the unit after it, or a line or normal with the unit after its origin. */
export function formatGeometryValue(value: GeometryValue, unit: string): string {
  if ('direction' in value) {
    return `origin ${formatGeometryPoint(value.origin)} ${unit}, direction ${formatGeometryPoint(value.direction)}`
  }
  if ('normal' in value) {
    return `origin ${formatGeometryPoint(value.origin)} ${unit}, normal ${formatGeometryPoint(value.normal)}`
  }
  return `${formatGeometryPoint(value)} ${unit}`
}

/** The state label, followed by the value only in state ok (docs/CONTRACT.md: a value is reported only for `ok`). */
export function geometrySpaceText(space: GeometrySpace, unit: string): string {
  const label = geometryStateLabel(space.state)
  return space.state === 'ok' && space.value !== null ? `${label}: ${formatGeometryValue(space.value, unit)}` : label
}

/** `a2 in s1, g7`: an atom entry with its placement, an object entry by id. */
export function geometryBasisText(basis: readonly GeometryBasis[]): string {
  return basis.map((entry) => ('atom' in entry ? `${entry.atom} in ${entry.instance}` : entry.object)).join(', ')
}

/**
 * The settled result of one document.geometry_inspect call for one object. `generation` is the service process that
 * answered; a failure names the drawing it was asked about by `documentId` and `revision`.
 */
export type GeometryInspectionOutcome =
  | { kind: 'ok'; generation: number; objectId: string; inspection: GeometryInspection }
  | { kind: 'failed'; generation: number; objectId: string; documentId: string; revision: number; message: string }

/** What an inspector shows for one object: nothing accepted yet, the accepted item, or the accepted failure. */
export type InspectionView<T> =
  | { kind: 'checking' }
  | { kind: 'ready'; item: T }
  | { kind: 'failed'; message: string }

export type GeometryInspectionView = InspectionView<GeometryInspectionItem>

/** The text of a row while no reply is accepted (U+2026, as docs/CONTRACT.md writes it). */
export const INSPECTION_CHECKING_TEXT = 'Checking…'
export const INSPECTION_UNAVAILABLE_TEXT = 'Unavailable'

/**
 * The inspection to show for one object. A reply is used only when it is for this object, from this service process and
 * for exactly the drawing on screen (id, revision, atoms with xyz, bonds, stereo, scene); otherwise the view is checking.
 * A failure is used only for the drawing on screen. `pick` reads the object's item from the reply (`objects` for geometry,
 * `measurements` for measurements).
 */
export function inspectionView<T extends { id: string }>(
  document: DocumentView,
  objectId: string,
  generation: number,
  outcome: GeometryInspectionOutcome | null,
  pick: (inspection: GeometryInspection) => readonly T[],
): InspectionView<T> {
  if (outcome === null || outcome.generation !== generation || outcome.objectId !== objectId) {
    return { kind: 'checking' }
  }
  if (outcome.kind === 'failed') {
    const sameDrawing = outcome.documentId === document.id && outcome.revision === document.revision
    return sameDrawing ? { kind: 'failed', message: outcome.message } : { kind: 'checking' }
  }
  if (!samePropertySnapshot(document, outcome.inspection.snapshot)) return { kind: 'checking' }
  const item = pick(outcome.inspection).find((entry) => entry.id === objectId)
  return item ? { kind: 'ready', item } : { kind: 'checking' }
}

/** The inspection to show for one geometry object (see inspectionView). */
export function geometryInspectionView(
  document: DocumentView,
  objectId: string,
  generation: number,
  outcome: GeometryInspectionOutcome | null,
): GeometryInspectionView {
  return inspectionView(document, objectId, generation, outcome, (inspection) => inspection.objects)
}

/** The text of one read-only row: "Checking…" while no reply is accepted, "Unavailable" after a failure, else `ready(item)`. */
export function inspectionRowText<T>(view: InspectionView<T>, ready: (item: T) => string): string {
  if (view.kind === 'checking') return INSPECTION_CHECKING_TEXT
  if (view.kind === 'failed') return INSPECTION_UNAVAILABLE_TEXT
  return ready(view.item)
}

/** The row text of a geometry object: the state with its value in 2D or 3D. */
export function geometryRowText(view: GeometryInspectionView, space: 'd2' | 'd3'): string {
  return inspectionRowText(view, (item) => geometrySpaceText(item[space], space === 'd2' ? GEOMETRY_2D_UNIT : GEOMETRY_3D_UNIT))
}
