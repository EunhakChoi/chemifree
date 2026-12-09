import { useId, useState } from 'react'
import { ChoiceSelect } from '@/components/choice-select'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { parseGraphicColor } from '@/editor/graphic-style'
import { ORBITAL_FILL_LABELS, ORBITAL_KIND_LABELS, orbitalFillChoices } from '@/editor/orbital-creation'
import { DEFAULT_ORBITAL_APPEARANCE, ORBITAL_SIZE_MESSAGE, orbitalAppearanceUnchanged, orbitalEditCommands, orbitalIsDefault, parseOrbitalSize, rotatedOrbitalAppearance, type OrbitalAppearance, type OrbitalEdit, type OrbitalObject } from '@/editor/orbital-edit'
import { parseRotationDegrees } from '@/editor/selection-rotation'
import { soleSelectedObject } from '@/editor/sole-selection'
import { useComposition } from '@/hooks/use-composition'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { DocumentView } from '@/lib/document-contract'
import type { OrbitalFill } from '@/lib/document-contract/model'

/** The orbital form when exactly one selected item is an orbital; otherwise nothing (CONTRACT.md "Orbitals (P36 S4a)"). */
export function OrbitalPanel({ document, editor }: { document: DocumentView; editor: DocumentEditor }) {
  const orbital = soleSelectedObject(document, editor.selection, 'orbital')
  return orbital ? <OrbitalForm key={`${document.id}:${orbital.id}:${orbital.size}:${orbital.angle_deg}:${orbital.fill}:${orbital.color}`} document={document} orbital={orbital} editor={editor} /> : null
}

/** Set the size, angle, fill and colour of one selected orbital through update_orbital. The kind is fixed. Appearance only. */
function OrbitalForm({ document, orbital, editor }: { document: DocumentView; orbital: OrbitalObject; editor: DocumentEditor }) {
  const id = useId()
  const [sizeText, setSizeText] = useState(String(orbital.size))
  const [angleText, setAngleText] = useState(String(orbital.angle_deg))
  const [fill, setFill] = useState<OrbitalFill>(orbital.fill)
  const [colorText, setColorText] = useState(orbital.color ?? '')
  const { composing, handlers: composition } = useComposition()
  const size = parseOrbitalSize(sizeText)
  const angle = parseRotationDegrees(angleText)
  const color = parseGraphicColor(colorText)
  const valid = size !== null && angle !== null && color !== undefined
  const canApply = valid && !orbitalAppearanceUnchanged(orbital, { size, angle, fill, color })
  const locked = editor.busy || composing
  const isDefault = orbitalIsDefault(orbital)
  function submit(next: OrbitalAppearance) {
    if (locked) return
    const edit: OrbitalEdit = { documentId: document.id, revision: document.revision, orbital, ...next }
    void editor.apply((latest) => orbitalEditCommands(latest, edit))
  }
  return <form aria-label={`Orbital at ${orbital.id}`} className="flex flex-col gap-2" onSubmit={(event) => {
    event.preventDefault()
    if (canApply) submit({ size, angle, fill, color })
  }}>
    <p className="text-xs">Kind: {ORBITAL_KIND_LABELS[orbital.orbital]}. The kind is fixed: delete the orbital and place another to change it.</p>
    <FieldGroup>
      <Field data-invalid={size === null}>
        <FieldLabel htmlFor={`${id}-size`}>Size</FieldLabel>
        <Input id={`${id}-size`} value={sizeText} inputMode="decimal" disabled={editor.busy} aria-invalid={size === null} aria-describedby={`${id}-size-help`}
          {...composition} onChange={(event) => setSizeText(event.target.value)} />
        <FieldDescription id={`${id}-size-help`}>Lobe length in pt, from 4 to 200.</FieldDescription>
        {size === null && <FieldError role="alert">{ORBITAL_SIZE_MESSAGE}</FieldError>}
      </Field>
      <Field data-invalid={angle === null}>
        <FieldLabel htmlFor={`${id}-angle`}>Angle</FieldLabel>
        <Input id={`${id}-angle`} value={angleText} inputMode="decimal" disabled={editor.busy} aria-invalid={angle === null} aria-describedby={`${id}-angle-help`}
          {...composition} onChange={(event) => setAngleText(event.target.value)} />
        <FieldDescription id={`${id}-angle-help`}>Degrees, clockwise. Any finite number; the stored angle is kept in 0 to 360.</FieldDescription>
      </Field>
      <div className="flex flex-wrap gap-2">
        <Button type="button" variant="outline" size="sm" disabled={locked} onClick={() => submit(rotatedOrbitalAppearance(orbital, 90))}>+90</Button>
        <Button type="button" variant="outline" size="sm" disabled={locked} onClick={() => submit(rotatedOrbitalAppearance(orbital, -90))}>-90</Button>
      </div>
      <ChoiceSelect id={`${id}-fill`} label="Fill" labels={ORBITAL_FILL_LABELS} choices={orbitalFillChoices(orbital.orbital)} value={fill} disabled={editor.busy} onChoose={setFill} />
      <Field data-invalid={color === undefined}>
        <FieldLabel htmlFor={`${id}-color`}>Color</FieldLabel>
        <Input id={`${id}-color`} value={colorText} placeholder="Theme foreground" disabled={editor.busy} aria-invalid={color === undefined} aria-describedby={`${id}-color-help`}
          {...composition} onChange={(event) => setColorText(event.target.value)} />
        <FieldDescription id={`${id}-color-help`}>Blank follows the theme foreground (black in exports). Use opaque sRGB #RRGGBB with uppercase hex digits.</FieldDescription>
        {color === undefined && <FieldError role="alert">Enter #RRGGBB with uppercase hex digits, or leave the colour blank.</FieldError>}
      </Field>
    </FieldGroup>
    <FieldDescription>Appearance only: an orbital has no chemical meaning and is not attached to an atom.</FieldDescription>
    <div className="flex flex-wrap gap-2">
      <Button type="submit" variant="outline" size="sm" disabled={locked || !canApply}>Apply</Button>
      <Button type="button" variant="outline" size="sm" disabled={locked || isDefault} onClick={() => submit(DEFAULT_ORBITAL_APPEARANCE)}>Use default</Button>
    </div>
  </form>
}
