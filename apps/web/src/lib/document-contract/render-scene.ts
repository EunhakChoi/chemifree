import { GEOMETRY_KINDS, isImageCrop, isImageOrientation, MEASUREMENT_KINDS, type GeometryKind, type GraphicStyle, type ImageCrop, type ImageOrientation, type MeasurementKind, type Position } from '@/lib/document-contract/model'
import { distinct, hasNoLosses, isCount, isFiniteNumber, isRecord, isStrings, readPoint } from '@/lib/document-contract/guards'
import { isCaptionColor, isGraphicStyle } from '@/lib/document-contract/readers'

/** The model of `render.scene` (CONTRACT.md operation table, `render.scene`). */
export const SCENE_MODEL = 'chemifree-scene-12'

/** One piece of ink of a scene graphic, in pt (`GraphicMark`, crates/application/src/svg/scene.rs). */
export type GraphicMark =
  | { shape: 'line'; x1: number; y1: number; x2: number; y2: number }
  /** A filled head: the tip, then two corners. A half head is [tip, side corner, axis point]. */
  | { shape: 'head'; points: [Position, Position, Position] }
  /** An open head, stroked and not filled: [right corner, tip, left corner]. */
  | { shape: 'open_head'; points: [Position, Position, Position] }
  | { shape: 'rect'; x: number; y: number; width: number; height: number }
  | { shape: 'ellipse'; cx: number; cy: number; rx: number; ry: number }
  | { shape: 'polygon'; points: Position[] }
  | { shape: 'cubic'; points: [Position, Position, Position, Position] }

/** One primitive of a symbol, in pt (`SymbolMark`, crates/application/src/svg/symbol.rs). */
export type SymbolMark =
  | { shape: 'line'; x1: number; y1: number; x2: number; y2: number; width: number }
  | { shape: 'circle'; cx: number; cy: number; r: number; width: number }
  | { shape: 'dot'; cx: number; cy: number; r: number }

/** One closed part of an orbital (`OrbitalMark`, crates/application/src/svg/orbital.rs): absolute M, C and Z commands in pt. */
export type OrbitalMark = { shape: 'path'; d: string; fill: 'none' | 'solid' | 'tint'; width: number }

/** One mark of a geometry object (P37 S2a2): a line, or the closed outline of a plane. */
export type GeometryMark = Extract<GraphicMark, { shape: 'line' } | { shape: 'polygon' }>
/** The evaluation state a geometry entry's marks follow (`GeometryState::code`, crates/domain/src/scene/geometry.rs). */
export type GeometryState = 'ok' | 'coincident_points' | 'collinear_points' | 'needs_3d' | 'mixed_instances' | 'not_applicable' | 'basis_degenerate'
export const GEOMETRY_STATES: readonly GeometryState[] = ['ok', 'coincident_points', 'collinear_points', 'needs_3d', 'mixed_instances', 'not_applicable', 'basis_degenerate']
/** The stroke width of every geometry mark in pt (`GEOMETRY_STROKE_PT`, crates/application/src/svg/scene.rs); render.scene does not repeat it. */
export const GEOMETRY_STROKE_PT = 0.8
/** One dashed segment of a measurement connector (P37 S3b); each starts where the one before ends, so the connector draws as one polyline. */
export type MeasurementMark = Extract<GraphicMark, { shape: 'line' }>
/** Which value a measurement label shows (`MeasurementShown`, crates/application/src/svg/scene.rs): 3D, 2D marked ' (2D)', or 'n/a'. */
export type MeasurementShown = '3d' | '2d' | 'none'
export const MEASUREMENT_SHOWN: readonly MeasurementShown[] = ['3d', '2d', 'none']
/** The connector stroke width in pt (`MEASUREMENT_STROKE_PT`, crates/application/src/svg/scene.rs); render.scene does not repeat it. */
export const MEASUREMENT_STROKE_PT = 0.8
/** The connector dash and gap in pt (`MEASUREMENT_DASH`, crates/application/src/svg/writer.rs). */
export const MEASUREMENT_DASH = '3 2'
/** How far below its anchor a measurement label's baseline sits, in em of the label size (`centred_baseline`, crates/application/src/svg/caption.rs): (1.0 - 0.4) / 2. */
export const MEASUREMENT_BASELINE_EM = 0.3

