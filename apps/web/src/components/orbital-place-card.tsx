import { useId, useState } from 'react'
import { AddActionGroup } from '@/components/add-action-group'
import { ChoiceSelect } from '@/components/choice-select'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { ORBITAL_FILL_LABELS, ORBITAL_KIND_LABELS, orbitalFillChoices, orbitalFillForKind } from '@/editor/orbital-creation'
import { ORBITAL_PLACE_DESCRIPTION, ORBITAL_PLACE_REASONS, orbitalPlaceCommands, orbitalPlacePress, orbitalPlaceReason, turnedOffset } from '@/editor/orbital-place'
import { parseRotationDegrees } from '@/editor/selection-rotation'
import { useComposition } from '@/hooks/use-composition'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { DocumentView } from '@/lib/document-contract'
import { ORBITAL_KINDS, type OrbitalFill, type OrbitalKind } from '@/lib/document-contract/model'

/**
 * The Place orbital card: one button that sends one place_orbital built from the selection in its order, the first item as
 * the position and an optional second as the direction (CONTRACT.md "Orbital placement (P37 S4a)"). The kind, fill and
 * offset are the card's own; size and colour take the service defaults. A disabled Place gives its reason in the list below
 * the button, because disabled buttons receive no pointer events. The card draws nothing, and the new orbital is not selected.
 */
export function OrbitalPlaceCard({ document, editor, selected, activePlacement, initialKind, initialFill }: { document: DocumentView; editor: DocumentEditor; selected: readonly string[]; activePlacement: string | null; initialKind: OrbitalKind; initialFill: OrbitalFill }) {
  const id = useId()
  const [kind, setKind] = useState<OrbitalKind>(initialKind)
  const [fill, setFill] = useState<OrbitalFill>(() => orbitalFillForKind(initialKind, initialFill))
  const [offsetText, setOffsetText] = useState('0')
  const { composing, handlers: composition } = useComposition()
  const locked = editor.busy || composing
  // Blank or non-numeric text is null, never 0, so Place and the quarter turns stay off until the text is a number.
  const offset = parseRotationDegrees(offsetText)
  const reason = orbitalPlaceReason(document, selected, activePlacement, offset)
  const actions = [{ kind: 'place' as const, label: 'Place', reason }]
  // A kind that forbids shading turns Shaded into Filled, as the orbital tool does.
  const chooseKind = (next: OrbitalKind) => {
    setKind(next)
    setFill((current) => orbitalFillForKind(next, current))
  }
  // A quarter turn only changes the offset field; it sends nothing.
  const turn = (quarter: 90 | -90) => {
    if (offset !== null) setOffsetText(String(turnedOffset(offset, quarter)))
  }
  // The press is planned from the document shown now. editor.apply re-plans it from the latest document and sends nothing
  // when the revision or the roles have changed.
  const place = () => {
    if (locked || offset === null) return
    const press = orbitalPlacePress(document, selected, activePlacement, { orbital: kind, fill, offset })
    if (press) void editor.apply((latest) => orbitalPlaceCommands(latest, press))
  }
  return (
    <section aria-labelledby={`${id}-heading`} className="flex flex-col gap-2 rounded-md border p-2">
      <h4 id={`${id}-heading`} className="text-sm font-medium">Place orbital</h4>
      <p className="text-xs text-muted-foreground">{ORBITAL_PLACE_DESCRIPTION}</p>
      <FieldGroup>
        <ChoiceSelect id={`${id}-kind`} label="Kind" labels={ORBITAL_KIND_LABELS} choices={ORBITAL_KINDS} value={kind} disabled={editor.busy} onChoose={chooseKind} />
        <ChoiceSelect id={`${id}-fill`} label="Fill" labels={ORBITAL_FILL_LABELS} choices={orbitalFillChoices(kind)} value={fill} disabled={editor.busy} onChoose={setFill} />
        <Field data-disabled={editor.busy || undefined} data-invalid={offset === null}>
          <FieldLabel htmlFor={`${id}-offset`}>Offset</FieldLabel>
          <Input id={`${id}-offset`} value={offsetText} inputMode="decimal" disabled={editor.busy} aria-invalid={offset === null} aria-describedby={`${id}-offset-help`} {...composition} onChange={(event) => setOffsetText(event.target.value)} />
          <FieldDescription id={`${id}-offset-help`}>Degrees, clockwise, added to the direction (to up without one). Any finite number.</FieldDescription>
          {offset === null && <FieldError role="alert">{ORBITAL_PLACE_REASONS.offset}</FieldError>}
        </Field>
        <div className="flex flex-wrap gap-2">
          <Button type="button" variant="outline" size="sm" disabled={locked || offset === null} onClick={() => turn(90)}>+90</Button>
          <Button type="button" variant="outline" size="sm" disabled={locked || offset === null} onClick={() => turn(-90)}>-90</Button>
        </div>
      </FieldGroup>
      <AddActionGroup label="orbital placement" actions={actions} locked={locked} onAdd={place} />
    </section>
  )
}
