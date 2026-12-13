import type { PointerEvent } from 'react'
import { graphicUnderlay } from '@/editor/geometry'
import { geometryHitWidth } from '@/editor/geometry-marks'
import type { GeometryLayout } from '@/editor/scene-layout'
import { GEOMETRY_STROKE_PT, type GeometryMark } from '@/lib/document-contract/render-scene'

/**
 * A geometry object's marks (P37 S2a2), painted from its `render.scene` layout only, GEOMETRY_STROKE_PT wide with round caps and
 * joins and no fill, in the theme foreground when the colour is null, else in that colour. The ink group has no pointer target.
 * Its pointer target (P37 S2b) is a sibling group painted beneath it: a transparent hit stroke per mark, 5 CSS px on each side,
 * and, when selected, a primary underlay. The marks are never translated: during an atom drag preview they stay where the last
 * layout put them until the edit lands, because a geometry object owns no points and its marks derive from its bases.
 */
export function SceneGeometryMarks({ id, layout, selected = false, unitsPerPixel = 1, onPointerDown }: {
  id: string
  layout: GeometryLayout | null
  selected?: boolean
  unitsPerPixel?: number
  onPointerDown?: (event: PointerEvent<SVGGElement>) => void
}) {
  const color = layout?.color ?? null
  const paint: MarkPaint = color === null ? { className: 'stroke-foreground' } : { stroke: color }
  const hitWidth = geometryHitWidth(unitsPerPixel)
  const underlay = graphicUnderlay(GEOMETRY_STROKE_PT, unitsPerPixel)
  return (
    <>
      {layout && layout.marks.length > 0 && (
        <g data-geometry-hit={id} onPointerDown={onPointerDown} strokeLinecap="round" strokeLinejoin="round">
          {layout.marks.map((mark, index) => <GeometryMarkOutline key={`hit-${index}`} mark={mark} stroke="transparent" strokeWidth={hitWidth} />)}
          {selected && layout.marks.map((mark, index) => <GeometryMarkOutline key={`underlay-${index}`} mark={mark} className="stroke-primary/40" strokeWidth={underlay} pointerEvents="none" />)}
        </g>
      )}
      <g data-scene-object={id} pointerEvents="none">
        {layout?.marks.map((mark, index) => <GeometryMarkShape key={index} mark={mark} paint={paint} />)}
      </g>
    </>
  )
}

/** A mark's line or closed outline with the given stroke paint and no fill: a transparent hit stroke or the selection underlay. */
function GeometryMarkOutline({ mark, ...paint }: { mark: GeometryMark; stroke?: string; className?: string; strokeWidth: number; pointerEvents?: 'none' }) {
  switch (mark.shape) {
    case 'line':
      return <line x1={mark.x1} y1={mark.y1} x2={mark.x2} y2={mark.y2} fill="none" {...paint} />
    case 'polygon':
      return <polygon points={mark.points.map((point) => `${point.x},${point.y}`).join(' ')} fill="none" {...paint} />
    default: {
      const unhandled: never = mark
      throw new Error(`Unhandled geometry mark ${JSON.stringify(unhandled)}`)
    }
  }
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
