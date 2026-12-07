import type { PointerEvent } from 'react'
import type { ImageObject } from '@/editor/image'

/** The entire laid-out rectangle is selectable, including transparent PNG pixels. Nothing but the group is drawn until the layout has the image. */
export function SceneImage({ object, box, selected, unitsPerPixel, onPointerDown }: {
  object: ImageObject
  /** The image's rectangle in pt from the `render.scene` layout (moved by a drag preview), or null. */
  box: { x: number; y: number; width: number; height: number } | null
  selected: boolean
  unitsPerPixel: number
  onPointerDown: (event: PointerEvent<SVGGElement>) => void
}) {
  return <g data-scene-object={object.id} data-scene-image={object.id} onPointerDown={onPointerDown}>
    {box && <>
      <image x={box.x} y={box.y} width={box.width} height={box.height} preserveAspectRatio="none"
        href={`data:image/png;base64,${object.data_base64}`} pointerEvents="none" role="img"
        aria-label={`Embedded PNG image ${object.id}, ${object.pixel_width} by ${object.pixel_height} pixels, ${object.size_pt.x} by ${object.size_pt.y} pt; no chemical interpretation`} />
      <rect data-image-hit={object.id} x={box.x} y={box.y} width={box.width} height={box.height} fill="transparent" pointerEvents="all" aria-hidden="true" />
      {selected && <rect data-image-selection={object.id} x={box.x} y={box.y} width={box.width} height={box.height} fill="none" className="stroke-primary" strokeWidth={2 * unitsPerPixel} pointerEvents="none" aria-hidden="true" />}
    </>}
  </g>
}
