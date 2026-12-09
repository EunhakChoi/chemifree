import { graphicPointValid } from '@/editor/graphic-points'
import type { Command, DocumentView, Position } from '@/lib/document-contract'
import { ORBITAL_FILLS, SHADED_ORBITAL_KINDS, isOrbitalFill, isOrbitalKind, type OrbitalFill, type OrbitalKind } from '@/lib/document-contract/model'

/** The kind and fill the Orbital tool starts with (P36 S4b). */
export const DEFAULT_ORBITAL_KIND: OrbitalKind = 'p'
export const DEFAULT_ORBITAL_FILL: OrbitalFill = 'open'

/** Chemifree web policy (P36 S4b): the Orbital tool places a dxy turned 45 degrees. The model default angle stays 0. */
export const DXY_CREATION_ANGLE = 45

/** The picker's accessible name of each kind. */
export const ORBITAL_KIND_LABELS: Record<OrbitalKind, string> = {
  s: 's orbital', oval: 'Oval', lobe: 'Lobe', p: 'p orbital', hybrid_plus: 'Hybrid plus', hybrid_minus: 'Hybrid minus',
  dz2_plus: 'dz2 plus', dz2_minus: 'dz2 minus', dxy: 'dxy orbital',
}

/** The picker's short text label of each kind. */
export const ORBITAL_KIND_GLYPHS: Record<OrbitalKind, string> = {
  s: 's', oval: 'oval', lobe: 'lobe', p: 'p', hybrid_plus: 'sp+', hybrid_minus: 'sp−', dz2_plus: 'dz²+', dz2_minus: 'dz²−', dxy: 'dxy',
}

export const ORBITAL_FILL_LABELS: Record<OrbitalFill, string> = { open: 'Open', filled: 'Filled', shaded: 'Shaded' }

/** Whether a kind may be shaded: "shaded on any kind other than s, oval, lobe, p" is refused (CONTRACT.md "Orbitals (P36 S4a)"). */
export function orbitalShadingAllowed(kind: OrbitalKind): boolean {
  return SHADED_ORBITAL_KINDS.includes(kind)
}

/** The fills a kind allows, in contract order. */
export function orbitalFillChoices(kind: OrbitalKind): readonly OrbitalFill[] {
  return ORBITAL_FILLS.filter((fill) => fill !== 'shaded' || orbitalShadingAllowed(kind))
}

/** The tool's fill after switching to `kind`: shaded falls back to filled where the kind forbids shading. */
export function orbitalFillForKind(kind: OrbitalKind, fill: OrbitalFill): OrbitalFill {
  return fill === 'shaded' && !orbitalShadingAllowed(kind) ? 'filled' : fill
}

export interface OrbitalCreation {
  documentId: string
  revision: number
  serviceGeneration: number
  orbital: OrbitalKind
  fill: OrbitalFill
  position: Position
}

/** Press-time context is fixed: the document, revision, chosen kind and fill, and service process. */
export function orbitalCreationCurrent(document: DocumentView, kind: OrbitalKind | undefined, fill: OrbitalFill | undefined, serviceGeneration: number, creation: OrbitalCreation): boolean {
  return document.id === creation.documentId && document.revision === creation.revision &&
    kind === creation.orbital && fill === creation.fill && serviceGeneration === creation.serviceGeneration
}

/** One add_orbital at the page root with the chosen fill; size and colour are left to the model defaults (20, null). Only dxy carries angle_deg (45). */
export function orbitalCreationCommands(document: DocumentView, creation: OrbitalCreation): Command[] | null {
  if (!isOrbitalKind(creation.orbital) || !isOrbitalFill(creation.fill) || (creation.fill === 'shaded' && !orbitalShadingAllowed(creation.orbital))) return null
  if (document.id !== creation.documentId || document.revision !== creation.revision || !graphicPointValid(creation.position)) return null
  const position = { x: creation.position.x, y: creation.position.y }
  return creation.orbital === 'dxy'
    ? [{ op: 'add_orbital', orbital: creation.orbital, position, fill: creation.fill, angle_deg: DXY_CREATION_ANGLE }]
    : [{ op: 'add_orbital', orbital: creation.orbital, position, fill: creation.fill }]
}
