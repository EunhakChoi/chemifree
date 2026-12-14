import { parseGraphicCoordinate } from '@/editor/graphic-points'
import type { Command, DocumentView, SceneObject } from '@/lib/document-contract'
import type { GeometryBasis, GeometryKind } from '@/lib/document-contract/model'

/** A geometry scene object as the snapshot holds it (CONTRACT.md "Geometry objects (P37 S2a1)"). */
export type GeometryObject = Extract<SceneObject, { kind: 'geometry' }>

/** The two kinds whose value is a distance or a fraction. */
export type PointAtKind = 'point_at_distance' | 'point_at_fraction'

/** The name each kind is shown with in the inspector, the scene list and the add card. */
export const GEOMETRY_KIND_LABELS: Readonly<Record<GeometryKind, string>> = {
  centroid: 'Centroid',
  point_at_distance: 'Point at distance',
  point_at_fraction: 'Point at fraction',
  line: 'Line',
  plane: 'Plane',
  normal: 'Normal',
}

/** The six add buttons of the Geometry card, in display order. */
export const GEOMETRY_ADD_ACTIONS: ReadonlyArray<{ kind: GeometryKind; label: string }> = [
  { kind: 'centroid', label: 'Add centroid' },
  { kind: 'line', label: 'Add line' },
  { kind: 'plane', label: 'Add plane' },
  { kind: 'point_at_distance', label: 'Add point at distance' },
  { kind: 'point_at_fraction', label: 'Add point at fraction' },
  { kind: 'normal', label: 'Add normal' },
]

export const GEOMETRY_ADD_DESCRIPTION = 'Bases follow the selection order. A normal takes its point first and its plane second. Geometry objects have no chemical meaning.'

/** Inclusive limits of a point_at value: angstrom for a distance, a fraction otherwise (CONTRACT.md "Geometry objects (P37 S2a1)"). */
export const GEOMETRY_DISTANCE_LIMIT = 10_000
export const GEOMETRY_FRACTION_LIMIT = 100

export const DEFAULT_GEOMETRY_VALUE_TEXT: Readonly<Record<PointAtKind, string>> = { point_at_distance: '1.523', point_at_fraction: '0.5' }
export const GEOMETRY_VALUE_LABELS: Readonly<Record<PointAtKind, string>> = { point_at_distance: 'Distance', point_at_fraction: 'Fraction' }
export const GEOMETRY_VALUE_DESCRIPTIONS: Readonly<Record<PointAtKind, string>> = {
  point_at_distance: `Angstrom from the first point toward the second, from -${GEOMETRY_DISTANCE_LIMIT} to ${GEOMETRY_DISTANCE_LIMIT}.`,
  point_at_fraction: `Fraction of the way from the first point to the second, from -${GEOMETRY_FRACTION_LIMIT} to ${GEOMETRY_FRACTION_LIMIT}.`,
}
export const GEOMETRY_VALUE_MESSAGES: Readonly<Record<PointAtKind, string>> = {
  point_at_distance: `Enter a distance from -${GEOMETRY_DISTANCE_LIMIT} to ${GEOMETRY_DISTANCE_LIMIT} angstrom.`,
  point_at_fraction: `Enter a fraction from -${GEOMETRY_FRACTION_LIMIT} to ${GEOMETRY_FRACTION_LIMIT}.`,
}

/** Why an add is not available; the card shows these text strings on disabled actions. */
export const GEOMETRY_REASONS = {
  empty: 'Select atoms or geometry objects.',
  other: 'Select only atoms and geometry objects.',
  lineOrNormal: 'Lines and normals cannot be bases.',
  noPlacement: 'Choose a placement for the selected atoms.',
  normal: 'Needs one point and one plane.',
  planeOnlyForNormal: 'A plane can only be a basis of a normal.',
  pair: 'Needs exactly 2 points.',
} as const

/** The most points a centroid, a line or a plane takes (CONTRACT.md "Geometry objects (P37 S2a1)"). */
const GEOMETRY_POINT_LIMIT = 64

