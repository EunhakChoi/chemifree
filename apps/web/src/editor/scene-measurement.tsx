import type { PointerEvent } from 'react'
import { labelFontProps } from '@/editor/caption-style'
import { graphicUnderlay } from '@/editor/geometry'
import { geometryHitWidth } from '@/editor/geometry-marks'
import { measurementConnectorPoints, type MeasurementLayout } from '@/editor/scene-layout'
import type { DocumentSettings } from '@/lib/document-contract'
import { MEASUREMENT_BASELINE_EM, MEASUREMENT_DASH, MEASUREMENT_STROKE_PT } from '@/lib/document-contract/render-scene'
import { cn } from '@/lib/utils'

/**
 * A measurement (P37 S3b), painted from its `render.scene` layout only. The connector is one dashed polyline
 * (MEASUREMENT_DASH, MEASUREMENT_STROKE_PT wide, butt caps, round joins, no fill). The label is the layout's text centred on
 * its anchor, with its baseline MEASUREMENT_BASELINE_EM of the label size below it, in the document label font and size,
 * upright and in the normal weight. Both take the theme foreground when the colour is null, else that colour. Its pointer
 * target (P37 S3c) is a sibling group painted beneath it: a transparent hit stroke along the connector, 5 CSS px on each side,
 * a transparent rect over the label box, and, when selected, a primary underlay of both. It is never moved and its label is
 * not draggable. Without a layout (no computable 2D point, or no answer yet) it paints nothing.
 */
export function SceneMeasurement({ id, layout, settings, selected = false, unitsPerPixel = 1, onPointerDown }: {
  id: string
  layout: MeasurementLayout | null
  settings: Pick<DocumentSettings, 'label_font' | 'label_size_pt'>
  selected?: boolean
  unitsPerPixel?: number
  onPointerDown?: (event: PointerEvent<SVGGElement>) => void
}) {
  if (layout === null) {
    return <g data-scene-object={id} pointerEvents="none" />
  }
  const color = layout.color
  const labelFont = labelFontProps(settings.label_font)
  const connector = measurementConnectorPoints(layout.marks).map((point) => `${point.x},${point.y}`).join(' ')
  const box = { x: layout.box.x, y: layout.box.y, width: layout.box.width, height: layout.box.height }
  const underlayProps = { fill: 'none', className: 'stroke-primary/40', strokeWidth: graphicUnderlay(MEASUREMENT_STROKE_PT, unitsPerPixel), pointerEvents: 'none' } as const
  return (
    <>
      <g data-measurement-hit={id} onPointerDown={onPointerDown} strokeLinecap="round" strokeLinejoin="round">
        <polyline points={connector} fill="none" stroke="transparent" strokeWidth={geometryHitWidth(unitsPerPixel)} />
        <rect data-measurement-label-hit={id} {...box} fill="transparent" stroke="none" />
        {selected && (
          <>
            <polyline points={connector} {...underlayProps} />
            <rect {...box} {...underlayProps} />
          </>
        )}
      </g>
      <g data-scene-object={id} data-measurement-shown={layout.shown} pointerEvents="none">
        <polyline data-measurement-connector={id} points={connector}
          fill="none" strokeWidth={MEASUREMENT_STROKE_PT} strokeDasharray={MEASUREMENT_DASH} strokeLinecap="butt" strokeLinejoin="round"
          {...(color === null ? { className: 'stroke-foreground' } : { stroke: color })} />
        <text data-measurement-text={id} x={layout.anchor.x} y={layout.anchor.y + MEASUREMENT_BASELINE_EM * settings.label_size_pt}
          textAnchor="middle" xmlSpace="preserve" style={{ whiteSpace: 'pre' }} fontSize={settings.label_size_pt} fontWeight="normal" fontStyle="normal" stroke="none"
          className={cn(color === null && 'fill-foreground', labelFont.fontClass)} fill={color ?? undefined}
          fontFamily={labelFont.fontFamily}>{layout.text}</text>
      </g>
    </>
  )
}
