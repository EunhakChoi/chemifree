import { useId, useState } from 'react'
import { ChoiceSelect } from '@/components/choice-select'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldGroup, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { effectiveGraphicStyle, graphicStyleCommands, graphicTakesFill, parseGraphicColor, sameGraphicStyle } from '@/editor/graphic-style'
import type { GraphicObject } from '@/editor/graphic-points'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { DocumentView } from '@/lib/document-contract'
import { GRAPHIC_DASHES, type GraphicDash, type GraphicStyle } from '@/lib/document-contract/model'

const DASH_LABELS: Record<GraphicDash, string> = { solid: 'Solid', dashed: 'Dashed', dotted: 'Dotted' }

/** Set the stroke colour, dash and fill of one selected graphic (CONTRACT.md set_graphic_style). Appearance only. */
export function GraphicStyleForm({ document, graphic, editor }: { document: DocumentView; graphic: GraphicObject; editor: DocumentEditor }) {
  const id = useId()
  const shown = effectiveGraphicStyle(graphic)
  const [colorText, setColorText] = useState(shown.color ?? '')
  const [fillText, setFillText] = useState(shown.fill ?? '')
  const [dash, setDash] = useState<GraphicDash>(shown.dash)
  const [composing, setComposing] = useState(false)
  const takesFill = graphicTakesFill(graphic)
  const color = parseGraphicColor(colorText)
  const fill = takesFill ? parseGraphicColor(fillText) : null
  const stored = graphic.style ?? null
  const draft: GraphicStyle | null = color !== undefined && fill !== undefined ? { color, dash, fill } : null
  const unchanged = draft !== null && sameGraphicStyle(draft, stored)
  function submit(style: GraphicStyle | null) {
    if (editor.busy || composing) return
    const edit = { documentId: document.id, revision: document.revision, graphic, style }
    void editor.apply((latest) => graphicStyleCommands(latest, edit))
  }
  const colorField = (key: string, label: string, text: string, invalid: boolean, setText: (text: string) => void, placeholder: string, help: string) => {
    return <Field data-invalid={invalid}>
      <FieldLabel htmlFor={`${id}-${key}`}>{label}</FieldLabel>
      <Input id={`${id}-${key}`} value={text} placeholder={placeholder} disabled={editor.busy} aria-invalid={invalid} aria-describedby={`${id}-${key}-help`}
        onCompositionStart={() => setComposing(true)} onCompositionEnd={() => setComposing(false)} onChange={(event) => setText(event.target.value)} />
      <FieldDescription id={`${id}-${key}-help`}>{help}</FieldDescription>
    </Field>
  }
  return <form aria-label={`Graphic style at ${graphic.id}`} className="flex flex-col gap-2" onSubmit={(event) => {
    event.preventDefault()
    if (draft !== null && !unchanged) submit(draft)
  }}>
    <FieldGroup>
      {colorField('color', 'Stroke color', colorText, color === undefined, setColorText, 'Theme foreground',
        'Blank follows the theme foreground (black in exports). Use opaque sRGB #RRGGBB with uppercase hex digits; arrow heads take the same color.')}
      <ChoiceSelect id={`${id}-dash`} label="Dash" labels={DASH_LABELS} choices={GRAPHIC_DASHES} value={dash} disabled={editor.busy} onChoose={setDash} />
      {takesFill && colorField('fill', 'Fill color', fillText, fill === undefined, setFillText, 'No fill',
        'Blank leaves the inside unpainted. A fill is not a click target: select the shape by its outline.')}
    </FieldGroup>
    <FieldDescription>Dashes scale with the line width; arrow heads stay solid. Default style (theme color, solid, no fill) is {stored === null ? 'in use' : 'not in use'}.</FieldDescription>
    <div className="flex flex-wrap gap-2">
      <Button type="submit" variant="outline" size="sm" disabled={editor.busy || composing || draft === null || unchanged}>Apply style</Button>
      <Button type="button" variant="outline" size="sm" disabled={editor.busy || composing || stored === null} onClick={() => submit(null)}>Use default style</Button>
    </div>
  </form>
}
