import type { GraphicObject } from '@/editor/graphic-points'
import { isCaptionColor, type Command, type DocumentView } from '@/lib/document-contract'
import type { GraphicStyle } from '@/lib/document-contract/model'
import { graphicShapeTakesFill, isDefaultGraphicStyle, isGraphicStyleFor } from '@/lib/document-contract/readers'

const DEFAULT_STYLE: GraphicStyle = { color: null, dash: 'solid', fill: null }

/** The shapes whose interior a fill paints (CONTRACT.md set_graphic_style). */
export function graphicTakesFill(graphic: GraphicObject): boolean {
  return graphicShapeTakesFill(graphic.shape)
}

/** The style a graphic draws: its stored one, or the default for a null style. */
export function effectiveGraphicStyle(graphic: GraphicObject): GraphicStyle {
  return graphic.style ?? DEFAULT_STYLE
}

/** Blank is null (theme foreground, or no fill); otherwise canonical opaque #RRGGBB, as a caption run colour. */
export function parseGraphicColor(text: string): string | null | undefined {
  if (text === '') return null
  return isCaptionColor(text) ? text : undefined
}

/** The stored form: an all-default style is null. */
export function storedGraphicStyle(style: GraphicStyle | null): GraphicStyle | null {
  return style === null || isDefaultGraphicStyle(style) ? null : style
}

export function sameGraphicStyle(left: GraphicStyle | null, right: GraphicStyle | null): boolean {
  const [a, b] = [storedGraphicStyle(left), storedGraphicStyle(right)]
  return a === b || (a !== null && b !== null && a.color === b.color && a.dash === b.dash && a.fill === b.fill)
}

interface GraphicStyleEdit {
  documentId: string
  revision: number
  graphic: GraphicObject
  style: GraphicStyle | null
}

/** Preserve the press-time target and revision; only a valid style that changes the stored one is sent. */
export function graphicStyleCommands(document: DocumentView, edit: GraphicStyleEdit): Command[] | null {
  if (document.id !== edit.documentId || document.revision !== edit.revision) return null
  const style = storedGraphicStyle(edit.style)
  if (style !== null && !isGraphicStyleFor(style, edit.graphic.shape)) return null
  const current = document.scene?.objects?.find((object) => object.id === edit.graphic.id)
  if (JSON.stringify(current) !== JSON.stringify(edit.graphic) || sameGraphicStyle(style, edit.graphic.style ?? null)) return null
  return [{ op: 'set_graphic_style', object: edit.graphic.id, style }]
}
