import type { PointerEvent } from 'react'
import { graphicUnderlay } from '@/editor/geometry'
import type { SymbolLayout } from '@/editor/scene-layout'
import { symbolHitRadius } from '@/editor/symbol-geometry'
import type { Position } from '@/lib/document-contract'
import type { SymbolMark } from '@/lib/document-contract/render-scene'

/**
 * A scene symbol's ink. It paints the marks of its `render.scene` layout only, with no local glyph geometry: each mark is in the theme
 * foreground when the symbol's colour is null, else in that colour. A transparent disc around `center` is the pointer target, so the
 * symbol can be selected before its layout arrives. When selected, a primary underlay of every mark sits beneath all of the marks.
 */
export function SceneSymbol({ id, layout, center, selected, unitsPerPixel, onPointerDown }: {
  id: string
  /** The symbol's marks and colour from the `render.scene` layout (moved by a drag preview), or null until the layout has it. */
  layout: SymbolLayout | null
  /** The symbol's position: the centre of its hit disc and of its marks. */
  center: Position
  selected: boolean
  unitsPerPixel: number
  onPointerDown?: (event: PointerEvent<SVGGElement>) => void
}) {
  return (
    <g data-scene-object={id} onPointerDown={onPointerDown} strokeLinecap="butt">
      <circle cx={center.x} cy={center.y} r={symbolHitRadius(unitsPerPixel)} fill="transparent" />
      {layout && selected && layout.marks.map((mark, index) => <SymbolMarkShape key={index} mark={mark} paint={{ kind: 'underlay', unitsPerPixel }} />)}
      {layout && layout.marks.map((mark, index) => <SymbolMarkShape key={index} mark={mark} paint={{ kind: 'ink', color: layout.color }} />)}
    </g>
  )
}

/** How a mark is painted: as the selection underlay, or as ink in the symbol's colour. */
type MarkPaint = { kind: 'underlay'; unitsPerPixel: number } | { kind: 'ink'; color: string | null }

/**
 * One mark. The underlay is the mark widened by the graphic halo, in the primary colour at 40%. The ink keeps the theme foreground
 * when the colour is null, so it follows the light and dark themes, else it is in that colour.
 */
function SymbolMarkShape({ mark, paint }: { mark: SymbolMark; paint: MarkPaint }) {
  const underlay = paint.kind === 'underlay'
  const unitsPerPixel = paint.kind === 'underlay' ? paint.unitsPerPixel : 0
  const color = paint.kind === 'ink' ? paint.color : null
  const strokePaint = underlay ? { className: 'stroke-primary/40' } : color === null ? { className: 'stroke-foreground' } : { stroke: color }
  const dotPaint = underlay ? { className: 'fill-primary/40' } : color === null ? { className: 'fill-foreground' } : { fill: color }
  switch (mark.shape) {
    case 'line':
      return <line x1={mark.x1} y1={mark.y1} x2={mark.x2} y2={mark.y2} strokeWidth={underlay ? graphicUnderlay(mark.width, unitsPerPixel) : mark.width} {...strokePaint} pointerEvents="none" />
    case 'circle':
      return <circle cx={mark.cx} cy={mark.cy} r={mark.r} fill="none" strokeWidth={underlay ? graphicUnderlay(mark.width, unitsPerPixel) : mark.width} {...strokePaint} pointerEvents="none" />
    case 'dot':
      return <circle cx={mark.cx} cy={mark.cy} r={underlay ? mark.r + graphicUnderlay(0, unitsPerPixel) / 2 : mark.r} stroke="none" {...dotPaint} pointerEvents="none" />
    default: {
      const unhandled: never = mark
      throw new Error(`Unhandled symbol mark ${JSON.stringify(unhandled)}`)
    }
  }
}
