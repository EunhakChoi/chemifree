import { useId, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field'
import { GraphicColorField } from '@/components/graphic-color-field'
import { Input } from '@/components/ui/input'
import { geometryBasisText } from '@/editor/geometry-display'
import { parseGraphicColor } from '@/editor/graphic-style'
import { MEASUREMENT_KIND_LABELS } from '@/editor/measurement-creation'
import { measurementInspectionView, measurementRowText } from '@/editor/measurement-display'
import { LABEL_OFFSET_DESCRIPTION, LABEL_OFFSET_MESSAGE, measurementEditCommands, measurementUpdateCommand, parseLabelOffset, type MeasurementEdit, type MeasurementObject } from '@/editor/measurement-edit'
import { soleSelectedObject } from '@/editor/sole-selection'
import { useComposition } from '@/hooks/use-composition'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import { useGeometryInspectionOutcome } from '@/hooks/use-geometry-inspection'
import type { DocumentView } from '@/lib/document-contract'

/** The measurement form when exactly one selected item is a measurement; otherwise nothing. */
export function MeasurementPanel({ document, editor }: { document: DocumentView; editor: DocumentEditor }) {
  const object = soleSelectedObject(document, editor.selection, 'measurement')
  return object ? <MeasurementForm key={`${document.id}:${object.id}:${object.label_offset.dx}:${object.label_offset.dy}:${object.color}`} document={document} object={object} editor={editor} /> : null
}

/**
 * The label offset and colour of one measurement. Apply sends one update_measurement that names only the changed keys, built
 * from the press-time document, revision and object. The kind and bases are read-only, and the 3D and 2D rows come from the service.
 */
function MeasurementForm({ document, object, editor }: { document: DocumentView; object: MeasurementObject; editor: DocumentEditor }) {
  const id = useId()
  const [dxText, setDxText] = useState(String(object.label_offset.dx))
  const [dyText, setDyText] = useState(String(object.label_offset.dy))
  const [colorText, setColorText] = useState(object.color ?? '')
  const { composing, handlers: composition } = useComposition()
  const outcome = useGeometryInspectionOutcome({ document, objectId: object.id, serviceGeneration: editor.serviceGeneration, inspect: editor.inspectGeometry })
  const live = measurementInspectionView(document, object.id, editor.serviceGeneration, outcome)
  const dx = parseLabelOffset(dxText)
  const dy = parseLabelOffset(dyText)
  const offsetFields = [
    { axis: 'dx', text: dxText, value: dx, setText: setDxText },
    { axis: 'dy', text: dyText, value: dy, setText: setDyText },
  ]
  const color = parseGraphicColor(colorText)
  const valid = dx !== null && dy !== null && color !== undefined
  const canApply = valid && measurementUpdateCommand(object, { dx, dy }, color) !== null
  const locked = editor.busy || composing
  function submit() {
    if (locked || !canApply || dx === null || dy === null || color === undefined) return
    const edit: MeasurementEdit = { documentId: document.id, revision: document.revision, object, labelOffset: { dx, dy }, color }
    void editor.apply((latest) => measurementEditCommands(latest, edit))
  }
  return <form aria-label={`Measurement ${object.id}`} className="flex flex-col gap-2" onSubmit={(event) => {
    event.preventDefault()
    submit()
  }}>
    <p className="text-xs">Kind: {MEASUREMENT_KIND_LABELS[object.measurement]}.</p>
    <p className="text-xs">Bases: {geometryBasisText(object.basis)}.</p>
    <dl aria-label="Live values" className="grid grid-cols-[auto_1fr] gap-x-2 text-xs">
      <dt>3D</dt>
      <dd data-testid="measurement-d3">{measurementRowText(live, 'd3')}</dd>
      <dt>2D</dt>
      <dd data-testid="measurement-d2">{measurementRowText(live, 'd2')}</dd>
    </dl>
    {live.kind === 'failed' && <p className="text-xs text-muted-foreground">{live.message}</p>}
    <FieldGroup>
      {offsetFields.map(({ axis, text, value, setText }) => (
        <Field key={axis} data-disabled={editor.busy || undefined} data-invalid={value === null}>
          <FieldLabel htmlFor={`${id}-${axis}`}>Label offset {axis}</FieldLabel>
          <Input id={`${id}-${axis}`} value={text} inputMode="decimal" disabled={editor.busy} aria-invalid={value === null} aria-describedby={`${id}-${axis}-help`}
            {...composition} onChange={(event) => setText(event.target.value)} />
          <FieldDescription id={`${id}-${axis}-help`}>{LABEL_OFFSET_DESCRIPTION}</FieldDescription>
          {value === null && <FieldError role="alert">{LABEL_OFFSET_MESSAGE}</FieldError>}
        </Field>
      ))}
      <GraphicColorField id={id} text={colorText} onChange={setColorText} disabled={editor.busy} composition={composition}
        description="Blank follows the theme foreground (black in exports). Use opaque sRGB #RRGGBB with uppercase hex digits."
        error="Enter #RRGGBB with uppercase hex digits, or leave the colour blank." />
    </FieldGroup>
    <FieldDescription>3D values come from stored 3D coordinates; 2D values come from the drawing, with distances scaled by the bond length. The service evaluates them live and stores none. A measurement is an annotation, not a constraint.</FieldDescription>
    <Button type="submit" variant="outline" size="sm" disabled={locked || !canApply}>Apply</Button>
  </form>
}
