import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { parseGraphicColor } from '@/editor/graphic-style'
import type { useComposition } from '@/hooks/use-composition'

interface GraphicColorFieldProps {
  id: string
  text: string
  onChange: (text: string) => void
  disabled: boolean
  composition: ReturnType<typeof useComposition>['handlers']
  description: string
  error: string
}

/** The optional #RRGGBB colour input of an object form; blank is valid, an unparsable text shows the error. */
export function GraphicColorField({ id, text, onChange, disabled, composition, description, error }: GraphicColorFieldProps) {
  const invalid = parseGraphicColor(text) === undefined
  return (
    <Field data-invalid={invalid}>
      <FieldLabel htmlFor={`${id}-color`}>Color</FieldLabel>
      <Input id={`${id}-color`} value={text} placeholder="Theme foreground" disabled={disabled} aria-invalid={invalid} aria-describedby={`${id}-color-help`}
        {...composition} onChange={(event) => onChange(event.target.value)} />
      <FieldDescription id={`${id}-color-help`}>{description}</FieldDescription>
      {invalid && <FieldError role="alert">{error}</FieldError>}
    </Field>
  )
}
