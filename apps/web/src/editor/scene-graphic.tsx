import { Fragment, type PointerEvent } from 'react'
import { graphicUnderlay } from '@/editor/geometry'
import { graphicDashPaint } from '@/editor/scene-layout'
import type { GraphicMark } from '@/lib/document-contract'
import type { GraphicStyle } from '@/lib/document-contract/model'

/**
 * A scene graphic's ink: its marks stroked at `width` pt (an arrow head is also filled; an open head is stroked only), each with a
 * transparent hit stroke and, when selected, a selection underlay. A document graphic's marks come
 * from the `render.scene` layout; a preview's from `graphicMarks`. No marks paint only the group.
 * An explicit colour paints the strokes and heads inline, and a null colour keeps the theme foreground. A fill paints closed shapes
 * (rectangle, ellipse, polygon) and is not a pointer target, so hit-testing stays on the transparent stroke. A dash applies to every
 * stroke except the heads, which stay solid.
 */
export function SceneGraphic({ id, width: lineWidth, marks, selected, style, unitsPerPixel, onPointerDown }: {
  id: string
  width: number
  marks: readonly GraphicMark[]
  selected: boolean
  style?: GraphicStyle | null
  unitsPerPixel: number
  onPointerDown?: (event: PointerEvent<SVGGElement>) => void
}) {
  const hitWidth = Math.max(10 * unitsPerPixel, lineWidth)
  const underlay = graphicUnderlay(lineWidth, unitsPerPixel)
  const color = style?.color ?? null
  const fill = style?.fill ?? null
  const dash = style ? graphicDashPaint(style.dash, lineWidth) : null
  // An explicit colour is inline paint and drops the theme class for this graphic only; null keeps stroke-foreground.
  const stroke = color === null ? { className: 'stroke-foreground' } : { stroke: color }
  const headPaint = color === null ? { className: 'fill-foreground stroke-foreground' } : { fill: color, stroke: color }
  const dashed = dash === null ? {} : { strokeDasharray: dash.strokeDasharray, strokeLinecap: dash.strokeLinecap }
  return (
    <g data-scene-object={id} onPointerDown={onPointerDown} strokeLinecap="round" strokeLinejoin="round">
      {marks.map((mark, index) => {
        switch (mark.shape) {
          case 'cubic': {
            const [p0, c1, c2, p3] = mark.points
            const d = `M ${p0.x} ${p0.y} C ${c1.x} ${c1.y} ${c2.x} ${c2.y} ${p3.x} ${p3.y}`
            return (
              <Fragment key={`${index}:${mark.shape}`}>
                <path d={d} fill="none" stroke="transparent" strokeWidth={hitWidth} />
                {selected && <path d={d} fill="none" className="stroke-primary/40" strokeWidth={underlay} />}
                <path d={d} fill="none" {...stroke} {...dashed} strokeWidth={lineWidth} />
              </Fragment>
            )
          }
          case 'polygon': {
            const points = mark.points.map((point) => `${point.x},${point.y}`).join(' ')
            return (
              <Fragment key={`${index}:${mark.shape}`}>
                <polygon points={points} fill="none" stroke="transparent" strokeWidth={hitWidth} />
                {selected && <polygon points={points} fill="none" className="stroke-primary/40" strokeWidth={underlay} />}
                <polygon points={points} fill={fill ?? 'none'} {...stroke} {...dashed} pointerEvents="none" strokeWidth={lineWidth} />
              </Fragment>
            )
          }
          case 'rect': {
            const box = { x: mark.x, y: mark.y, width: mark.width, height: mark.height }
            return (
              <Fragment key={`${index}:${mark.shape}`}>
                <rect {...box} fill="none" stroke="transparent" strokeWidth={hitWidth} />
                {selected && <rect {...box} fill="none" className="stroke-primary/40" strokeWidth={underlay} />}
                <rect {...box} fill={fill ?? 'none'} {...stroke} {...dashed} pointerEvents="none" strokeWidth={lineWidth} />
              </Fragment>
            )
          }
          case 'ellipse': {
            const box = { cx: mark.cx, cy: mark.cy, rx: mark.rx, ry: mark.ry }
            return (
              <Fragment key={`${index}:${mark.shape}`}>
                <ellipse {...box} fill="none" stroke="transparent" strokeWidth={hitWidth} />
                {selected && <ellipse {...box} fill="none" className="stroke-primary/40" strokeWidth={underlay} />}
                <ellipse {...box} fill={fill ?? 'none'} {...stroke} {...dashed} pointerEvents="none" strokeWidth={lineWidth} />
              </Fragment>
            )
          }
          case 'line': {
            const ends = { x1: mark.x1, y1: mark.y1, x2: mark.x2, y2: mark.y2 }
            return (
              <Fragment key={`${index}:${mark.shape}`}>
                <line {...ends} stroke="transparent" strokeWidth={hitWidth} />
                {selected && <line {...ends} className="stroke-primary/40" strokeWidth={underlay} />}
                <line {...ends} {...stroke} {...dashed} strokeWidth={lineWidth} />
              </Fragment>
            )
          }
          case 'head': {
            const points = mark.points.map((point) => `${point.x},${point.y}`).join(' ')
            return (
              <Fragment key={`${index}:${mark.shape}`}>
                {selected && <polygon points={points} className="fill-primary/40 stroke-primary/40" strokeWidth={underlay} />}
                <polygon points={points} {...headPaint} strokeWidth={lineWidth} />
              </Fragment>
            )
          }
          case 'open_head': {
            const points = mark.points.map((point) => `${point.x},${point.y}`).join(' ')
            return (
              <Fragment key={`${index}:${mark.shape}`}>
                <polyline points={points} fill="none" stroke="transparent" strokeWidth={hitWidth} />
                {selected && <polyline points={points} fill="none" className="stroke-primary/40" strokeWidth={underlay} />}
                <polyline points={points} fill="none" {...stroke} strokeWidth={lineWidth} />
              </Fragment>
            )
          }
          default: {
            const unhandled: never = mark
            throw new Error(`Unhandled graphic mark ${JSON.stringify(unhandled)}`)
          }
        }
      })}
    </g>
  )
}
