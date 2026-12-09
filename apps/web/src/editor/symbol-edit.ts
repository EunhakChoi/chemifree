import { isCaptionColor, type Command, type DocumentView, type SceneObject } from '@/lib/document-contract'

/** A symbol scene object as the snapshot holds it (CONTRACT.md "Scientific symbols (P36 S3a)"). */
export type SymbolObject = Extract<SceneObject, { kind: 'symbol' }>

/**
 * The angle the server stores for `degrees` (crates/domain/src/scene/symbol.rs normalized_angle): modulo 360, with -0 and a
 * remainder that rounds to 360 stored as 0. The caller checks finiteness.
 */
export function normalizeSymbolAngle(degrees: number): number {
  const remainder = degrees % 360
  const angle = remainder < 0 ? remainder + 360 : remainder
  return angle === 0 || angle >= 360 ? 0 : angle
}

/** Whether `angle` and `color` would leave the stored symbol as it is: update_symbol "is a no-op when unchanged". */
export function symbolAppearanceUnchanged(symbol: SymbolObject, angle: number, color: string | null): boolean {
  return normalizeSymbolAngle(angle) === symbol.angle_deg && color === symbol.color
}

/** The stored angle a quarter turn away from the symbol's stored angle, normalised. */
export function rotatedSymbolAngle(symbol: SymbolObject, quarter: 90 | -90): number {
  return normalizeSymbolAngle(symbol.angle_deg + quarter)
}

export interface SymbolEdit {
  documentId: string
  revision: number
  /** The symbol as it was at the press. */
  symbol: SymbolObject
  angle: number
  color: string | null
}

/** Preserve the press-time document, revision and symbol; only a valid change is sent, as one update_symbol with both fields. */
export function symbolEditCommands(document: DocumentView, edit: SymbolEdit): Command[] | null {
  if (document.id !== edit.documentId || document.revision !== edit.revision) return null
  if (!Number.isFinite(edit.angle) || (edit.color !== null && !isCaptionColor(edit.color))) return null
  const current = document.scene?.objects?.find((object) => object.id === edit.symbol.id)
  if (current?.kind !== 'symbol' || JSON.stringify(current) !== JSON.stringify(edit.symbol)) return null
  if (symbolAppearanceUnchanged(edit.symbol, edit.angle, edit.color)) return null
  return [{ op: 'update_symbol', object: edit.symbol.id, angle_deg: edit.angle, color: edit.color }]
}
