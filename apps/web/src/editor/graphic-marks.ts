import type { GraphicObject } from '@/editor/graphic-points'
import { graphicLineWidth } from '@/editor/graphic-line-width'
import type { GraphicMark, Position } from '@/lib/document-contract'
import type { ArrowHead, ArrowStyle } from '@/lib/document-contract/model'

/** A head's length along its axis, in pt. */
const HEAD_LENGTH = 6
/** The half width of a full or half head, in pt. */
const HEAD_HALF_WIDTH = 3
/** How far the two shafts of an equilibrium arrow lie from its straight line, in pt. */
const EQUILIBRIUM_OFFSET = 1.5
/** How far the two shafts of a retrosynthetic arrow lie from its straight line, in pt. */
const RETRO_OFFSET = 2
/** How far the shafts of a retrosynthetic arrow stop short of its tip, in pt. */
const RETRO_GAP = 2.4
/** The half width of the open chevron of a retrosynthetic arrow, in pt. */
const RETRO_HEAD_HALF_WIDTH = 5
/** The style of an arrow without a stored one: a full head at its end. */
export const DEFAULT_ARROW_STYLE: ArrowStyle = { start: 'none', end: 'full', variant: 'single' }

/** A unit vector: the direction of a shaft or of a head's axis. */
interface Unit {
  ux: number
  uy: number
}

/**
 * The effective stroke width and the ink of a scene graphic, computed from its stored points alone. Hit strokes and
 * selection underlays are editor overlays and are not part of the ink. The ink never aliases the document's points.
 *
 * The arrow geometry follows crates/application/src/svg/scene.rs, so that a preview matches the laid-out drawing. A
 * head is 6 pt long and 3 pt half-wide and is not scaled by the line width. An arrow without a stored style has a full
 * head at its end; a zero-length arrow is its shaft alone. A spline's stored arrow puts its heads at P0 and P3, and a
 * spline without one has none. Other shapes ignore `arrow`.
 */
export function graphicMarks(object: GraphicObject, documentLineWidth: number): { width: number; marks: GraphicMark[] } {
  const lineWidth = graphicLineWidth(object, documentLineWidth)
  if (object.shape === 'spline') {
    const [p0, c1, c2, p3] = object.points
    const marks: GraphicMark[] = [{ shape: 'cubic', points: [copyPoint(p0), copyPoint(c1), copyPoint(c2), copyPoint(p3)] }]
    if (object.arrow) marks.push(...splineHeads(object.points, object.arrow))
    return { width: lineWidth, marks }
  }
  if (object.shape === 'polygon') {
    return { width: lineWidth, marks: [{ shape: 'polygon', points: object.points.map((point) => copyPoint(point)) }] }
  }
  const [a, b] = object.points
  if (object.shape === 'rectangle') {
    return {
      width: lineWidth,
      marks: [{ shape: 'rect', x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), width: Math.abs(a.x - b.x), height: Math.abs(a.y - b.y) }],
    }
  }
  if (object.shape === 'ellipse') {
    return {
      width: lineWidth,
      marks: [{ shape: 'ellipse', cx: (a.x + b.x) / 2, cy: (a.y + b.y) / 2, rx: Math.abs(a.x - b.x) / 2, ry: Math.abs(a.y - b.y) / 2 }],
    }
  }
  const direction = unitDirection(a, b)
  if (object.shape === 'arrow' && direction !== null) {
    return { width: lineWidth, marks: arrowMarks(a, b, direction, object.arrow ?? DEFAULT_ARROW_STYLE) }
  }
  return { width: lineWidth, marks: [lineMark(a, b)] }
}

/**
 * The ink of an arrow from `a` to `b`, whose unit direction is `direction`, in paint order. A single arrow paints its
 * shaft, its start head and its end head. Resonance is one shaft with a full head at each end. Equilibrium is two
 * shafts, one on each side of the line, each with an outward half head: the left one at `b`, the right one at `a`.
 * Retrosynthetic is two shafts that stop short of an open chevron at `b`.
 */
function arrowMarks(a: Position, b: Position, direction: Unit, style: ArrowStyle): GraphicMark[] {
  const backward: Unit = { ux: -direction.ux, uy: -direction.uy }
  switch (style.variant) {
    case 'single':
      return inkOf(lineMark(a, b), headMark(style.start, a, backward), headMark(style.end, b, direction))
    case 'resonance':
      return inkOf(lineMark(a, b), headMark('full', a, backward), headMark('full', b, direction))
    case 'equilibrium': {
      const leftA = offset(a, direction, EQUILIBRIUM_OFFSET)
      const leftB = offset(b, direction, EQUILIBRIUM_OFFSET)
      const rightA = offset(a, direction, -EQUILIBRIUM_OFFSET)
      const rightB = offset(b, direction, -EQUILIBRIUM_OFFSET)
      return inkOf(
        lineMark(leftA, leftB),
        headMark('half_left', leftB, direction),
        lineMark(rightA, rightB),
        headMark('half_left', rightA, backward),
      )
    }
    case 'retrosynthetic': {
      const shaftEnd: Position = { x: b.x - RETRO_GAP * direction.ux, y: b.y - RETRO_GAP * direction.uy }
      return [
        lineMark(offset(a, direction, RETRO_OFFSET), offset(shaftEnd, direction, RETRO_OFFSET)),
        lineMark(offset(a, direction, -RETRO_OFFSET), offset(shaftEnd, direction, -RETRO_OFFSET)),
        openChevron(b, direction, RETRO_HEAD_HALF_WIDTH),
      ]
    }
    default: {
      const unhandled: never = style.variant
      throw new Error(`Unhandled arrow variant ${JSON.stringify(unhandled)}`)
    }
  }
}

