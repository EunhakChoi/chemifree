import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { SYMBOL_KIND_CHOICES, symbolKindLabel } from '@/editor/symbol-creation'
import { isSymbolKind, type SymbolKind } from '@/lib/document-contract/model'

/** The Symbol tool's kind picker (P36 S3b): a click on the canvas places the chosen kind at the page root. */
export function SymbolToolControls({ kind, onKindChange, disabled }: { kind: SymbolKind; onKindChange: (kind: SymbolKind) => void; disabled: boolean }) {
  return <>
    <ToggleGroup className="max-w-full flex-wrap" aria-label="Symbol kind" variant="outline" size="sm" spacing={0} value={[kind]} disabled={disabled} onValueChange={(values) => {
      const value = values[0]
      if (isSymbolKind(value)) onKindChange(value)
    }}>
      {SYMBOL_KIND_CHOICES.map((choice) => (
        <ToggleGroupItem key={choice.value} value={choice.value} aria-label={choice.label} className="min-w-8 font-mono">{choice.glyph}</ToggleGroupItem>
      ))}
    </ToggleGroup>
    <p className="text-xs text-muted-foreground">Click the canvas to place a {symbolKindLabel(kind)} symbol at the page root; a drag places nothing. A symbol is appearance only: it is not attached to an atom and never changes a charge, radical or electron count. Select it to set its angle and colour in the Scene panel. Hold Space or use the middle button to pan.</p>
  </>
}
