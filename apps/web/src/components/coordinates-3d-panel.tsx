import { useId, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { COORDINATES_3D_DESCRIPTION, COORDINATES_3D_MESSAGE, COORDINATE_3D_AXES, coordinates3dCommands, coordinates3dEdit, coordinates3dEqual, coordinates3dFromParsed, coordinates3dStatus, coordinates3dTexts, parseCoordinate3d } from '@/editor/coordinates-3d-edit'
import { useComposition } from '@/hooks/use-composition'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { AtomView, Coordinates3d, DocumentView } from '@/lib/document-contract'

/** The read-only 3D status line of the first placement (P37 S1c); nothing when the drawing has no atoms. */
export function Coordinates3dStatus({ document }: { document: DocumentView }) {
  const text = coordinates3dStatus(document)
  return text === null ? null : <p data-testid="coordinates-3d-status" className="text-xs leading-relaxed text-muted-foreground">{text}</p>
}

/** The stored 3D coordinates form of the one selected atom; nothing when the drawing has no placement. Storage and edit only: no viewer, no generation. */
export function Coordinates3dPanel({ document, atom, editor }: { document: DocumentView; atom: AtomView; editor: DocumentEditor }) {
  if (document.scene?.instances[0] === undefined) return null
  return <Coordinates3dForm key={`${document.id}:${atom.id}:${JSON.stringify(atom.xyz ?? null)}:${editor.serviceGeneration}`} document={document} atom={atom} editor={editor} />
}

function Coordinates3dForm({ document, atom, editor }: { document: DocumentView; atom: AtomView; editor: DocumentEditor }) {
  const id = useId()
  const [texts, setTexts] = useState(() => coordinates3dTexts(atom.xyz))
  const { composing, handlers: composition } = useComposition()
  const parsed = texts.map(parseCoordinate3d)
  const xyz = coordinates3dFromParsed(parsed)
  const stored = atom.xyz ?? null
  const valid = xyz !== null
  const canApply = valid && !coordinates3dEqual(stored, xyz)
  const locked = editor.busy || composing
  function submit(next: Coordinates3d | null) {
    if (locked) return
    const edit = coordinates3dEdit(document, atom, next)
    if (edit === null) return
    void editor.apply((latest) => coordinates3dCommands(latest, edit))
  }
  return <form aria-label={`3D coordinates of ${atom.id}`} className="flex min-w-0 flex-col gap-2" onSubmit={(event) => {
    event.preventDefault()
    if (xyz !== null && canApply) submit(xyz)
  }}>
    <h4 className="text-sm font-medium">3D coordinates of {atom.id}</h4>
    <FieldGroup>
      {texts.map((text, index) => {
        const invalid = parsed[index] === null
        return <Field key={COORDINATE_3D_AXES[index]} data-disabled={editor.busy} data-invalid={invalid}>
          <FieldLabel htmlFor={`${id}-${index}`}>{COORDINATE_3D_AXES[index]}</FieldLabel>
          <Input id={`${id}-${index}`} value={text} inputMode="decimal" disabled={editor.busy} aria-invalid={invalid} aria-describedby={`${id}-help`}
            {...composition} onChange={(event) => {
              const value = event.target.value
              setTexts((current) => current.map((entry, at) => at === index ? value : entry))
            }} />
        </Field>
      })}
    </FieldGroup>
    <FieldDescription id={`${id}-help`}>{COORDINATES_3D_DESCRIPTION}</FieldDescription>
    {!valid && <FieldError role="alert">{COORDINATES_3D_MESSAGE}</FieldError>}
    <div className="flex flex-wrap gap-2">
      <Button type="submit" variant="outline" size="sm" disabled={locked || !canApply}>Apply</Button>
      <Button type="button" variant="outline" size="sm" disabled={locked || stored === null} onClick={() => submit(null)}>Clear</Button>
    </div>
  </form>
}
