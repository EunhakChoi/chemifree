import { useId, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { parseGraphicColor } from '@/editor/graphic-style'
import { parseRotationDegrees } from '@/editor/selection-rotation'
import { symbolKindLabel } from '@/editor/symbol-creation'
import { rotatedSymbolAngle, symbolAppearanceUnchanged, symbolEditCommands, type SymbolEdit, type SymbolObject } from '@/editor/symbol-edit'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { DocumentView } from '@/lib/document-contract'

/** The symbol form when exactly one selected item is a symbol; otherwise nothing (CONTRACT.md "Scientific symbols (P36 S3a)"). */
export function SymbolPanel({ document, editor }: { document: DocumentView; editor: DocumentEditor }) {
  const chosen = document.scene?.objects?.filter((object) => editor.selection.has(object.id)) ?? []
  const symbol = editor.selection.size === 1 && chosen.length === 1 && chosen[0].kind === 'symbol' ? chosen[0] : null
  return symbol ? <SymbolForm key={`${document.id}:${symbol.id}:${symbol.angle_deg}:${symbol.color}`} document={document} symbol={symbol} editor={editor} /> : null
}

/** Set the angle and colour of one selected symbol through update_symbol. The kind is fixed. Appearance only. */
function SymbolForm({ document, symbol, editor }: { document: DocumentView; symbol: SymbolObject; editor: DocumentEditor }) {
  const id = useId()
  const [angleText, setAngleText] = useState(String(symbol.angle_deg))
  const [colorText, setColorText] = useState(symbol.color ?? '')
  const [composing, setComposing] = useState(false)
  const angle = parseRotationDegrees(angleText)
  const color = parseGraphicColor(colorText)
  const valid = angle !== null && color !== undefined
  const canApply = valid && !symbolAppearanceUnchanged(symbol, angle, color)
  const locked = editor.busy || composing
  const isDefault = symbol.angle_deg === 0 && symbol.color === null
  function submit(nextAngle: number, nextColor: string | null) {
    if (locked) return
    const edit: SymbolEdit = { documentId: document.id, revision: document.revision, symbol, angle: nextAngle, color: nextColor }
    void editor.apply((latest) => symbolEditCommands(latest, edit))
  }
  return <form aria-label={`Symbol at ${symbol.id}`} className="flex flex-col gap-2" onSubmit={(event) => {
    event.preventDefault()
    if (canApply) submit(angle, color)
  }}>
    <p className="text-xs">Kind: {symbolKindLabel(symbol.symbol)}. The kind is fixed: delete the symbol and place another to change it.</p>
    <FieldGroup>
      <Field data-invalid={angle === null}>
        <FieldLabel htmlFor={`${id}-angle`}>Angle</FieldLabel>
        <Input id={`${id}-angle`} value={angleText} inputMode="decimal" disabled={editor.busy} aria-invalid={angle === null} aria-describedby={`${id}-angle-help`}
          onCompositionStart={() => setComposing(true)} onCompositionEnd={() => setComposing(false)} onChange={(event) => setAngleText(event.target.value)} />
        <FieldDescription id={`${id}-angle-help`}>Degrees, clockwise. Any finite number; the stored angle is kept in 0 to 360.</FieldDescription>
      </Field>
      <div className="flex flex-wrap gap-2">
        <Button type="button" variant="outline" size="sm" disabled={locked} onClick={() => submit(rotatedSymbolAngle(symbol, 90), symbol.color)}>+90</Button>
        <Button type="button" variant="outline" size="sm" disabled={locked} onClick={() => submit(rotatedSymbolAngle(symbol, -90), symbol.color)}>-90</Button>
      </div>
      <Field data-invalid={color === undefined}>
        <FieldLabel htmlFor={`${id}-color`}>Color</FieldLabel>
        <Input id={`${id}-color`} value={colorText} placeholder="Theme foreground" disabled={editor.busy} aria-invalid={color === undefined} aria-describedby={`${id}-color-help`}
          onCompositionStart={() => setComposing(true)} onCompositionEnd={() => setComposing(false)} onChange={(event) => setColorText(event.target.value)} />
        <FieldDescription id={`${id}-color-help`}>Blank follows the theme foreground (black in exports). Use opaque sRGB #RRGGBB with uppercase hex digits.</FieldDescription>
        {color === undefined && <FieldError role="alert">Enter #RRGGBB with uppercase hex digits, or leave the colour blank.</FieldError>}
      </Field>
    </FieldGroup>
    <FieldDescription>Appearance only: a symbol has no chemical meaning. A plus never changes a charge and a dot never adds a radical.</FieldDescription>
    <div className="flex flex-wrap gap-2">
      <Button type="submit" variant="outline" size="sm" disabled={locked || !canApply}>Apply</Button>
      <Button type="button" variant="outline" size="sm" disabled={locked || isDefault} onClick={() => submit(0, null)}>Use default</Button>
    </div>
  </form>
}