export function geometryTakesValue(kind: GeometryKind): kind is PointAtKind {
  return kind === 'point_at_distance' || kind === 'point_at_fraction'
}

/** Finite and inside the kind's inclusive limit. */
export function geometryValueValid(kind: PointAtKind, value: number): boolean {
  return Number.isFinite(value) && Math.abs(value) <= (kind === 'point_at_distance' ? GEOMETRY_DISTANCE_LIMIT : GEOMETRY_FRACTION_LIMIT)
}

/** Decimal text in the graphic coordinate grammar, inside the kind's limit. Blank or non-numeric text is null, never 0. */
export function parseGeometryValue(kind: PointAtKind, text: string): number | null {
  const value = parseGraphicCoordinate(text)
  return value !== null && geometryValueValid(kind, value) ? value : null
}

/** A point_at kind takes a valid value; every other kind takes none, so a value for it is refused. */
function geometryValueAccepted(kind: GeometryKind, value: number | null): boolean {
  return geometryTakesValue(kind) ? value !== null && geometryValueValid(kind, value) : value === null
}

export type GeometryBasisPlan = { basis: GeometryBasis[] } | { reason: string }

/** The atom ids, the geometry objects and the measurement ids of a document, read once per call. */
export function geometryIndex(document: DocumentView): { atoms: Set<string>; geometry: Map<string, GeometryObject>; measurements: Set<string> } {
  const atoms = new Set(document.atoms.map((atom) => atom.id))
  const geometry = new Map<string, GeometryObject>()
  const measurements = new Set<string>()
  for (const object of document.scene?.objects ?? []) {
    if (object.kind === 'geometry') geometry.set(object.id, object)
    else if (object.kind === 'measurement') measurements.add(object.id)
  }
  return { atoms, geometry, measurements }
}

/** The role a selected item fills: a line, a plane, or a point (an atom, or any other geometry object). */
export type BasisRole = 'point' | 'line' | 'plane'

/** One selected item in selection order: the role it fills and the basis it names. */
export interface PlannedBasis {
  role: BasisRole
  basis: GeometryBasis
}

/** The reasons a caller gives for the refusals the shared resolver finds; a missing `duplicate` or `measurement` skips that check. */
export interface SelectionReasons {
  duplicate?: string
  measurement?: string
  other: string
  noPlacement: string
  /** Geometry shapes the caller refuses, checked in this order over the whole selection before any item is resolved. */
  refused: ReadonlyArray<readonly [GeometryKind, string]>
}

/**
 * The selection resolved to roles and bases in its order, or the reason it resolves to none. Atoms join the active placement
 * and a geometry object keeps its id. The caller checks arity first and applies its own role rules to the items.
 */
export function resolveSelection(document: DocumentView, ordered: readonly string[], instance: string | null, reasons: SelectionReasons): { items: PlannedBasis[] } | { reason: string } {
  if (reasons.duplicate !== undefined && new Set(ordered).size !== ordered.length) return { reason: reasons.duplicate }
  const { atoms, geometry, measurements } = geometryIndex(document)
  if (reasons.measurement !== undefined && ordered.some((id) => measurements.has(id))) return { reason: reasons.measurement }
  if (ordered.some((id) => !atoms.has(id) && !geometry.has(id))) return { reason: reasons.other }
  for (const [shape, reason] of reasons.refused) {
    if (ordered.some((id) => geometry.get(id)?.geometry === shape)) return { reason }
  }
  const placed = instance === null ? undefined : document.scene?.instances.find((item) => item.id === instance)
  const items: PlannedBasis[] = []
  for (const id of ordered) {
    const object = geometry.get(id)
    if (object === undefined) {
      if (placed === undefined) return { reason: reasons.noPlacement }
      if (!placed.positions.some((position) => position.atom === id)) return { reason: `Atom ${id} is not in the active placement.` }
      items.push({ role: 'point', basis: { instance: placed.id, atom: id } })
    } else {
      items.push({ role: object.geometry === 'line' || object.geometry === 'plane' ? object.geometry : 'point', basis: { object: id } })
    }
  }
  return { items }
}

