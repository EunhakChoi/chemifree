import type { Position } from '@/lib/document-contract/model'
import { distinct, isCount, isFiniteNumber, isRecord } from '@/lib/document-contract/guards'

/** The model of `render.scene` (CONTRACT.md operation table, `render.scene`). */
export const SCENE_MODEL = 'chemifree-scene-1'

/** One piece of ink of a scene graphic, in pt (`GraphicMark`, crates/application/src/svg/scene.rs). */
export type GraphicMark =
  | { shape: 'line'; x1: number; y1: number; x2: number; y2: number }
  | { shape: 'head'; points: [Position, Position, Position] }
  | { shape: 'rect'; x: number; y: number; width: number; height: number }
  | { shape: 'ellipse'; cx: number; cy: number; rx: number; ry: number }
  | { shape: 'polygon'; points: Position[] }
  | { shape: 'cubic'; points: [Position, Position, Position, Position] }

/** One entry of the layout's paint list (`ObjectLayout`). The web paints only graphics and images from it. */
export type SceneObjectLayout =
  | { kind: 'instance'; id: string }
  | { kind: 'caption'; id: string }
  | { kind: 'graphic'; id: string; width: number; marks: GraphicMark[] }
  | { kind: 'image'; id: string; x: number; y: number; width: number; height: number }

/** A checked `render.scene` reply. */
export interface RenderScene {
  model: string
  fontTable: string
  viewBox: { x: number; y: number; width: number; height: number }
  snapshot: { documentId: string; revision: number }
  objects: SceneObjectLayout[]
  notLaidOut: string[]
}

/**
 * Reads a `render.scene` reply for the document `documentId`. Returns null unless the reply is a
 * well-formed `chemifree-scene-1` layout of that document at the revision the reply names. Unknown
 * fields are ignored; an object kind or a mark shape that the model does not list refuses the whole
 * reply. The layout's `table` and `instances` are checked for their type only, because atoms, bonds
 * and labels stay in TypeScript geometry.
 */
export function readRenderScene(value: unknown, documentId: string): RenderScene | null {
  if (!isRecord(value) || value.outcome !== 'ok' || value.model_id !== SCENE_MODEL) return null
  const revision = value.document_revision
  const result = value.result
  if (!isCount(revision) || !hasNoLosses(value.loss_report) || !isRecord(result) || result.model !== SCENE_MODEL) {
    return null
  }
  const fontTable = result.font_table
  const viewBox = readViewBox(result.view_box)
  const snapshot = readSnapshot(result.snapshot, documentId, revision)
  const objects = readLayout(result.layout)
  const notLaidOut = result.not_laid_out
  if (typeof fontTable !== 'string' || fontTable === '' || viewBox === null || snapshot === null ||
      objects === null || !isStrings(notLaidOut)) {
    return null
  }
  return { model: SCENE_MODEL, fontTable, viewBox, snapshot, objects, notLaidOut }
}

/** `render.scene` reports no losses; a reply that carries any is not a layout. */
function hasNoLosses(value: unknown): boolean {
  return value === undefined || (Array.isArray(value) && value.length === 0)
}

function readViewBox(value: unknown): RenderScene['viewBox'] | null {
  if (!isRecord(value)) return null
  const { x, y, width, height } = value
  if (!isFiniteNumber(x) || !isFiniteNumber(y) || !isNonNegativeNumber(width) || !isNonNegativeNumber(height)) return null
  return { x, y, width, height }
}

/** The snapshot must name the document that was asked for and the revision that the reply carries. */
function readSnapshot(value: unknown, documentId: string, revision: number): RenderScene['snapshot'] | null {
  if (!isRecord(value) || value.document_id !== documentId || value.revision !== revision) return null
  return { documentId, revision }
}

function readLayout(value: unknown): SceneObjectLayout[] | null {
  if (!isRecord(value) || typeof value.table !== 'string' || !Array.isArray(value.instances)) return null
  const objects = readList(value.objects, readObject)
  return objects !== null && distinct(objects.map((object) => object.id)) ? objects : null
}

/** Reads one entry of the paint list. A kind that the model does not list returns null. */
function readObject(value: unknown): SceneObjectLayout | null {
  if (!isRecord(value)) return null
  const { kind, id } = value
  if (typeof id !== 'string' || id === '') return null
  switch (kind) {
    case 'instance':
      return { kind: 'instance', id }
    case 'caption':
      return { kind: 'caption', id }
    case 'graphic': {
      const { width } = value
      if (!isPositiveNumber(width)) return null
      const marks = readList(value.marks, readMark)
      return marks === null ? null : { kind: 'graphic', id, width, marks }
    }
    case 'image': {
      const { x, y, width, height } = value
      if (!isFiniteNumber(x) || !isFiniteNumber(y) || !isPositiveNumber(width) || !isPositiveNumber(height)) return null
      return { kind: 'image', id, x, y, width, height }
    }
    default:
      return null
  }
}

/** Reads one mark of a graphic. A shape that the model does not list returns null. */
function readMark(value: unknown): GraphicMark | null {
  if (!isRecord(value)) return null
  const { shape } = value
  switch (shape) {
    case 'line': {
      const { x1, y1, x2, y2 } = value
      if (!isFiniteNumber(x1) || !isFiniteNumber(y1) || !isFiniteNumber(x2) || !isFiniteNumber(y2)) return null
      return { shape: 'line', x1, y1, x2, y2 }
    }
    case 'head': {
      const points = readList(value.points, readPoint)
      if (points === null || points.length !== 3) return null
      const [tip, left, right] = points
      return { shape: 'head', points: [tip, left, right] }
    }
    case 'rect': {
      const { x, y, width, height } = value
      if (!isFiniteNumber(x) || !isFiniteNumber(y) || !isNonNegativeNumber(width) || !isNonNegativeNumber(height)) {
        return null
      }
      return { shape: 'rect', x, y, width, height }
    }
    case 'ellipse': {
      const { cx, cy, rx, ry } = value
      if (!isFiniteNumber(cx) || !isFiniteNumber(cy) || !isNonNegativeNumber(rx) || !isNonNegativeNumber(ry)) return null
      return { shape: 'ellipse', cx, cy, rx, ry }
    }
    case 'polygon': {
      const points = readList(value.points, readPoint)
      if (points === null || points.length < 3) return null
      return { shape: 'polygon', points }
    }
    case 'cubic': {
      const points = readList(value.points, readPoint)
      if (points === null || points.length !== 4) return null
      const [start, control1, control2, end] = points
      return { shape: 'cubic', points: [start, control1, control2, end] }
    }
    default:
      return null
  }
}

/** A finite point, copied as a new `{ x, y }` so that no field beyond these two is kept. */
function readPoint(value: unknown): Position | null {
  if (!isRecord(value)) return null
  const { x, y } = value
  return isFiniteNumber(x) && isFiniteNumber(y) ? { x, y } : null
}

/** Reads every item of a list with `readItem`. Null when the value is not a list or one item does not read. */
function readList<T>(value: unknown, readItem: (item: unknown) => T | null): T[] | null {
  if (!Array.isArray(value)) return null
  const items: T[] = []
  for (const item of value) {
    const parsed = readItem(item)
    if (parsed === null) return null
    items.push(parsed)
  }
  return items
}

const isPositiveNumber = (value: unknown): value is number => isFiniteNumber(value) && value > 0
const isNonNegativeNumber = (value: unknown): value is number => isFiniteNumber(value) && value >= 0

function isStrings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item) => typeof item === 'string')
}
