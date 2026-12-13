import { useId, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field'
import { GraphicColorField } from '@/components/graphic-color-field'
import { Input } from '@/components/ui/input'
import { GEOMETRY_KIND_LABELS, GEOMETRY_VALUE_DESCRIPTIONS, GEOMETRY_VALUE_LABELS, GEOMETRY_VALUE_MESSAGES, geometryTakesValue, parseGeometryValue, type GeometryObject } from '@/editor/geometry-creation'
import { geometryEditCommands, geometryUpdateCommand, type GeometryEdit } from '@/editor/geometry-edit'
import { geometryBasisText, geometryRowText } from '@/editor/geometry-display'
import { parseGraphicColor } from '@/editor/graphic-style'
import { soleSelectedObject } from '@/editor/sole-selection'
import { useComposition } from '@/hooks/use-composition'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import { useGeometryInspection } from '@/hooks/use-geometry-inspection'
import type { DocumentView } from '@/lib/document-contract'

/** The geometry form when exactly one selected item is a geometry object; otherwise nothing. */
export function GeometryPanel({ document, editor }: { document: DocumentView; editor: DocumentEditor }) {
  const object = soleSelectedObject(document, editor.selection, 'geometry')
  return object ? <GeometryForm key={`${document.id}:${object.id}:${object.value}:${object.color}`} document={document} object={object} editor={editor} /> : null
}

/**
 * The colour, and the value of a point_at kind, of one geometry object. Apply sends one update_geometry that names only the changed
 * keys, built from the press-time document, revision and object. The 2D and 3D rows are read-only and come from the service.
 */
function GeometryForm({ document, object, editor }: { document: DocumentView; object: GeometryObject; editor: DocumentEditor }) {
  const id = useId()
  const kind = object.geometry
  const pointAt = geometryTakesValue(kind) ? kind : null
  const [valueText, setValueText] = useState(object.value === null ? '' : String(object.value))
  const [colorText, setColorText] = useState(object.color ?? '')
  const { composing, handlers: composition } = useComposition()
  const live = useGeometryInspection({ document, objectId: object.id, serviceGeneration: editor.serviceGeneration, inspect: editor.inspectGeometry })
  const value = pointAt === null ? null : parseGeometryValue(pointAt, valueText)
  const color = parseGraphicColor(colorText)
  const valid = color !== undefined && (pointAt === null || value !== null)
  const canApply = valid && geometryUpdateCommand(object, value, color) !== null
  const locked = editor.busy || composing
  function submit() {
    if (locked || !canApply || color === undefined) return
    const edit: GeometryEdit = { documentId: document.id, revision: document.revision, object, value, color }
    void editor.apply((latest) => geometryEditCommands(latest, edit))
  }
  return <form aria-label={`Geometry ${object.id}`} className="flex flex-col gap-2" onSubmit={(event) => {
    event.preventDefault()
    submit()
  }}>
    <p className="text-xs">Kind: {GEOMETRY_KIND_LABELS[kind]}.</p>
    <p className="text-xs">Bases: {geometryBasisText(object.basis)}.</p>
    <dl aria-label="Live values" className="grid grid-cols-[auto_1fr] gap-x-2 text-xs">
      <dt>2D</dt>
      <dd data-testid="geometry-d2">{geometryRowText(live, 'd2')}</dd>
      <dt>3D</dt>
      <dd data-testid="geometry-d3">{geometryRowText(live, 'd3')}</dd>
    </dl>
    {live.kind === 'failed' && <p className="text-xs text-muted-foreground">{live.message}</p>}
    <FieldGroup>
      {pointAt !== null && (
        <Field data-invalid={value === null}>
          <FieldLabel htmlFor={`${id}-value`}>{GEOMETRY_VALUE_LABELS[pointAt]}</FieldLabel>
          <Input id={`${id}-value`} value={valueText} inputMode="decimal" disabled={editor.busy} aria-invalid={value === null} aria-describedby={`${id}-value-help`}
            {...composition} onChange={(event) => setValueText(event.target.value)} />
          <FieldDescription id={`${id}-value-help`}>{GEOMETRY_VALUE_DESCRIPTIONS[pointAt]}</FieldDescription>
          {value === null && <FieldError role="alert">{GEOMETRY_VALUE_MESSAGES[pointAt]}</FieldError>}
        </Field>
      )}
      <GraphicColorField id={id} text={colorText} onChange={setColorText} disabled={editor.busy} composition={composition}
        description="Blank follows the theme foreground (black in exports). Use opaque sRGB #RRGGBB with uppercase hex digits."
        error="Enter #RRGGBB with uppercase hex digits, or leave the colour blank." />
    </FieldGroup>
    <FieldDescription>2D values are in pt from the drawing; 3D values are in angstrom from stored 3D coordinates. The service evaluates them live and stores none. No chemical meaning.</FieldDescription>
    <Button type="submit" variant="outline" size="sm" disabled={locked || !canApply}>Apply</Button>
  </form>
}