/** One entry of the layout's paint list (`ObjectLayout`). The web paints graphics, images, symbols, orbitals, geometry objects and measurements from it. */
export type SceneObjectLayout =
  | { kind: 'instance'; id: string }
  | { kind: 'caption'; id: string }
  /** `style` is the stored graphic style; null draws the default, the theme foreground. */
  | { kind: 'graphic'; id: string; width: number; marks: GraphicMark[]; style: GraphicStyle | null }
  /** `crop` is null for the whole PNG; otherwise only the crop, in the PNG's pixels before orientation, fills the box. */
  | { kind: 'image'; id: string; x: number; y: number; width: number; height: number; orientation: ImageOrientation; crop: ImageCrop | null }
  /** `color` null draws the default, the theme foreground. */
  | { kind: 'symbol'; id: string; marks: SymbolMark[]; color: string | null }
  /** `color` null draws the default, the theme foreground. */
  | { kind: 'orbital'; id: string; marks: OrbitalMark[]; color: string | null }
  /** `state` is the 2D state of a point kind or a line, the 3D state of a plane or normal; `color` null draws the theme foreground. */
  | { kind: 'geometry'; id: string; geometry: GeometryKind; state: GeometryState; marks: GeometryMark[]; color: string | null }
  /** A measurement (P37 S3b): `anchor` is the label centre, `box` the reserved label box; `color` null draws the theme foreground. */
  | { kind: 'measurement'; id: string; measurement: MeasurementKind; shown: MeasurementShown; text: string; anchor: Position; box: { x: number; y: number; width: number; height: number }; marks: MeasurementMark[]; color: string | null }

/**
 * A unit on the page grid: one connected component of a root instance, or one outermost graphic, image,
 * symbol, orbital, geometry object, measurement, caption or group.
 */
export type PageUnit = { instance: string; atoms: string[] } | { object: string }

/** A rectangle in pt. */
export interface PageRect {
  x: number
  y: number
  width: number
  height: number
}

/** One page cell of `render.scene` `pages`; `index` is 0-based row-major. */
export interface PageCellLayout {
  index: number
  column: number
  row: number
  rect: PageRect
  printableRect: PageRect
  members: PageUnit[]
  crossing: PageUnit[]
}

/** `render.scene` `pages` (CONTRACT.md "Page operations (P40 S2)"). */
export interface ScenePages {
  cells: PageCellLayout[]
  offGrid: PageUnit[]
}

/** A checked `render.scene` reply. */
export interface RenderScene {
  model: string
  fontTable: string
  viewBox: { x: number; y: number; width: number; height: number }
  snapshot: { documentId: string; revision: number }
  objects: SceneObjectLayout[]
  notLaidOut: string[]
  /** The page grid, or null without a page setup. */
  pages: ScenePages | null
}

