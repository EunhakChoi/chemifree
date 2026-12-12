import { parseGraphicCoordinate } from '@/editor/graphic-points'
import { COORDINATES_3D_LIMIT, coordinates3dEqual, isCoordinates3d, type AtomView, type Command, type Coordinates3d, type DocumentView } from '@/lib/document-contract'

/** The form's message for any field that is not a finite decimal within +-10000 angstrom. */
export const COORDINATES_3D_MESSAGE = 'Enter numbers between -10000 and 10000 angstrom.'
/** The form's description: 2D edits leave stored xyz unchanged (CONTRACT.md "Stored 3D coordinates (P37 S1a)"). */
export const COORDINATES_3D_DESCRIPTION = 'Stored 3D position in angstrom. Editing the 2D drawing does not change it.'
/** The field labels in order. */
export const COORDINATE_3D_AXES = ['X', 'Y', 'Z'] as const

/** A decimal (optional sign, optional exponent) on trimmed text, finite and within +-10000 inclusive; blank, hex, binary, Infinity and NaN are null. Reuses the graphic coordinate grammar. */
export function parseCoordinate3d(text: string): number | null {
  const value = parseGraphicCoordinate(text)
  return value !== null && Math.abs(value) <= COORDINATES_3D_LIMIT ? value : null
}

/** The prefilled field texts: String of each stored value, or three empty strings when none is stored. */
export function coordinates3dTexts(xyz: Coordinates3d | undefined): string[] {
  return xyz === undefined ? ['', '', ''] : [String(xyz.x), String(xyz.y), String(xyz.z)]
}

/** The coordinates three parsed values give, or null when there are not three or any is invalid. */
export function coordinates3dFromParsed(parsed: readonly (number | null)[]): Coordinates3d | null {
  if (parsed.length !== 3) return null
  const [x, y, z] = parsed
  return typeof x === 'number' && typeof y === 'number' && typeof z === 'number' ? { x, y, z } : null
}

/** The coordinates the three texts give, or null when there are not three texts or any is invalid. */
export function coordinates3dFromTexts(texts: readonly string[]): Coordinates3d | null {
  return coordinates3dFromParsed(texts.map(parseCoordinate3d))
}

export { coordinates3dEqual }

/** The read-only status line for the first placement (atoms[]): null when the drawing has no atoms. */
export function coordinates3dStatus(document: DocumentView): string | null {
  const total = document.atoms.length
  if (total === 0) return null
  const stored = document.atoms.filter((atom) => atom.xyz !== undefined).length
  if (stored === total) return `3D coordinates: all ${total} atoms`
  if (stored === 0) return '3D coordinates: none'
  return `3D coordinates: ${stored} of ${total} atoms`
}

/** A 3D coordinate edit captured at the press. */
export interface Coordinates3dEdit {
  documentId: string
  revision: number
  /** The first placement at the press. */
  instance: string
  atom: string
  /** The atom's stored xyz in that placement at the press; null when none. */
  stored: Coordinates3d | null
  /** The new coordinates; null clears. */
  xyz: Coordinates3d | null
}

/** Capture the press: the first placement (scene.instances[0]), the atom and its stored xyz. Null when the drawing has no placement. */
export function coordinates3dEdit(document: DocumentView, atom: AtomView, xyz: Coordinates3d | null): Coordinates3dEdit | null {
  const instance = document.scene?.instances[0]?.id
  if (instance === undefined) return null
  return { documentId: document.id, revision: document.revision, instance, atom: atom.id, stored: atom.xyz ?? null, xyz }
}

/** The atom's stored xyz in `instance` (null when none), or undefined when the instance or the atom's position there is gone. */
function placedXyz(document: DocumentView, instance: string, atom: string): Coordinates3d | null | undefined {
  const position = document.scene?.instances.find((item) => item.id === instance)?.positions.find((item) => item.atom === atom)
  if (position === undefined) return undefined
  return position.xyz ?? null
}

/** Preserve the press-time document, revision, placement and atom; only a valid change is sent, as exactly one set_atom_coordinates_3d with the object form. */
export function coordinates3dCommands(latest: DocumentView, edit: Coordinates3dEdit): Command[] | null {
  if (latest.id !== edit.documentId || latest.revision !== edit.revision) return null
  const stored = placedXyz(latest, edit.instance, edit.atom)
  if (stored === undefined || !coordinates3dEqual(stored, edit.stored)) return null
  if (edit.xyz !== null && !isCoordinates3d(edit.xyz)) return null
  if (coordinates3dEqual(edit.stored, edit.xyz)) return null
  return [{ op: 'set_atom_coordinates_3d', instance: edit.instance, atoms: [{ atom: edit.atom, xyz: edit.xyz }] }]
}
