import type { Position } from '@/lib/document-contract'

/** The radius of a symbol's hit disc around its position, in pt (P36 S3a). */
export const SYMBOL_HIT_RADIUS_PT = 6
/** The pixel tolerance added to the disc: half the 10-pixel hit stroke of a graphic (scene-graphic.tsx). */
export const SYMBOL_HIT_TOLERANCE_PX = 5
/** The farthest any glyph reaches from its position at any angle: the dagger's 5 pt stem plus half its 1 pt stroke. */
export const SYMBOL_REACH_PT = 5.5

/** The radius of a symbol's hit disc at `unitsPerPixel` pt per pixel. */
export function symbolHitRadius(unitsPerPixel: number): number {
  return SYMBOL_HIT_RADIUS_PT + SYMBOL_HIT_TOLERANCE_PX * unitsPerPixel
}

/** The two corners of the square that holds every glyph of a symbol at `position`, whatever its angle. */
export function symbolFitCorners(position: Position): [Position, Position] {
  return [
    { x: position.x - SYMBOL_REACH_PT, y: position.y - SYMBOL_REACH_PT },
    { x: position.x + SYMBOL_REACH_PT, y: position.y + SYMBOL_REACH_PT },
  ]
}
