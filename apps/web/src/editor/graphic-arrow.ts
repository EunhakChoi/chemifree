import { DEFAULT_ARROW_STYLE } from '@/editor/graphic-marks'
import type { GraphicObject } from '@/editor/graphic-points'
import { isArrowStyleFor } from '@/lib/document-contract/readers'
import type { Command, DocumentView } from '@/lib/document-contract'
import type { ArrowStyle, ArrowVariant } from '@/lib/document-contract/model'

const NO_HEADS: ArrowStyle = { start: 'none', end: 'none', variant: 'single' }

/** The appearance a null arrow draws, as graphicMarks paints it: a full end head on an arrow, no heads on a spline. */
export function effectiveArrowStyle(graphic: GraphicObject): ArrowStyle {
  return graphic.arrow ?? (graphic.shape === 'arrow' ? DEFAULT_ARROW_STYLE : NO_HEADS)
}

/** A non-single variant fixes its heads, so choosing one clears both heads; a spline only takes `single`. */
export function withArrowVariant(style: ArrowStyle, variant: ArrowVariant): ArrowStyle {
  return variant === 'single' ? { ...style, variant } : { start: 'none', end: 'none', variant }
}

export function sameArrow(left: ArrowStyle | null, right: ArrowStyle | null): boolean {
  return left === right || (left !== null && right !== null && left.start === right.start && left.end === right.end && left.variant === right.variant)
}

interface GraphicArrowEdit {
  documentId: string
  revision: number
  graphic: GraphicObject
  arrow: ArrowStyle | null
}

/** Preserve the press-time target and revision; only arrows and splines take an arrow, and only a valid one is sent. */
export function graphicArrowCommands(document: DocumentView, edit: GraphicArrowEdit): Command[] | null {
  if (document.id !== edit.documentId || document.revision !== edit.revision) return null
  if (edit.graphic.shape !== 'arrow' && edit.graphic.shape !== 'spline') return null
  if (edit.arrow !== null && !isArrowStyleFor(edit.arrow, edit.graphic.shape)) return null
  const current = document.scene?.objects?.find((object) => object.id === edit.graphic.id)
  if (JSON.stringify(current) !== JSON.stringify(edit.graphic) || sameArrow(edit.arrow, edit.graphic.arrow ?? null)) return null
  return [{ op: 'set_graphic_arrow', object: edit.graphic.id, arrow: edit.arrow }]
}
