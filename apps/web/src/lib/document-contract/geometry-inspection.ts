import { GEOMETRY_KINDS, MEASUREMENT_KINDS, type DocumentView, type GeometryKind, type MeasurementKind } from '@/lib/document-contract/model'
import { GEOMETRY_STATES, type GeometryState } from '@/lib/document-contract/render-scene'
import { isFiniteNumber, isRecord } from '@/lib/document-contract/guards'

/** The model of `document.geometry_inspect` replies (CONTRACT.md, Evaluation and Inspection). */
export const GEOMETRY_MODEL = 'chemifree-geometry-2'

/** A point in pt (2D, no `z`) or in angstrom (3D, `z` present). */
export interface GeometryPoint {
  x: number
  y: number
  z?: number
}

/** A point (centroid, point_at_*), a ray (line, normal) or a plane, as the object's kind defines it. */
export type GeometryValue = GeometryPoint | { origin: GeometryPoint; direction: GeometryPoint } | { origin: GeometryPoint; normal: GeometryPoint }

/** One space's state. The reply reports a value only for state `ok`, so `value` is null for every other state. */
export interface GeometrySpace {
  state: GeometryState
  value: GeometryValue | null
}

export interface GeometryInspectionItem {
  id: string
  geometry: GeometryKind
  d2: GeometrySpace
  d3: GeometrySpace
}

/**
 * A `document.geometry_inspect` reply as this reader returns it. Its `measurements` (P37 S3a) are read by
 * readMeasurementInspectionItems.
 */
export interface GeometryInspection {
  model: typeof GEOMETRY_MODEL
  /** The snapshot the values were evaluated against. */
  snapshot: DocumentView
  /** In the reply's order, which is drawing order. */
  objects: GeometryInspectionItem[]
  /** In the reply's order, which is drawing order. */
  measurements: MeasurementInspectionItem[]
}

/**
 * Reads the `objects` of a geometry inspection reply against that reply's own snapshot. Returns null when any
 * item does not fit the contract or a repeated id appears, so the caller refuses the whole reply. Unknown fields
 * are ignored; every item returned is a new object holding only the known keys.
 */
export function readGeometryInspectionItems(objects: unknown, snapshot: DocumentView): GeometryInspectionItem[] | null {
  if (!Array.isArray(objects)) return null
  const ids = new Set<string>()
  const items: GeometryInspectionItem[] = []
  for (const value of objects) {
    const item = readItem(value, snapshot)
    if (item === null || ids.has(item.id)) return null
    ids.add(item.id)
    items.push(item)
  }
  return items
}

/** One item, which must name a geometry object of the snapshot with the same kind. */
function readItem(value: unknown, snapshot: DocumentView): GeometryInspectionItem | null {
  if (!isRecord(value)) return null
  const { id, geometry, d2, d3 } = value
  if (typeof id !== 'string') return null
  const kind = GEOMETRY_KINDS.find((known) => known === geometry)
  const shown = snapshot.scene?.objects?.find((object) => object.id === id)
  if (kind === undefined || shown?.kind !== 'geometry' || shown.geometry !== kind) return null
  const twoD = readSpace(d2, kind, false)
  const threeD = readSpace(d3, kind, true)
  if (twoD === null || threeD === null) return null
  // Plane and normal are 3D only, so their 2D state is not_applicable.
  if ((kind === 'plane' || kind === 'normal') && twoD.state !== 'not_applicable') return null
  return { id, geometry: kind, d2: twoD, d3: threeD }
}

/** One space. State `ok` needs a value of the kind's shape; every other state must leave the value key out. */
function readSpace(value: unknown, kind: GeometryKind, three: boolean): GeometrySpace | null {
  if (!isRecord(value)) return null
  const { state: code, value: shape } = value
  const state = GEOMETRY_STATES.find((known) => known === code)
  if (state === undefined) return null
  if (state !== 'ok') return shape === undefined ? { state, value: null } : null
  const reported = readShape(shape, kind, three)
  return reported === null ? null : { state, value: reported }
}

