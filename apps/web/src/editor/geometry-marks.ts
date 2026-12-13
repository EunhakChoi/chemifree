import { segmentTouchesBox, type EdgeBox } from '@/editor/geometry'
import type { Position } from '@/lib/document-contract'
import { GEOMETRY_STROKE_PT, type GeometryMark } from '@/lib/document-contract/render-scene'

/** Every line end and outline vertex of the marks, for the fit box (the view box margin covers half the 0.8 pt stroke). */
export function geometryMarkPoints(marks: readonly GeometryMark[]): Position[] {
  return marks.flatMap((mark) => (mark.shape === 'line' ? [{ x: mark.x1, y: mark.y1 }, { x: mark.x2, y: mark.y2 }] : mark.points.map((point) => ({ x: point.x, y: point.y }))))
}

/** The transparent hit stroke width: 5 CSS px on each side at any scale, never thinner than the ink (as graphics, scene-graphic.tsx). */
export function geometryHitWidth(unitsPerPixel: number): number {
  return Math.max(10 * unitsPerPixel, GEOMETRY_STROKE_PT)
}

/** Whether any mark stroke (a line, or an edge of a closed outline) touches the box, edges inclusive; stroke width is ignored and an outline's interior is not a mark. */
export function geometryMarksTouchBox(marks: readonly GeometryMark[], box: EdgeBox): boolean {
  return marks.some((mark) => markEdges(mark).some(([a, b]) => segmentTouchesBox(a, b, box)))
}

/** The strokes of one mark: its line, or the closed edges of its outline; a one-point outline is a degenerate edge. */
function markEdges(mark: GeometryMark): [Position, Position][] {
  if (mark.shape === 'line') return [[{ x: mark.x1, y: mark.y1 }, { x: mark.x2, y: mark.y2 }]]
  const { points } = mark
  return points.map((point, index): [Position, Position] => [point, points[(index + 1) % points.length]])
}
