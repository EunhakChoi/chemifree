import { useId, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { DEFAULT_GEOMETRY_VALUE_TEXT, GEOMETRY_ADD_ACTIONS, GEOMETRY_ADD_DESCRIPTION, GEOMETRY_VALUE_DESCRIPTIONS, GEOMETRY_VALUE_LABELS, GEOMETRY_VALUE_MESSAGES, geometryAddCommands, geometryAddPress, geometryAddReason, geometryTakesValue, parseGeometryValue, type PointAtKind } from '@/editor/geometry-creation'
import { useComposition } from '@/hooks/use-composition'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { DocumentView } from '@/lib/document-contract'
import type { GeometryKind } from '@/lib/document-contract/model'

/** The two value fields, in display order. */
const VALUE_KINDS: readonly PointAtKind[] = ['point_at_distance', 'point_at_fraction']

/**
 * The Geometry card: one button per geometry kind, each sending one add_geometry built from the selection in its order
 * (CONTRACT.md "Geometry objects (P37 S2a1)"). A disabled button gives its reason as a title and in the list below the
 * buttons, because disabled buttons receive no pointer events. The card draws nothing; the canvas shows the new object when
 * the edit lands.
 */
export function GeometryAddCard({ document, editor, selected, activePlacement }: { document: DocumentView; editor: DocumentEditor; selected: readonly string[]; activePlacement: string | null }) {
  const id = useId()
  const [texts, setTexts] = useState<Record<PointAtKind, string>>({ ...DEFAULT_GEOMETRY_VALUE_TEXT })
  const { composing, handlers: composition } = useComposition()
  const locked = editor.busy || composing
  const values: Record<PointAtKind, number | null> = {
    point_at_distance: parseGeometryValue('point_at_distance', texts.point_at_distance),
    point_at_fraction: parseGeometryValue('point_at_fraction', texts.point_at_fraction),
  }
  // A kind without a value sends none, so its value is null whatever the text fields hold.
  const valueFor = (kind: GeometryKind) => (geometryTakesValue(kind) ? values[kind] : null)
  const actions = GEOMETRY_ADD_ACTIONS.map((action) => ({ ...action, reason: geometryAddReason(document, selected, activePlacement, action.kind, valueFor(action.kind)) }))
  const anyUnavailable = actions.some((action) => action.reason !== null)
  // The press is planned from the document shown now. editor.apply re-plans it from the latest document and sends nothing
  // when the revision or the basis has changed.
  const add = (kind: GeometryKind) => {
    if (locked) return
    const press = geometryAddPress(document, selected, activePlacement, kind, valueFor(kind))
    if (press) void editor.apply((latest) => geometryAddCommands(latest, press))
  }
  return (
    <section aria-labelledby={`${id}-heading`} className="flex flex-col gap-2 rounded-md border p-2">
      <h4 id={`${id}-heading`} className="text-sm font-medium">Geometry</h4>
      <p className="text-xs text-muted-foreground">{GEOMETRY_ADD_DESCRIPTION}</p>
      <FieldGroup>
        {VALUE_KINDS.map((kind) => (
          <Field key={kind} data-invalid={values[kind] === null}>
            <FieldLabel htmlFor={`${id}-${kind}`}>{GEOMETRY_VALUE_LABELS[kind]}</FieldLabel>
            <Input id={`${id}-${kind}`} value={texts[kind]} inputMode="decimal" disabled={editor.busy} aria-invalid={values[kind] === null} aria-describedby={`${id}-${kind}-help`}
              {...composition} onChange={(event) => {
                const text = event.target.value
                setTexts((current) => ({ ...current, [kind]: text }))
              }} />
            <FieldDescription id={`${id}-${kind}-help`}>{GEOMETRY_VALUE_DESCRIPTIONS[kind]}</FieldDescription>
            {values[kind] === null && <FieldError role="alert">{GEOMETRY_VALUE_MESSAGES[kind]}</FieldError>}
          </Field>
        ))}
      </FieldGroup>
      <div role="group" aria-label="Add geometry" className="flex flex-wrap gap-1">
        {actions.map(({ kind, label, reason }) => (
          <Button key={kind} type="button" size="sm" variant="outline" title={reason ?? undefined} disabled={locked || reason !== null} onClick={() => add(kind)}>{label}</Button>
        ))}
      </div>
      {anyUnavailable && (
        <ul aria-label="Unavailable geometry actions" className="flex flex-col gap-0.5 text-xs text-muted-foreground">
          {actions.map(({ kind, label, reason }) => reason === null ? null : <li key={kind}>{label}: {reason}</li>)}
        </ul>
      )}
    </section>
  )
}
