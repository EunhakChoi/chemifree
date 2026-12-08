import { useId, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldGroup, FieldLabel } from '@/components/ui/field'
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { effectiveArrowStyle, graphicArrowCommands, sameArrow, withArrowVariant } from '@/editor/graphic-arrow'
import type { GraphicObject } from '@/editor/graphic-points'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { DocumentView } from '@/lib/document-contract'
import { ARROW_HEADS, ARROW_VARIANTS, type ArrowHead, type ArrowStyle, type ArrowVariant } from '@/lib/document-contract/model'

const HEAD_LABELS: Record<ArrowHead, string> = { none: 'None', full: 'Full', half_left: 'Half (left)', half_right: 'Half (right)', open: 'Open' }
const VARIANT_LABELS: Record<ArrowVariant, string> = { single: 'Single', equilibrium: 'Equilibrium', retrosynthetic: 'Retrosynthetic', resonance: 'Resonance' }

/** Set the heads and variant of one selected arrow or spline graphic (CONTRACT.md set_graphic_arrow). Appearance only. */
export function GraphicArrowForm({ document, graphic, editor }: { document: DocumentView; graphic: GraphicObject; editor: DocumentEditor }) {
  const id = useId()
  const [draft, setDraft] = useState<ArrowStyle>(() => effectiveArrowStyle(graphic))
  const stored = graphic.arrow ?? null
  const unchanged = stored !== null && sameArrow(draft, stored)
  const headsFixed = draft.variant !== 'single'
  function submit(arrow: ArrowStyle | null) {
    if (editor.busy) return
    const edit = { documentId: document.id, revision: document.revision, graphic, arrow }
    void editor.apply((latest) => graphicArrowCommands(latest, edit))
  }
  return <form aria-label={`Arrow appearance at ${graphic.id}`} className="flex flex-col gap-2" onSubmit={(event) => {
    event.preventDefault()
    if (!unchanged) submit(draft)
  }}>
    <FieldGroup>
      <ChoiceSelect id={`${id}-start`} label="Start head" labels={HEAD_LABELS} choices={ARROW_HEADS} value={draft.start} disabled={editor.busy || headsFixed}
        onChoose={(start) => setDraft((current) => ({ ...current, start }))} />
      <ChoiceSelect id={`${id}-end`} label="End head" labels={HEAD_LABELS} choices={ARROW_HEADS} value={draft.end} disabled={editor.busy || headsFixed}
        onChoose={(end) => setDraft((current) => ({ ...current, end }))} />
      {graphic.shape === 'arrow' && <ChoiceSelect id={`${id}-variant`} label="Variant" labels={VARIANT_LABELS} choices={ARROW_VARIANTS} value={draft.variant} disabled={editor.busy}
        onChoose={(variant) => setDraft((current) => withArrowVariant(current, variant))} />}
    </FieldGroup>
    <FieldDescription>
      The start head sits at the first point and the end head at the last. {graphic.shape === 'arrow'
        ? 'Equilibrium, retrosynthetic and resonance draw their own heads, so the head choices are off for them.'
        : 'A spline is always a single curve; heads follow its first and last control directions.'} Default appearance ({graphic.shape === 'arrow' ? 'a full end head' : 'no heads'}) is {stored === null ? 'in use' : 'not in use'}. Arrows are appearance only and carry no reaction or electron meaning.
    </FieldDescription>
    <div className="flex flex-wrap gap-2">
      <Button type="submit" variant="outline" size="sm" disabled={editor.busy || unchanged}>Apply arrow</Button>
      <Button type="button" variant="outline" size="sm" disabled={editor.busy || stored === null} onClick={() => submit(null)}>Use default appearance</Button>
    </div>
  </form>
}

function ChoiceSelect<T extends string>({ id, label, labels, choices, value, disabled, onChoose }: {
  id: string
  label: string
  labels: Record<T, string>
  choices: readonly T[]
  value: T
  disabled: boolean
  onChoose: (value: T) => void
}) {
  return (
    <Field data-disabled={disabled || undefined}>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Select items={labels} value={value} disabled={disabled} onValueChange={(next) => {
        const chosen = choices.find((choice) => choice === next)
        if (chosen) onChoose(chosen)
      }}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {choices.map((choice) => <SelectItem key={choice} value={choice}>{labels[choice]}</SelectItem>)}
          </SelectGroup>
        </SelectContent>
      </Select>
    </Field>
  )
}
