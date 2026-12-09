import type { PointerEvent } from 'react'
import { graphicUnderlay } from '@/editor/geometry'
import { orbitalHitStrokeWidth, orbitalTintColor, orbitalTranslate } from '@/editor/orbital-geometry'
import type { OrbitalLayout } from '@/editor/scene-layout'
import type { Position } from '@/lib/document-contract'
import type { OrbitalMark } from '@/lib/document-contract/render-scene'

/**
 * A scene orbital's ink and pointer target. It paints the path marks of its `render.scene` layout only, with no local geometry. The
 * group is moved by `delta` as an SVG transform, so a drag previews the last layout until the service answers. Each mark's transparent
 * fill and stroke form the pointer target, with the pointer tolerance on each side of its outline. When selected, a primary underlay of
 * every mark sits beneath all of the marks. Nothing renders but the group until the layout arrives.
 */
export function SceneOrbital({ id, layout, delta, selected, unitsPerPixel, onPointerDown }: {
  id: string
  /** The orbital's marks and colour from the `render.scene` layout, or null until the layout has it. */
  layout: OrbitalLayout | null
  /** The move delta of a move preview or a held move, or null when the orbital does not move. */
  delta: Position | null
  selected: boolean
  unitsPerPixel: number
  onPointerDown?: (event: PointerEvent<SVGGElement>) => void
}) {
  return (
    <g data-scene-object={id} onPointerDown={onPointerDown} strokeLinejoin="round" transform={orbitalTranslate(delta)}>
      {layout && layout.marks.map((mark, index) => <path key={index} d={mark.d} fill="transparent" stroke="transparent" strokeWidth={orbitalHitStrokeWidth(unitsPerPixel)} />)}
      {layout && selected && layout.marks.map((mark, index) => <path key={index} d={mark.d} fill="none" className="stroke-primary/40" strokeWidth={graphicUnderlay(mark.width, unitsPerPixel)} pointerEvents="none" />)}
      {layout && layout.marks.map((mark, index) => <OrbitalMarkInk key={index} mark={mark} color={layout.color} />)}
    </g>
  )
}

/**
 * One mark's ink: its stroke in the orbital's colour, or in the theme foreground when the colour is null (a class, so it follows the
 * light and dark themes). A solid part fills with that colour, a shaded part with `orbitalTintColor`, and an open part has no fill.
 */
function OrbitalMarkInk({ mark, color }: { mark: OrbitalMark; color: string | null }) {
  const strokePaint = color === null ? { className: 'stroke-foreground' } : { stroke: color }
  const solidPaint = color === null ? { className: 'stroke-foreground fill-foreground' } : { stroke: color, fill: color }
  switch (mark.fill) {
    case 'none':
      return <path d={mark.d} fill="none" strokeWidth={mark.width} {...strokePaint} pointerEvents="none" />
    case 'solid':
      return <path d={mark.d} {...solidPaint} strokeWidth={mark.width} pointerEvents="none" />
    case 'tint':
      return <path d={mark.d} style={{ fill: orbitalTintColor(color) }} strokeWidth={mark.width} {...strokePaint} pointerEvents="none" />
    default: {
      const unhandled: never = mark.fill
      throw new Error(`Unhandled orbital fill ${JSON.stringify(unhandled)}`)
    }
  }
}
