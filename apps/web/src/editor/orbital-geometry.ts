import type { Position } from '@/lib/document-contract'

/** The pixel tolerance on each side of an orbital's hit stroke: half the 10-pixel hit stroke of a graphic (scene-graphic.tsx). */
export const ORBITAL_HIT_TOLERANCE_PX = 5
/** The farthest control point of any orbital part from its position, per pt of size: the lobe tip controls (±0.4L, −L) (docs/CONTRACT.md add_orbital). */
export const ORBITAL_REACH_PER_SIZE = Math.sqrt(1.16)
/** Half the 1 pt stroke of an orbital part, in pt: the stroke is fixed and does not scale with the line width. */
export const ORBITAL_STROKE_HALF_PT = 0.5

/** The stroke width of an orbital's hit target at `unitsPerPixel` pt per pixel: the tolerance on both sides of each outline. */
export function orbitalHitStrokeWidth(unitsPerPixel: number): number {
  return 2 * ORBITAL_HIT_TOLERANCE_PX * unitsPerPixel
}

/** The two corners of the square that holds every part of an orbital of `size` at `position`, whatever its angle. */
export function orbitalFitCorners(position: Position, size: number): [Position, Position] {
  const reach = ORBITAL_REACH_PER_SIZE * size + ORBITAL_STROKE_HALF_PT
  return [
    { x: position.x - reach, y: position.y - reach },
    { x: position.x + reach, y: position.y + reach },
  ]
}

/** A shaded part's fill: the stroke colour (the theme foreground when null) mixed 30% over the theme background. */
export function orbitalTintColor(color: string | null): string {
  return `color-mix(in srgb, ${color ?? 'var(--foreground)'} 30%, var(--background))`
}

/** The SVG transform that moves an orbital's marks by a move delta, or undefined when it does not move. */
export function orbitalTranslate(delta: Position | null): string | undefined {
  return delta ? `translate(${delta.x} ${delta.y})` : undefined
}
