import type { PointerEvent } from 'react'
import type { ImageObject } from '@/editor/image'
import { imageCropPaint, imagePaint, type ImageLayout } from '@/editor/scene-layout'

/** The entire laid-out rectangle is selectable, including transparent PNG pixels. Nothing but the group is drawn until the layout has the image. */
export function SceneImage({ object, box, selected, unitsPerPixel, onPointerDown }: {
  object: ImageObject
  /** The image's displayed box and orientation from the `render.scene` layout (moved by a drag preview), or null. */
  box: ImageLayout | null
  selected: boolean
  unitsPerPixel: number
  onPointerDown: (event: PointerEvent<SVGGElement>) => void
}) {
  const paint = box ? imagePaint(box) : null
  const crop = box ? imageCropPaint(box, object.pixel_width, object.pixel_height) : null
  const transform = paint?.matrix ? `matrix(${paint.matrix.join(' ')})` : undefined
  const pngUrl = `data:image/png;base64,${object.data_base64}`
  const label = `Embedded PNG image ${object.id}, ${object.pixel_width} by ${object.pixel_height} pixels, ${object.size_pt.x} by ${object.size_pt.y} pt; no chemical interpretation`
  return <g data-scene-object={object.id} data-scene-image={object.id} onPointerDown={onPointerDown}>
    {box && paint && <>
      {crop === null
        ? <image x={paint.x} y={paint.y} width={paint.width} height={paint.height} transform={transform}
          preserveAspectRatio="none" href={pngUrl} pointerEvents="none" role="img" aria-label={label} />
        : <g transform={transform} pointerEvents="none">
          <svg x={paint.x} y={paint.y} width={paint.width} height={paint.height} viewBox={crop.viewBox}
            preserveAspectRatio="none" overflow="hidden">
            <image x={0} y={0} width={crop.pixelWidth} height={crop.pixelHeight} preserveAspectRatio="none"
              href={pngUrl} pointerEvents="none" role="img" aria-label={label} />
          </svg>
        </g>}
      <rect data-image-hit={object.id} x={box.x} y={box.y} width={box.width} height={box.height} fill="transparent" pointerEvents="all" aria-hidden="true" />
      {selected && <rect data-image-selection={object.id} x={box.x} y={box.y} width={box.width} height={box.height} fill="none" className="stroke-primary" strokeWidth={2 * unitsPerPixel} pointerEvents="none" aria-hidden="true" />}
    </>}
  </g>
}