/**
 * Reads a `render.scene` reply for the document `documentId`. Returns null unless the reply is a
 * well-formed `chemifree-scene-12` layout of that document at the revision the reply names. Unknown
 * fields are ignored; an object kind or a mark shape that the model does not list refuses the whole
 * reply. `pages` must be null or a well-formed page grid, so a reply without `pages` is refused too.
 * The layout's `table` and `instances` are checked for their type only, because atoms, bonds and
 * labels stay in TypeScript geometry.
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
  const pages = result.pages === null ? null : readPages(result.pages)
  if (typeof fontTable !== 'string' || fontTable === '' || viewBox === null || snapshot === null ||
      objects === null || !isStrings(notLaidOut) || (result.pages !== null && pages === null)) {
    return null
  }
  return { model: SCENE_MODEL, fontTable, viewBox, snapshot, objects, notLaidOut, pages }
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
      // Every chemifree-scene-12 graphic carries `style`, null included, so an absent key is refused.
      const style = value.style === null ? null : isGraphicStyle(value.style) ? value.style : undefined
      if (!isPositiveNumber(width) || style === undefined) return null
      const marks = readList(value.marks, readMark)
      return marks === null ? null : { kind: 'graphic', id, width, marks, style }
    }
    case 'image': {
      const { x, y, width, height, orientation, crop } = value
      // Every chemifree-scene-12 image carries `crop`, null included, so an absent key is refused.
      if (!isFiniteNumber(x) || !isFiniteNumber(y) || !isPositiveNumber(width) || !isPositiveNumber(height) ||
          !isImageOrientation(orientation) || !(crop === null || isImageCrop(crop))) {
        return null
      }
      return {
        kind: 'image',
        id,
        x,
        y,
        width,
        height,
        orientation: { quarter_turns: orientation.quarter_turns, reflected: orientation.reflected },
        crop: crop === null ? null : { x: crop.x, y: crop.y, width: crop.width, height: crop.height },
      }
    }
    case 'symbol': {
      // Every chemifree-scene-12 symbol carries `color`, null included, so an absent key is refused.
      const color = value.color === null ? null : isCaptionColor(value.color) ? value.color : undefined
      const marks = readList(value.marks, readSymbolMark)
      return color === undefined || marks === null || marks.length === 0 ? null : { kind: 'symbol', id, marks, color }
    }
    case 'orbital': {
      // Every chemifree-scene-12 orbital carries `color`, null included, so an absent key is refused.
      const color = value.color === null ? null : isCaptionColor(value.color) ? value.color : undefined
      const marks = readList(value.marks, readOrbitalMark)
      return color === undefined || marks === null || marks.length === 0 ? null : { kind: 'orbital', id, marks, color }
    }
    case 'geometry': {
      // Every chemifree-scene-12 geometry entry carries `color`, null included, so an absent key is refused.
      const color = value.color === null ? null : isCaptionColor(value.color) ? value.color : undefined
      const geometry = GEOMETRY_KINDS.find((kind) => kind === value.geometry)
      const state = GEOMETRY_STATES.find((code) => code === value.state)
      const marks = readList(value.marks, readGeometryMark)
      return color === undefined || geometry === undefined || state === undefined || marks === null || marks.length === 0
        ? null
        : { kind: 'geometry', id, geometry, state, marks, color }
    }
    case 'measurement': {
      // Every chemifree-scene-12 measurement entry carries `color`, null included, so an absent key is refused.
      const color = value.color === null ? null : isCaptionColor(value.color) ? value.color : undefined
      const measurement = MEASUREMENT_KINDS.find((kind) => kind === value.measurement)
      const shown = MEASUREMENT_SHOWN.find((code) => code === value.shown)
      const { text } = value
      const anchor = readPoint(value.anchor)
      const box = readViewBox(value.box)
      const marks = readMeasurementMarks(value.marks)
      return color === undefined || measurement === undefined || shown === undefined || typeof text !== 'string' || text === '' ||
        anchor === null || box === null || marks === null
        ? null
        : { kind: 'measurement', id, measurement, shown, text, anchor, box, marks, color }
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
    case 'open_head': {
      const points = readList(value.points, readPoint)
      if (points === null || points.length !== 3) return null
      const [right, tip, left] = points
      return { shape: 'open_head', points: [right, tip, left] }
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

/** Reads one mark of a geometry entry: a line or a polygon. Any other shape returns null, which refuses the reply. */
function readGeometryMark(value: unknown): GeometryMark | null {
  const mark = readMark(value)
  return mark !== null && (mark.shape === 'line' || mark.shape === 'polygon') ? mark : null
}

/**
 * Reads a measurement connector: one to three line marks, each starting where the one before ends. Anything else
 * returns null, which refuses the reply.
 */
function readMeasurementMarks(value: unknown): MeasurementMark[] | null {
  const marks = readList(value, readMark)
  if (marks === null || marks.length < 1 || marks.length > 3 || !marks.every(isLineMark)) return null
  let previous: MeasurementMark | null = null
  for (const mark of marks) {
    if (previous !== null && (mark.x1 !== previous.x2 || mark.y1 !== previous.y2)) return null
    previous = mark
  }
  return marks
}

function isLineMark(mark: GraphicMark): mark is MeasurementMark {
  return mark.shape === 'line'
}

