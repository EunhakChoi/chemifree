import { useId, useRef, useState, type ReactNode } from 'react'

import { blurOnEnter, LengthInput } from '@/components/style-settings'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Field, FieldError, FieldGroup, FieldLabel, FieldLegend, FieldSet, FieldTitle } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import {
  PAGE_PRESET_NAMES,
  defaultPageSetup,
  drawingIsEmpty,
  pageSetupInput,
  typedCount,
  typedLength,
  withCount,
  withLength,
  withOrientation,
  withPreset,
  type PageCountField,
  type PageLengthField,
} from '@/editor/page-setup'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import {
  settingsOf,
  type ApiError,
  type DisplayUnit,
  type DocumentView,
  type PagePreset,
  type PageSetupInput,
  type RenderScene,
} from '@/lib/document-contract'

const PRESETS: readonly PagePreset[] = ['a4', 'letter', 'custom']

/** A field whose typed text the card has refused; the mark stays until a valid value is committed. */
type InvalidField = PageLengthField | PageCountField
const NO_INVALID: ReadonlySet<InvalidField> = new Set()

/**
 * The Pages switch and the setup of an open drawing: equal page cells laid over the one canvas. Each change is one
 * `set_page_setup` edit built from the latest document. `children` (the page list) shows while a setup exists. Print
 * (PDF), shown with or without a setup, downloads the Export card's region as a PDF through the Export card (`onPrint`).
 */
export function PageSetupCard({ document, editor, children, onPrint }: { document: DocumentView; editor: DocumentEditor; children?: ReactNode; onPrint?: () => void }) {
  const titleId = useId()
  const switchId = useId()
  const setup = document.page_setup ?? null
  const unit = settingsOf(document).display_unit
  const sizeLocked = setup?.preset !== 'custom'
  const [failure, setFailure] = useState<ApiError | null>(null)
  const [turningOn, setTurningOn] = useState(false)
  const [invalid, setInvalid] = useState<ReadonlySet<InvalidField>>(NO_INVALID)

  /** Sends `change` of the latest setup as one edit. A refusal is shown in this card, not on the page. */
  function send(change: (input: PageSetupInput) => PageSetupInput): Promise<void> {
    setFailure(null)
    return editor.setPageSetup((latest) => {
      if (!latest.page_setup) return undefined
      const current = pageSetupInput(latest.page_setup)
      const next = change(current)
      // An edit equal to the latest setup sends nothing; the setup holds plain numbers and strings only.
      return JSON.stringify(next) === JSON.stringify(current) ? undefined : next
    }, setFailure)
  }

  function markInvalid(field: InvalidField, isInvalid: boolean) {
    setInvalid((current) => {
      if (current.has(field) === isInvalid) return current
      const next = new Set(current)
      if (isInvalid) next.add(field)
      else next.delete(field)
      return next
    })
  }

  const commitLength = (field: PageLengthField) => (text: string, initial: number, typedUnit: DisplayUnit): Promise<void> => {
    const typed = typedLength(text, initial, typedUnit)
    markInvalid(field, typed.kind === 'invalid')
    if (typed.kind === 'invalid') return Promise.resolve()
    // A value typed back to what was shown is still sent: an earlier edit of this field may be pending, and the
    // queue builds from the latest setup, so the last typed value wins (an identical setup is a service no-op).
    return send((input) => withLength(input, field, typed.kind === 'set' ? typed.pt : initial))
  }

  const commitCount = (field: PageCountField) => (text: string, current: number): Promise<void> => {
    const typed = typedCount(text, current)
    markInvalid(field, typed.kind === 'invalid')
    if (typed.kind === 'invalid') return Promise.resolve()
    return send((input) => withCount(input, field, typed.kind === 'set' ? typed.value : current))
  }

  async function turnOn() {
    setTurningOn(true)
    setFailure(null)
    setInvalid(NO_INVALID)
    try {
      let viewBox: RenderScene['viewBox'] | null = null
      if (!drawingIsEmpty(document)) {
        try {
          viewBox = (await editor.renderScene(document.id)).viewBox
        } catch {
          // Without a layout the origin stays (0, 0), a valid setup; the failed layout request is not shown as a refusal.
        }
      }
      // The read above is not queued, so another drawing may be on screen when this edit runs; only the drawing the
      // switch was turned on for gets the setup.
      await editor.setPageSetup((latest) => (latest.id !== document.id || latest.page_setup ? undefined : defaultPageSetup(viewBox, drawingIsEmpty(latest))), setFailure)
    } finally {
      setTurningOn(false)
    }
  }

  function turnOff() {
    setFailure(null)
    setInvalid(NO_INVALID)
    return editor.setPageSetup((latest) => (latest.page_setup ? null : undefined), setFailure)
  }

  return (
    <section aria-labelledby={titleId} data-testid="page-setup-card" className="flex min-w-0 flex-col gap-3 rounded-lg border p-3 text-xs">
      <h3 id={titleId} className="text-sm font-medium">Page setup</h3>
      <p className="text-muted-foreground">Pages are equal cells laid over the one canvas; without pages the canvas is unbounded. Each change is one undoable edit.</p>
      <div className="flex items-center gap-2">
        <Switch id={switchId} size="sm" checked={setup !== null} disabled={editor.busy || turningOn} onCheckedChange={(on) => void (on ? turnOn() : turnOff())} />
        <Label htmlFor={switchId} className="text-xs">Pages</Label>
      </div>
      {onPrint && (
        <div className="flex flex-col gap-1">
          <Button size="sm" variant="outline" className="self-start" disabled={editor.busy || turningOn} onClick={() => onPrint()}>Print (PDF)</Button>
          <p className="text-muted-foreground" data-testid="page-print-note">Print (PDF) downloads this drawing as chemifree.pdf through the Export card's PDF document format and the region chosen there: with Whole drawing, one page per page, or one page without pages; with a page or Selection, one page of that region. Losses that need consent are offered in the Export card first. Nothing is sent to a printer.</p>
        </div>
      )}
      {setup !== null && (
        <FieldGroup className="gap-3">
          <Field data-disabled={editor.busy || undefined}>
            <FieldLabel htmlFor="page-preset">Paper size</FieldLabel>
            <Select items={PAGE_PRESET_NAMES} value={setup.preset} disabled={editor.busy} onValueChange={(next) => {
              const chosen = PRESETS.find((preset) => preset === next)
              if (chosen !== undefined) void send((input) => withPreset(input, chosen))
            }}>
              <SelectTrigger id="page-preset" className="w-40">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectGroup>
                  {PRESETS.map((preset) => <SelectItem key={preset} value={preset}>{PAGE_PRESET_NAMES[preset]}</SelectItem>)}
                </SelectGroup>
              </SelectContent>
            </Select>
          </Field>
          <Field data-disabled={editor.busy || undefined}>
            <FieldTitle>Orientation</FieldTitle>
            <ToggleGroup variant="outline" size="sm" aria-label="Orientation" value={[setup.orientation]} disabled={editor.busy} onValueChange={(values) => {
              const value = values[0]
              if (value === 'portrait' || value === 'landscape') void send((input) => withOrientation(input, value))
            }}>
              <ToggleGroupItem value="portrait">Portrait</ToggleGroupItem>
              <ToggleGroupItem value="landscape">Landscape</ToggleGroupItem>
            </ToggleGroup>
          </Field>
          <PageLength id="page-width" label="Width" value={setup.size_pt.width} unit={unit} disabled={sizeLocked || editor.busy} invalid={invalid.has('width')} onCommit={commitLength('width')} />
          <PageLength id="page-height" label="Height" value={setup.size_pt.height} unit={unit} disabled={sizeLocked || editor.busy} invalid={invalid.has('height')} onCommit={commitLength('height')} />
          <FieldSet>
            <FieldLegend variant="label">Margins</FieldLegend>
            <FieldGroup className="gap-3">
              <PageLength id="page-margin-top" label="Top margin" value={setup.margins_pt.top} unit={unit} disabled={editor.busy} invalid={invalid.has('top')} onCommit={commitLength('top')} />
              <PageLength id="page-margin-right" label="Right margin" value={setup.margins_pt.right} unit={unit} disabled={editor.busy} invalid={invalid.has('right')} onCommit={commitLength('right')} />
              <PageLength id="page-margin-bottom" label="Bottom margin" value={setup.margins_pt.bottom} unit={unit} disabled={editor.busy} invalid={invalid.has('bottom')} onCommit={commitLength('bottom')} />
              <PageLength id="page-margin-left" label="Left margin" value={setup.margins_pt.left} unit={unit} disabled={editor.busy} invalid={invalid.has('left')} onCommit={commitLength('left')} />
            </FieldGroup>
          </FieldSet>
          <CountField id="page-columns" label="Columns" value={setup.columns} disabled={editor.busy} invalid={invalid.has('columns')} onCommit={commitCount('columns')} />
          <CountField id="page-rows" label="Rows" value={setup.rows} disabled={editor.busy} invalid={invalid.has('rows')} onCommit={commitCount('rows')} />
        </FieldGroup>
      )}
      {failure && (
        <Alert variant="destructive" data-testid="page-setup-refusal">
          <AlertTitle>Page setup not changed</AlertTitle>
          <AlertDescription>{failure.message}</AlertDescription>
        </Alert>
      )}
      {setup !== null && children}
    </section>
  )
}