/**
 * The basis `kind` takes from the selection, in the selection's order, or the reason it takes none. Atoms join the active
 * placement; a geometry object keeps its id. A plane is a basis only of a normal, and a line or normal is never a basis.
 */
export function geometryBasisPlan(document: DocumentView, ordered: readonly string[], instance: string | null, kind: GeometryKind): GeometryBasisPlan {
  if (ordered.length === 0) return { reason: GEOMETRY_REASONS.empty }
  const resolved = resolveSelection(document, ordered, instance, {
    other: GEOMETRY_REASONS.other,
    noPlacement: GEOMETRY_REASONS.noPlacement,
    refused: [['line', GEOMETRY_REASONS.lineOrNormal], ['normal', GEOMETRY_REASONS.lineOrNormal]],
  })
  if ('reason' in resolved) return resolved
  const points = resolved.items.filter((item) => item.role === 'point').map((item) => item.basis)
  const planes = resolved.items.filter((item) => item.role === 'plane').map((item) => item.basis)
  if (kind === 'normal') return points.length === 1 && planes.length === 1 ? { basis: [points[0], planes[0]] } : { reason: GEOMETRY_REASONS.normal }
  if (planes.length > 0) return { reason: GEOMETRY_REASONS.planeOnlyForNormal }
  if (kind === 'point_at_distance' || kind === 'point_at_fraction') return points.length === 2 ? { basis: points } : { reason: GEOMETRY_REASONS.pair }
  const minimum = kind === 'plane' ? 3 : 2
  return points.length >= minimum && points.length <= GEOMETRY_POINT_LIMIT ? { basis: points } : { reason: `Needs ${minimum} to ${GEOMETRY_POINT_LIMIT} points.` }
}

/** Whether the selection holds an atom or a geometry object, the only items the Geometry card acts on. */
export function geometryAddVisible(document: DocumentView, selected: readonly string[]): boolean {
  const { atoms, geometry } = geometryIndex(document)
  return selected.some((id) => atoms.has(id) || geometry.has(id))
}

/** Why `kind` cannot be added from the selection with `value`, or null when it can. */
export function geometryAddReason(document: DocumentView, ordered: readonly string[], instance: string | null, kind: GeometryKind, value: number | null): string | null {
  const plan = geometryBasisPlan(document, ordered, instance, kind)
  if ('reason' in plan) return plan.reason
  if (geometryTakesValue(kind) && !geometryValueAccepted(kind, value)) return GEOMETRY_VALUE_MESSAGES[kind]
  return null
}

/** One press of an add button: the document, revision and selection it was planned from. */
export interface GeometryAddPress {
  documentId: string
  revision: number
  kind: GeometryKind
  ids: readonly string[]
  instance: string | null
  basis: GeometryBasis[]
  value: number | null
}

/** The press-time snapshot of one add, or null when the press would send nothing. */
export function geometryAddPress(document: DocumentView, ordered: readonly string[], instance: string | null, kind: GeometryKind, value: number | null): GeometryAddPress | null {
  const plan = geometryBasisPlan(document, ordered, instance, kind)
  if ('reason' in plan || !geometryValueAccepted(kind, value)) return null
  return { documentId: document.id, revision: document.revision, kind, ids: [...ordered], instance, basis: plan.basis, value }
}

/**
 * The single add_geometry a press sends, built from the latest document. A changed revision, or a selection that no longer
 * plans the same basis, sends nothing. The service reports its own refusals.
 */
export function geometryAddCommands(latest: DocumentView, press: GeometryAddPress): Command[] | null {
  if (latest.id !== press.documentId || latest.revision !== press.revision) return null
  const plan = geometryBasisPlan(latest, press.ids, press.instance, press.kind)
  if ('reason' in plan || JSON.stringify(plan.basis) !== JSON.stringify(press.basis)) return null
  if (!geometryValueAccepted(press.kind, press.value)) return null
  if (!geometryTakesValue(press.kind)) return [{ op: 'add_geometry', geometry: press.kind, basis: plan.basis }]
  return [{ op: 'add_geometry', geometry: press.kind, basis: plan.basis, value: press.value }]
}
