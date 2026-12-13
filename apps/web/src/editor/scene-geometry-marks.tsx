import type { GeometryLayout } from '@/editor/scene-layout'
import { GEOMETRY_STROKE_PT, type GeometryMark } from '@/lib/document-contract/render-scene'

/**
 * A geometry object's marks (P37 S2a2), painted from its `render.scene` layout only: lines and a closed outline,
 * GEOMETRY_STROKE_PT wide with round caps and joins and no fill, in the theme foreground when the colour is null,
 * else in that colour. It has no pointer target (selection and tools are S2b), so pointer events reach what lies below.
 */
export function SceneGeometryMarks({ id, layout }: { id: string; layout: GeometryLayout | null }) {
  const color = layout?.color ?? null
  const paint: MarkPaint = color === null ? { className: 'stroke-foreground' } : { stroke: color }
  return (
    <g data-scene-object={id} pointerEvents="none">
      {layout?.marks.map((mark, index) => <GeometryMarkShape key={index} mark={mark} paint={paint} />)}
    </g>
  )
}

/** How a mark is stroked: with the theme foreground class, or inline in the object's colour. */
type MarkPaint = { className: string } | { stroke: string }

/** One mark: a line or a closed outline that is stroked and never filled. */
function GeometryMarkShape({ mark, paint }: { mark: GeometryMark; paint: MarkPaint }) {
  switch (mark.shape) {
    case 'line':
      return <line x1={mark.x1} y1={mark.y1} x2={mark.x2} y2={mark.y2} fill="none" strokeWidth={GEOMETRY_STROKE_PT} strokeLinecap="round" strokeLinejoin="round" {...paint} pointerEvents="none" />
    case 'polygon':
      return <polygon points={mark.points.map((point) => `${point.x},${point.y}`).join(' ')} fill="none" strokeWidth={GEOMETRY_STROKE_PT} strokeLinecap="round" strokeLinejoin="round" {...paint} pointerEvents="none" />
    default: {
      const unhandled: never = mark
      throw new Error(`Unhandled geometry mark ${JSON.stringify(unhandled)}`)
    }
  }
}
