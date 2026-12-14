import { resolveSelection } from '@/editor/geometry-creation'
import { orbitalFillForKind } from '@/editor/orbital-creation'
import { normalizeSymbolAngle } from '@/editor/symbol-edit'
import type { Command, DocumentView } from '@/lib/document-contract'
import type { GeometryBasis, OrbitalFill, OrbitalKind } from '@/lib/document-contract/model'

/** The text the Place orbital card shows under its heading (CONTRACT.md "Orbital placement (P37 S4a)"). */
export const ORBITAL_PLACE_DESCRIPTION = 'The first selected item is the position: an atom or a centroid or point object. An optional second item gives the direction: an atom, a point object or a line. The angle is clockwise from up toward the direction, plus the offset. The placed orbital is not attached to the items.'

/** Why Place is not available; the card lists these text strings on disabled placements (CONTRACT.md "Orbital placement (P37 S4a)"). */
export const ORBITAL_PLACE_REASONS = {
  empty: 'Select an atom or a point object.',
  tooMany: 'Select one or two items: the position, then an optional direction.',
  duplicate: 'Select each item only once.',
  measurement: 'A measurement cannot place an orbital.',
  other: 'Select only atoms and geometry objects.',
  plane: 'A plane cannot place an orbital.',
  normal: 'A normal cannot place an orbital.',
  lineAt: 'The first item must be an atom or a point object; a line can only give the direction.',
  noPlacement: 'Choose a placement for the selected atoms.',
  offset: 'Enter the offset as a finite number of degrees.',
} as const

/** The roles of a plan: `at` is the position and `direction` the optional second item (CONTRACT.md "Orbital placement (P37 S4a)"). */
export interface OrbitalPlaceRoles {
  at: GeometryBasis
  direction?: GeometryBasis
}

/** The roles the selection gives, or the reason it gives none (CONTRACT.md "Orbital placement (P37 S4a)"). */
export type OrbitalPlacePlan = OrbitalPlaceRoles | { reason: string }

/** The position and optional direction the selection gives, in selection order, or the reason it gives none (CONTRACT.md "Orbital placement (P37 S4a)"). */
export function orbitalPlacePlan(document: DocumentView, ordered: readonly string[], instance: string | null): OrbitalPlacePlan {
  if (ordered.length === 0) return { reason: ORBITAL_PLACE_REASONS.empty }
  if (ordered.length > 2) return { reason: ORBITAL_PLACE_REASONS.tooMany }
  const resolved = resolveSelection(document, ordered, instance, {
    duplicate: ORBITAL_PLACE_REASONS.duplicate,
    measurement: ORBITAL_PLACE_REASONS.measurement,
    other: ORBITAL_PLACE_REASONS.other,
    noPlacement: ORBITAL_PLACE_REASONS.noPlacement,
    refused: [['plane', ORBITAL_PLACE_REASONS.plane], ['normal', ORBITAL_PLACE_REASONS.normal]],
  })
  if ('reason' in resolved) return resolved
  const { items } = resolved
  const [first, second] = items
  if (first.role === 'line') return { reason: ORBITAL_PLACE_REASONS.lineAt }
  return items.length === 1 ? { at: first.basis } : { at: first.basis, direction: second.basis }
}

/** Why Place is not available for the selection and offset, or null when it is (CONTRACT.md "Orbital placement (P37 S4a)"). */
export function orbitalPlaceReason(document: DocumentView, ordered: readonly string[], instance: string | null, offset: number | null): string | null {
  const plan = orbitalPlacePlan(document, ordered, instance)
  if ('reason' in plan) return plan.reason
  return offset === null || !Number.isFinite(offset) ? ORBITAL_PLACE_REASONS.offset : null
}

/** The kind, fill and offset chosen in the card, sent with the press (CONTRACT.md "Orbital placement (P37 S4a)"). */
export interface OrbitalPlaceChoice {
  orbital: OrbitalKind
  fill: OrbitalFill
  offset: number
}

/** The press-time snapshot of one Place press (CONTRACT.md "Orbital placement (P37 S4a)"). */
export interface OrbitalPlacePress {
  documentId: string
  revision: number
  ids: readonly string[]
  instance: string | null
  choice: OrbitalPlaceChoice
  plan: OrbitalPlaceRoles
}

/** The snapshot of one press, or null when the press would send nothing (CONTRACT.md "Orbital placement (P37 S4a)"). */
export function orbitalPlacePress(document: DocumentView, ordered: readonly string[], instance: string | null, choice: OrbitalPlaceChoice): OrbitalPlacePress | null {
  const plan = orbitalPlacePlan(document, ordered, instance)
  if ('reason' in plan || !Number.isFinite(choice.offset)) return null
  return { documentId: document.id, revision: document.revision, ids: [...ordered], instance, choice, plan }
}

/** The single place_orbital a press sends, built from the latest document, or null when the press sends nothing (CONTRACT.md "Orbital placement (P37 S4a)"). A shading fill a kind forbids is sent as filled, as the orbital tool does. */
export function orbitalPlaceCommands(latest: DocumentView, press: OrbitalPlacePress): Command[] | null {
  if (latest.id !== press.documentId || latest.revision !== press.revision) return null
  const plan = orbitalPlacePlan(latest, press.ids, press.instance)
  if ('reason' in plan || JSON.stringify(plan) !== JSON.stringify(press.plan)) return null
  const { orbital, fill, offset } = press.choice
  return [{
    op: 'place_orbital',
    orbital,
    at: plan.at,
    ...(plan.direction === undefined ? {} : { direction: plan.direction }),
    offset_deg: offset,
    fill: orbitalFillForKind(orbital, fill),
  }]
}

/** The offset after a quarter turn of -90 or +90 degrees, normalised to [0, 360) (CONTRACT.md "Orbital placement (P37 S4a)"). The caller passes a finite offset. */
export function turnedOffset(offset: number, quarter: 90 | -90): number {
  return normalizeSymbolAngle(offset + quarter)
}