/** The value in the shape its kind defines (CONTRACT.md, Inspection), or null when it does not fit. */
function readShape(value: unknown, kind: GeometryKind, three: boolean): GeometryValue | null {
  switch (kind) {
    case 'centroid':
    case 'point_at_distance':
    case 'point_at_fraction':
      return readGeometryPoint(value, three)
    case 'line':
    case 'normal': {
      if (!isRecord(value)) return null
      const origin = readGeometryPoint(value.origin, three)
      const direction = readGeometryPoint(value.direction, three)
      return origin === null || direction === null ? null : { origin, direction }
    }
    case 'plane': {
      if (!isRecord(value)) return null
      const origin = readGeometryPoint(value.origin, three)
      const normal = readGeometryPoint(value.normal, three)
      return origin === null || normal === null ? null : { origin, normal }
    }
    default: {
      // Unreachable: the kind was matched against GEOMETRY_KINDS. A new kind must be handled here.
      const unhandled: never = kind
      throw new Error(`Unknown geometry kind: ${JSON.stringify(unhandled)}`)
    }
  }
}

/** A finite point. A 2D point carries no `z`; a 3D point needs a finite `z`. */
function readGeometryPoint(value: unknown, three: boolean): GeometryPoint | null {
  if (!isRecord(value)) return null
  const { x, y, z } = value
  if (!isFiniteNumber(x) || !isFiniteNumber(y)) return null
  if (!three) return z === undefined ? { x, y } : null
  return isFiniteNumber(z) ? { x, y, z } : null
}

/** A measurement's unit (CONTRACT.md, Measurements): angstrom for a distance, degree for an angle or a dihedral. */
export type MeasurementUnit = 'angstrom' | 'degree'

/** One space of a measurement. The reply reports a value only for state `ok`, so `value` is null for every other state. */
export interface MeasurementSpace {
  state: GeometryState
  value: number | null
  unit: MeasurementUnit
}

export interface MeasurementInspectionItem {
  id: string
  measurement: MeasurementKind
  d2: MeasurementSpace
  d3: MeasurementSpace
}

/** The unit in which a measurement kind reports its values (CONTRACT.md, Measurements). */
export function measurementUnit(kind: MeasurementKind): MeasurementUnit {
  switch (kind) {
    case 'distance':
      return 'angstrom'
    case 'angle':
    case 'dihedral':
      return 'degree'
    default: {
      // Unreachable: the kind was matched against MEASUREMENT_KINDS. A new kind must be handled here.
      const unhandled: never = kind
      throw new Error(`Unknown measurement kind: ${JSON.stringify(unhandled)}`)
    }
  }
}

/**
 * Reads the `measurements` of a geometry inspection reply against that reply's own snapshot. Returns null when any
 * item does not fit the contract or a repeated id appears, so the caller refuses the whole reply. Unknown fields
 * are ignored; every item returned is a new object holding only the known keys.
 */
export function readMeasurementInspectionItems(measurements: unknown, snapshot: DocumentView): MeasurementInspectionItem[] | null {
  if (!Array.isArray(measurements)) return null
  const ids = new Set<string>()
  const items: MeasurementInspectionItem[] = []
  for (const value of measurements) {
    const item = readMeasurementItem(value, snapshot)
    if (item === null || ids.has(item.id)) return null
    ids.add(item.id)
    items.push(item)
  }
  return items
}

/** One item, which must name a measurement object of the snapshot with the same kind. */
function readMeasurementItem(value: unknown, snapshot: DocumentView): MeasurementInspectionItem | null {
  if (!isRecord(value)) return null
  const { id, kind, measurement, d2, d3 } = value
  if (typeof id !== 'string' || kind !== 'measurement') return null
  const known = MEASUREMENT_KINDS.find((candidate) => candidate === measurement)
  const shown = snapshot.scene?.objects?.find((object) => object.id === id)
  if (known === undefined || shown?.kind !== 'measurement' || shown.measurement !== known) return null
  const twoD = readMeasurementSpace(d2, measurementUnit(known))
  const threeD = readMeasurementSpace(d3, measurementUnit(known))
  if (twoD === null || threeD === null) return null
  return { id, measurement: known, d2: twoD, d3: threeD }
}

/** One space. State `ok` needs a finite value; every other state must leave the value key out. The unit is always required. */
function readMeasurementSpace(value: unknown, unit: MeasurementUnit): MeasurementSpace | null {
  if (!isRecord(value)) return null
  const { state: code, value: reported, unit: reportedUnit } = value
  const state = GEOMETRY_STATES.find((known) => known === code)
  if (state === undefined || reportedUnit !== unit) return null
  if (state !== 'ok') return reported === undefined ? { state, value: null, unit } : null
  return isFiniteNumber(reported) ? { state, value: reported, unit } : null
}
