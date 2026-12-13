import { labelFontProps } from '@/editor/caption-style'
import { measurementConnectorPoints, type MeasurementLayout } from '@/editor/scene-layout'
import type { DocumentSettings } from '@/lib/document-contract'
import { MEASUREMENT_BASELINE_EM, MEASUREMENT_DASH, MEASUREMENT_STROKE_PT } from '@/lib/document-contract/render-scene'
import { cn } from '@/lib/utils'

/**
 * A measurement (P37 S3b), painted from its `render.scene` layout only. The connector is one dashed polyline
 * (MEASUREMENT_DASH, MEASUREMENT_STROKE_PT wide, butt caps, round joins, no fill). The label is the layout's text centred on
 * its anchor, with its baseline MEASUREMENT_BASELINE_EM of the label size below it, in the document label font and size,
 * upright and in the normal weight. Both take the theme foreground when the colour is null, else that colour. The group has
 * no pointer target, selection or tools (S3c). Without a layout (no computable 2D point, or no answer yet) it paints nothing.
 */
export function SceneMeasurement({ id, layout, settings }: {
  id: string
  layout: MeasurementLayout | null
  settings: Pick<DocumentSettings, 'label_font' | 'label_size_pt'>
}) {
  if (layout === null) {
    return <g data-scene-object={id} pointerEvents="none" />
  }
  const color = layout.color
  const labelFont = labelFontProps(settings.label_font)
  return (
    <g data-scene-object={id} data-measurement-shown={layout.shown} pointerEvents="none">
      <>
          <polyline data-measurement-connector={id} points={measurementConnectorPoints(layout.marks).map((point) => `${point.x},${point.y}`).join(' ')}
            fill="none" strokeWidth={MEASUREMENT_STROKE_PT} strokeDasharray={MEASUREMENT_DASH} strokeLinecap="butt" strokeLinejoin="round"
            {...(color === null ? { className: 'stroke-foreground' } : { stroke: color })} />
          <text data-measurement-text={id} x={layout.anchor.x} y={layout.anchor.y + MEASUREMENT_BASELINE_EM * settings.label_size_pt}
            textAnchor="middle" xmlSpace="preserve" style={{ whiteSpace: 'pre' }} fontSize={settings.label_size_pt} fontWeight="normal" fontStyle="normal" stroke="none"
            className={cn(color === null && 'fill-foreground', labelFont.fontClass)} fill={color ?? undefined}
            fontFamily={labelFont.fontFamily}>{layout.text}</text>
      </>
    </g>
  )
}
