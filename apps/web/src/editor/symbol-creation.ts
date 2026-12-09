import { graphicPointValid } from '@/editor/graphic-points'
import type { Command, DocumentView, Position } from '@/lib/document-contract'
import { isSymbolKind, type SymbolKind } from '@/lib/document-contract/model'

/** The kind the Symbol tool starts with. */
export const DEFAULT_SYMBOL_KIND: SymbolKind = 'plus'

/** The seven kinds in contract order, with the picker's accessible name and glyph (P36 S3b). */
export const SYMBOL_KIND_CHOICES: ReadonlyArray<{ value: SymbolKind; label: string; glyph: string }> = [
  { value: 'plus', label: 'Plus', glyph: '+' },
  { value: 'minus', label: 'Minus', glyph: '−' },
  { value: 'circled_plus', label: 'Circled plus', glyph: '⊕' },
  { value: 'circled_minus', label: 'Circled minus', glyph: '⊖' },
  { value: 'radical', label: 'Radical', glyph: '•' },
  { value: 'lone_pair', label: 'Lone pair', glyph: ':' },
  { value: 'dagger', label: 'Dagger', glyph: '†' },
]

const SYMBOL_KIND_LABELS: Record<SymbolKind, string> = Object.fromEntries(
  SYMBOL_KIND_CHOICES.map((choice) => [choice.value, choice.label]),
) as Record<SymbolKind, string>

/** The accessible name of a kind. */
export function symbolKindLabel(kind: SymbolKind): string {
  return SYMBOL_KIND_LABELS[kind]
}

export interface SymbolCreation {
  documentId: string
  revision: number
  serviceGeneration: number
  symbol: SymbolKind
  position: Position
}

/** Press-time context is fixed: the document, revision, chosen kind and service process. */
export function symbolCreationCurrent(document: DocumentView, kind: SymbolKind | undefined, serviceGeneration: number, creation: SymbolCreation): boolean {
  return document.id === creation.documentId && document.revision === creation.revision &&
    kind === creation.symbol && serviceGeneration === creation.serviceGeneration
}

/** One add_symbol with no parent (a page root), angle or colour (the defaults 0 and null). */
export function symbolCreationCommands(document: DocumentView, creation: SymbolCreation): Command[] | null {
  if (!isSymbolKind(creation.symbol) || document.id !== creation.documentId || document.revision !== creation.revision || !graphicPointValid(creation.position)) return null
  return [{ op: 'add_symbol', symbol: creation.symbol, position: { x: creation.position.x, y: creation.position.y } }]
}