/**
 * The heads of a spline's stored arrow: the start head at P0 and the end head at P3. Each head points from the first of
 * its neighbours that differs from its end point: C1, C2, then the other end for P0; C2, C1, then P0 for P3.
 */
function splineHeads(points: [Position, Position, Position, Position], style: ArrowStyle): GraphicMark[] {
  const [p0, c1, c2, p3] = points
  const startDirection = unitDirection(c1, p0) ?? unitDirection(c2, p0) ?? unitDirection(p3, p0)
  const endDirection = unitDirection(c2, p3) ?? unitDirection(c1, p3) ?? unitDirection(p0, p3)
  return inkOf(headMark(style.start, p0, startDirection), headMark(style.end, p3, endDirection))
}

/**
 * The mark of one head at `tip`, where `direction` is the unit vector toward the tip. Null for `none`, and for a head
 * whose direction is zero-length.
 */
function headMark(head: ArrowHead, tip: Position, direction: Unit | null): GraphicMark | null {
  if (direction === null) return null
  switch (head) {
    case 'none':
      return null
    case 'full': {
      const { right, left } = headCorners(tip, direction, HEAD_HALF_WIDTH)
      return { shape: 'head', points: [copyPoint(tip), right, left] }
    }
    case 'half_left':
    case 'half_right': {
      const { right, left } = headCorners(tip, direction, HEAD_HALF_WIDTH)
      const side = head === 'half_left' ? left : right
      const axis: Position = { x: tip.x - direction.ux * HEAD_LENGTH, y: tip.y - direction.uy * HEAD_LENGTH }
      return { shape: 'head', points: [copyPoint(tip), side, axis] }
    }
    case 'open':
      return openChevron(tip, direction, HEAD_HALF_WIDTH)
    default: {
      const unhandled: never = head
      throw new Error(`Unhandled arrow head ${JSON.stringify(unhandled)}`)
    }
  }
}

/** An open chevron: its right corner, the tip and its left corner. It is stroked and never filled. */
function openChevron(tip: Position, direction: Unit, halfWidth: number): GraphicMark {
  const { right, left } = headCorners(tip, direction, halfWidth)
  return { shape: 'open_head', points: [right, copyPoint(tip), left] }
}

/** The two corners of a head: `halfWidth` pt either side of its axis and `HEAD_LENGTH` pt back from the tip. */
function headCorners(tip: Position, direction: Unit, halfWidth: number): { right: Position; left: Position } {
  const { ux, uy } = direction
  return {
    right: { x: tip.x - ux * HEAD_LENGTH - uy * halfWidth, y: tip.y - uy * HEAD_LENGTH + ux * halfWidth },
    left: { x: tip.x - ux * HEAD_LENGTH + uy * halfWidth, y: tip.y - uy * HEAD_LENGTH - ux * halfWidth },
  }
}

/** The unit vector from `from` toward `to`, or null when the points coincide: a zero-length direction has no head. */
function unitDirection(from: Position, to: Position): Unit | null {
  const length = Math.hypot(to.x - from.x, to.y - from.y)
  return length > 0 ? { ux: (to.x - from.x) / length, uy: (to.y - from.y) / length } : null
}

/** The point `distance` pt from `point` along the left normal (uy, -ux) of `direction`. */
function offset(point: Position, direction: Unit, distance: number): Position {
  return { x: point.x + distance * direction.uy, y: point.y - distance * direction.ux }
}

/** A shaft from `from` to `to`. */
function lineMark(from: Position, to: Position): GraphicMark {
  return { shape: 'line', x1: from.x, y1: from.y, x2: to.x, y2: to.y }
}

/** The marks that are drawn: a null entry (a `none` head, or a head without a direction) draws nothing. */
function inkOf(...marks: Array<GraphicMark | null>): GraphicMark[] {
  return marks.filter((mark): mark is GraphicMark => mark !== null)
}

/** Copies a stored point so that marks never alias the document's objects. */
function copyPoint(point: Position): Position {
  return { x: point.x, y: point.y }
}
