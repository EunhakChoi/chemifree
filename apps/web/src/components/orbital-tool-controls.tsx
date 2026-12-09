import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { ORBITAL_FILL_LABELS, ORBITAL_KIND_GLYPHS, ORBITAL_KIND_LABELS, orbitalFillForKind, orbitalShadingAllowed } from '@/editor/orbital-creation'
import { ORBITAL_FILLS, ORBITAL_KINDS, isOrbitalFill, isOrbitalKind, type OrbitalFill, type OrbitalKind } from '@/lib/document-contract/model'

/** The Orbital tool's kind and fill pickers (P36 S4b): a click on the canvas places the chosen kind at the page root. */
export function OrbitalToolControls({ kind, fill, onKindChange, onFillChange, disabled }: {
  kind: OrbitalKind
  fill: OrbitalFill
  onKindChange: (kind: OrbitalKind) => void
  onFillChange: (fill: OrbitalFill) => void
  disabled: boolean
}) {
  return <>
    <ToggleGroup className="max-w-full flex-wrap" aria-label="Orbital kind" variant="outline" size="sm" spacing={0} value={[kind]} disabled={disabled} onValueChange={(values) => {
      const value = values[0]
      if (!isOrbitalKind(value)) return
      onKindChange(value)
      onFillChange(orbitalFillForKind(value, fill))
    }}>
      {ORBITAL_KINDS.map((value) => (
        <ToggleGroupItem key={value} value={value} aria-label={ORBITAL_KIND_LABELS[value]} className="min-w-8 font-mono">{ORBITAL_KIND_GLYPHS[value]}</ToggleGroupItem>
      ))}
    </ToggleGroup>
    <ToggleGroup aria-label="Orbital fill" variant="outline" size="sm" spacing={0} value={[fill]} disabled={disabled} onValueChange={(values) => {
      const value = values[0]
      if (isOrbitalFill(value)) onFillChange(value)
    }}>
      {ORBITAL_FILLS.map((value) => (
        <ToggleGroupItem key={value} value={value} disabled={value === 'shaded' && !orbitalShadingAllowed(kind)}>{ORBITAL_FILL_LABELS[value]}</ToggleGroupItem>
      ))}
    </ToggleGroup>
    <p className="text-xs text-muted-foreground">Click the canvas to place the {ORBITAL_KIND_LABELS[kind]} at the page root; a drag places nothing. A new orbital is 20 pt and a new dxy is turned 45 degrees. An orbital is appearance only: it is not attached to an atom and has no chemical meaning. Shaded is offered only for s, oval, lobe and p. Select it to set its size, angle, fill and colour in the Scene panel. Hold Space or use the middle button to pan.</p>
  </>
}
