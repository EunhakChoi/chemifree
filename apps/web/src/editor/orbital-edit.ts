import { parseGraphicCoordinate } from '@/editor/graphic-points'
import { orbitalShadingAllowed } from '@/editor/orbital-creation'
import { normalizeSymbolAngle } from '@/editor/symbol-edit'
import { isCaptionColor, type Command, type DocumentView, type SceneObject } from '@/lib/document-contract'
import { ORBITAL_SIZE_RANGE, isOrbitalFill, type OrbitalFill } from '@/lib/document-contract/model'

/** An orbital scene object as the snapshot holds it (CONTRACT.md "Orbitals (P36 S4a)"). */
export type OrbitalObject = Extract<SceneObject, { kind: 'orbital' }>

/** The four fields update_orbital replaces together. */
export interface OrbitalAppearance {
  size: number
  angle: number
  fill: OrbitalFill
  color: string | null
}

/** The model defaults: size 20, angle 0, fill open, colour null (the theme foreground). */
export const DEFAULT_ORBITAL_APPEARANCE: OrbitalAppearance = { size: 20, angle: 0, fill: 'open', color: null }

export const ORBITAL_SIZE_MESSAGE = `Enter a size from ${ORBITAL_SIZE_RANGE[0]} to ${ORBITAL_SIZE_RANGE[1]} pt.`

/** A finite size inside the inclusive 4 to 200 pt range. */
export function orbitalSizeValid(size: number): boolean {
  return Number.isFinite(size) && size >= ORBITAL_SIZE_RANGE[0] && size <= ORBITAL_SIZE_RANGE[1]
}

/** A decimal or scientific size in range; blank, non-numeric and out-of-range text is null, never 0. */
export function parseOrbitalSize(text: string): number | null {
  const size = parseGraphicCoordinate(text)
  return size !== null && orbitalSizeValid(size) ? size : null
}

/** The stored appearance of an orbital. */
export function storedOrbitalAppearance(orbital: OrbitalObject): OrbitalAppearance {
  return { size: orbital.size, angle: orbital.angle_deg, fill: orbital.fill, color: orbital.color }
}

/** Whether `next` would leave the stored orbital as it is: an unchanged update_orbital is a no-op. The angle is compared after normalisation. */
export function orbitalAppearanceUnchanged(orbital: OrbitalObject, next: OrbitalAppearance): boolean {
  return next.size === orbital.size && normalizeSymbolAngle(next.angle) === orbital.angle_deg && next.fill === orbital.fill && next.color === orbital.color
}

/** Whether the orbital already has the model defaults. */
export function orbitalIsDefault(orbital: OrbitalObject): boolean {
  return orbitalAppearanceUnchanged(orbital, DEFAULT_ORBITAL_APPEARANCE)
}

/** The stored appearance a quarter turn away, normalised; size, fill and colour are the stored values. */
export function rotatedOrbitalAppearance(orbital: OrbitalObject, quarter: 90 | -90): OrbitalAppearance {
  return { ...storedOrbitalAppearance(orbital), angle: normalizeSymbolAngle(orbital.angle_deg + quarter) }
}

export interface OrbitalEdit extends OrbitalAppearance {
  documentId: string
  revision: number
  /** The orbital as it was at the press. */
  orbital: OrbitalObject
}

/** Preserve the press-time document, revision and orbital; only a valid change is sent, as one update_orbital with all four fields. */
export function orbitalEditCommands(document: DocumentView, edit: OrbitalEdit): Command[] | null {
  if (document.id !== edit.documentId || document.revision !== edit.revision) return null
  if (!orbitalSizeValid(edit.size) || !Number.isFinite(edit.angle) || !isOrbitalFill(edit.fill)) return null
  if ((edit.fill === 'shaded' && !orbitalShadingAllowed(edit.orbital.orbital)) || (edit.color !== null && !isCaptionColor(edit.color))) return null
  const current = document.scene?.objects?.find((object) => object.id === edit.orbital.id)
  if (current?.kind !== 'orbital' || JSON.stringify(current) !== JSON.stringify(edit.orbital)) return null
  if (orbitalAppearanceUnchanged(edit.orbital, edit)) return null
  return [{ op: 'update_orbital', object: edit.orbital.id, size: edit.size, angle_deg: edit.angle, fill: edit.fill, color: edit.color }]
}