/** Reads one mark of a symbol. A shape that the model does not list returns null. */
function readSymbolMark(value: unknown): SymbolMark | null {
  if (!isRecord(value)) return null
  const { shape } = value
  switch (shape) {
    case 'line': {
      const { x1, y1, x2, y2, width } = value
      if (!isFiniteNumber(x1) || !isFiniteNumber(y1) || !isFiniteNumber(x2) || !isFiniteNumber(y2) || !isPositiveNumber(width)) {
        return null
      }
      return { shape: 'line', x1, y1, x2, y2, width }
    }
    case 'circle': {
      const { cx, cy, r, width } = value
      if (!isFiniteNumber(cx) || !isFiniteNumber(cy) || !isPositiveNumber(r) || !isPositiveNumber(width)) return null
      return { shape: 'circle', cx, cy, r, width }
    }
    case 'dot': {
      const { cx, cy, r } = value
      if (!isFiniteNumber(cx) || !isFiniteNumber(cy) || !isPositiveNumber(r)) return null
      return { shape: 'dot', cx, cy, r }
    }
    default:
      return null
  }
}

/** Reads one part of an orbital. A shape, fill or path that the model does not list returns null. */
function readOrbitalMark(value: unknown): OrbitalMark | null {
  if (!isRecord(value)) return null
  const { shape, d, fill, width } = value
  if (shape !== 'path' || !isPathFill(fill) || !isPositiveNumber(width) || typeof d !== 'string' || !isPathData(d)) return null
  return { shape: 'path', d, fill, width }
}

function isPathFill(value: unknown): value is OrbitalMark['fill'] {
  return value === 'none' || value === 'solid' || value === 'tint'
}

/** A number token of path data: an optional minus, digits and an optional fraction, as the drawing writes it. */
const PATH_NUMBER = /^-?\d+(\.\d+)?$/

/**
 * Whether `d` is path data of an orbital part: `M x y`, then one or more `C` segments of six numbers each, then `Z`.
 * The tokens are separated by single spaces, the command letters are only M, C and Z, and every number is absolute.
 */
function isPathData(d: string): boolean {
  const tokens = d.split(' ')
  const moveTokens = tokens.slice(1, 3)
  // The tokens between `M x y` and `Z` come in segments of seven: `C` and six numbers.
  const segmentTokens = tokens.slice(3, -1)
  return tokens[0] === 'M' && tokens[tokens.length - 1] === 'Z' && moveTokens.every((token) => PATH_NUMBER.test(token)) &&
    segmentTokens.length > 0 && segmentTokens.length % 7 === 0 &&
    segmentTokens.every((token, index) => (index % 7 === 0 ? token === 'C' : PATH_NUMBER.test(token)))
}

/**
 * Reads the page grid of a reply whose `pages` is not null. Null unless it has the shape of CONTRACT.md
 * "Page operations (P40 S2)".
 */
function readPages(value: unknown): ScenePages | null {
  if (!isRecord(value)) return null
  const cells = readList(value.cells, readCell)
  const offGrid = readList(value.off_grid, readUnit)
  if (cells === null || offGrid === null || !cells.every((cell, position) => cell.index === position)) return null
  return { cells, offGrid }
}

function readCell(value: unknown): PageCellLayout | null {
  if (!isRecord(value)) return null
  const { index, column, row } = value
  const rect = readRect(value.rect_pt)
  const printableRect = readRect(value.printable_rect_pt)
  const members = readList(value.members, readUnit)
  const crossing = readList(value.crossing, readUnit)
  if (!isCount(index) || !isCount(column) || !isCount(row) || rect === null || printableRect === null ||
      members === null || crossing === null) {
    return null
  }
  return { index, column, row, rect, printableRect, members, crossing }
}

function readRect(value: unknown): PageRect | null {
  if (!isRecord(value)) return null
  const { x, y, width, height } = value
  if (!isFiniteNumber(x) || !isFiniteNumber(y) || !isPositiveNumber(width) || !isPositiveNumber(height)) return null
  return { x, y, width, height }
}

/** `{ object }` or `{ instance, atoms }` (atoms non-empty and distinct); a unit with both or neither is refused. */
function readUnit(value: unknown): PageUnit | null {
  if (!isRecord(value)) return null
  const { instance, atoms, object } = value
  if (typeof object === 'string' && object !== '' && instance === undefined && atoms === undefined) return { object }
  if (typeof instance === 'string' && instance !== '' && object === undefined &&
      isStrings(atoms) && atoms.length > 0 && distinct(atoms)) {
    return { instance, atoms: [...atoms] }
  }
  return null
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

function isPositiveNumber(value: unknown): value is number {
  return isFiniteNumber(value) && value > 0
}

function isNonNegativeNumber(value: unknown): value is number {
  return isFiniteNumber(value) && value >= 0
}
