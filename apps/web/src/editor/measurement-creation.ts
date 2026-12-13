import { geometryIndex } from '@/editor/geometry-creation'
import type { Command, DocumentView } from '@/lib/document-contract'
import type { GeometryBasis, GeometryKind, MeasurementKind } from '@/lib/document-contract/model'

/** The name each measurement kind is shown with in the inspector, the scene list and the add card. */
export const MEASUREMENT_KIND_LABELS: Readonly<Record<MeasurementKind, string>> = {
  distance: 'Distance',
  angle: 'Angle',
  dihedral: 'Dihedral',
}

/** The three add buttons of the Measurement card, in display order. */
export const MEASUREMENT_ADD_ACTIONS: ReadonlyArray<{ kind: MeasurementKind; label: string }> = [
  { kind: 'distance', label: 'Add distance' },
  { kind: 'angle', label: 'Add angle' },
  { kind: 'dihedral', label: 'Add dihedral' },
]

export const MEASUREMENT_ADD_DESCRIPTION = 'Bases follow the selection order; the second of three points is the angle vertex. A point comes before a line or plane, and a line before a plane. Measurements are live annotations, not constraints.'

/** Why an add is not available; the card shows these text strings on disabled actions. */
export const MEASUREMENT_REASONS = {
  empty: 'Select atoms or geometry objects.',
  duplicate: 'Select each basis only once.',
  measurement: 'A measurement cannot be a basis.',
  other: 'Select only atoms and geometry objects.',
  normal: 'A normal cannot be a basis.',
  noPlacement: 'Choose a placement for the selected atoms.',
  distance: 'Needs 2 points, or a point and a line or plane.',
  angle: 'Needs 3 points (the second is the vertex), or 2 lines or planes.',
  dihedral: 'Needs exactly 4 points.',
} as const

/** The role a basis fills in a measurement (CONTRACT.md "Measurements (P37 S3a)"). */
type BasisRole = 'point' | 'line' | 'plane'

/** One selected item in click order: the role it fills and the basis it names. */
interface PlannedBasis {
  role: BasisRole
  basis: GeometryBasis
}

export type MeasurementBasisPlan = { basis: GeometryBasis[] } | { reason: string }

/** The role a geometry object fills in a measurement; a normal fills none, so it is null. */
function measurementRole(shape: GeometryKind): BasisRole | null {
  if (shape === 'line') return 'line'
  if (shape === 'plane') return 'plane'
  return shape === 'normal' ? null : 'point'
}

/** The bases of `count` entries that are all points, in the selection order; null otherwise. */
function pointBasis(entries: readonly PlannedBasis[], count: number): GeometryBasis[] | null {
  return entries.length === count && entries.every((entry) => entry.role === 'point') ? entries.map((entry) => entry.basis) : null
}

/** A distance is two points, or a point and a line or plane, with the point first. */
function distanceBasis(entries: readonly PlannedBasis[]): GeometryBasis[] | null {
  if (entries.length !== 2) return null
  const [first, second] = entries
  if (first.role === 'point') return [first.basis, second.basis]
  return second.role === 'point' ? [second.basis, first.basis] : null
}

/** An angle is three points with the second as the vertex, or two lines or planes with a line first. */
function angleBasis(entries: readonly PlannedBasis[]): GeometryBasis[] | null {
  if (entries.length === 3) return pointBasis(entries, 3)
  if (entries.length !== 2 || entries.some((entry) => entry.role === 'point')) return null
  const [first, second] = entries
  return first.role === 'plane' && second.role === 'line' ? [second.basis, first.basis] : [first.basis, second.basis]
}

/** The role check of each kind over the selection order; null when the roles do not fit the kind. */
const BASIS_BY_KIND: Readonly<Record<MeasurementKind, (entries: readonly PlannedBasis[]) => GeometryBasis[] | null>> = {
  distance: distanceBasis,
  angle: angleBasis,
  dihedral: (entries) => pointBasis(entries, 4),
}

/**
 * The basis `kind` takes from the selection, in click order, or the reason it takes none (CONTRACT.md "Measurements (P37 S3a)").
 * Atoms join the active placement and a geometry object keeps its id. A normal and a measurement are never a basis. Degenerate
 * geometry is not refused here; the service decides it.
 */
export function measurementBasisPlan(document: DocumentView, ordered: readonly string[], instance: string | null, kind: MeasurementKind): MeasurementBasisPlan {
  if (ordered.length === 0) return { reason: MEASUREMENT_REASONS.empty }
  if (new Set(ordered).size !== ordered.length) return { reason: MEASUREMENT_REASONS.duplicate }
  const { atoms, geometry, measurements } = geometryIndex(document)
  if (ordered.some((id) => measurements.has(id))) return { reason: MEASUREMENT_REASONS.measurement }
  if (ordered.some((id) => !atoms.has(id) && !geometry.has(id))) return { reason: MEASUREMENT_REASONS.other }
  if (ordered.some((id) => geometry.get(id)?.geometry === 'normal')) return { reason: MEASUREMENT_REASONS.normal }
  const placed = instance === null ? undefined : document.scene?.instances.find((item) => item.id === instance)
  const entries: PlannedBasis[] = []
  for (const id of ordered) {
    const object = geometry.get(id)
    if (object === undefined) {
      if (placed === undefined) return { reason: MEASUREMENT_REASONS.noPlacement }
      if (!placed.positions.some((position) => position.atom === id)) return { reason: `Atom ${id} is not in the active placement.` }
      entries.push({ role: 'point', basis: { instance: placed.id, atom: id } })
    } else {
      const role = measurementRole(object.geometry)
      if (role === null) return { reason: MEASUREMENT_REASONS.normal }
      entries.push({ role, basis: { object: id } })
    }
  }
  const basis = BASIS_BY_KIND[kind](entries)
  return basis === null ? { reason: MEASUREMENT_REASONS[kind] } : { basis }
}

/** Why `kind` cannot be added from the selection, or null when it can. */
export function measurementAddReason(document: DocumentView, ordered: readonly string[], instance: string | null, kind: MeasurementKind): string | null {
  const plan = measurementBasisPlan(document, ordered, instance, kind)
  return 'reason' in plan ? plan.reason : null
}

/** One press of an add button: the document, revision and selection it was planned from. */
export interface MeasurementAddPress {
  documentId: string
  revision: number
  kind: MeasurementKind
  ids: readonly string[]
  instance: string | null
  basis: GeometryBasis[]
}

/** The press-time snapshot of one add, or null when the press would send nothing. */
export function measurementAddPress(document: DocumentView, ordered: readonly string[], instance: string | null, kind: MeasurementKind): MeasurementAddPress | null {
  const plan = measurementBasisPlan(document, ordered, instance, kind)
  if ('reason' in plan) return null
  return { documentId: document.id, revision: document.revision, kind, ids: [...ordered], instance, basis: plan.basis }
}

/**
 * The single add_measurement a press sends, built from the latest document (CONTRACT.md "Measurements (P37 S3a)"). A changed
 * revision, or a selection that no longer plans the same basis, sends nothing. The press sends no colour or label offset, so
 * the service applies its defaults; the service reports its own refusals, including the 3D rules.
 */
export function measurementAddCommands(latest: DocumentView, press: MeasurementAddPress): Command[] | null {
  if (latest.id !== press.documentId || latest.revision !== press.revision) return null
  const plan = measurementBasisPlan(latest, press.ids, press.instance, press.kind)
  if ('reason' in plan || JSON.stringify(plan.basis) !== JSON.stringify(press.basis)) return null
  return [{ op: 'add_measurement', measurement: press.kind, basis: plan.basis }]
}