/** A length of the page setup, shown and typed in the display unit. A value that is not a number is refused here. */
function PageLength({ id, label, value, unit, disabled, invalid, onCommit }: {
  id: string
  label: string
  value: number
  unit: DisplayUnit
  disabled: boolean
  invalid: boolean
  onCommit: (text: string, initial: number, typedUnit: DisplayUnit) => Promise<void>
}) {
  return (
    <Field data-disabled={disabled || undefined} data-invalid={invalid || undefined}>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <div className="flex items-center gap-2">
        <LengthInput id={id} value={value} unit={unit} disabled={disabled} invalid={invalid} onCommit={onCommit} />
      </div>
      {invalid && <FieldError>Type a number.</FieldError>}
    </Field>
  )
}

/** A whole number of the page grid, committed on blur or Enter. The draft stays shown until the change settles. */
function CountField({ id, label, value, disabled, invalid, onCommit }: {
  id: string
  label: string
  value: number
  disabled: boolean
  invalid: boolean
  onCommit: (text: string, current: number) => Promise<void>
}) {
  const [draft, setDraft] = useState<string | null>(null)
  // The text of the last change, read by the blur that commits it.
  const editing = useRef<string | null>(null)

  function commit() {
    const text = editing.current
    if (text === null) return
    editing.current = null
    const clear = () => setDraft((current) => (current === text ? null : current))
    void onCommit(text, value).then(clear, clear)
  }

  return (
    <Field data-disabled={disabled || undefined} data-invalid={invalid || undefined}>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Input
        id={id}
        value={draft ?? String(value)}
        inputMode="numeric"
        disabled={disabled}
        aria-invalid={invalid || undefined}
        className="w-20 font-mono"
        onChange={(event) => {
          const text = event.currentTarget.value
          editing.current = text
          setDraft(text)
        }}
        onKeyDown={blurOnEnter}
        onBlur={commit}
      />
      {invalid && <FieldError>Type a whole number.</FieldError>}
    </Field>
  )
}
