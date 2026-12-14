import type { EdgeBox } from '@/editor/geometry'
import { geometryMarksTouchBox } from '@/editor/geometry-marks'
import type { GeometryMark, PageRect } from '@/lib/document-contract/render-scene'

/** The parts of a measurement layout the marquee reads: its connector segments and its label box. */
export interface MeasurementTouchLayout {
  marks: readonly GeometryMark[]
  box: PageRect
}

/** Whether the label box touches the box, edges inclusive. */
export function labelBoxTouchesBox(label: PageRect, box: EdgeBox): boolean {
  return label.x <= box.right && label.x + label.width >= box.left && label.y <= box.bottom && label.y + label.height >= box.top
}

/** Whether a painted connector segment or the label box touches the box, edges inclusive; stroke width is ignored (P37 S3c). */
export function measurementTouchesBox(layout: MeasurementTouchLayout, box: EdgeBox): boolean {
  return geometryMarksTouchBox(layout.marks, box) || labelBoxTouchesBox(layout.box, box)
}
