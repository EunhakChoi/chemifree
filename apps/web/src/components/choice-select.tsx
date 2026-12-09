import { Field, FieldLabel } from '@/components/ui/field'
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'

/** One of a closed set of values, chosen from a full-width select; `labels` names each choice. */
export function ChoiceSelect<T extends string>({ id, label, labels, choices, value, disabled, onChoose }: {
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
