import { type ChangeEvent, useId, useState } from 'react'

import { LossList } from '@/components/loss-list'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Spinner } from '@/components/ui/spinner'
import { type PreparedExport, useConsentedExport } from '@/hooks/use-consented-export'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { DocumentView, ExportRegion, PngBackground, PngExport, PngExportSettings } from '@/lib/document-contract'
import { exportFileName } from '@/lib/export-formats'
import { DEFAULT_PNG_DPI, MAX_PNG_DPI, MIN_PNG_DPI, PNG_BACKGROUNDS, parsePngBackground, parsePngDpi, pngBlob } from '@/lib/png-export'

type PreparedPng = PreparedExport<'png', PngExport>

interface ClipboardWrite {
  item: PreparedPng
  status: 'pending' | 'copied' | 'failed'
  message: string
}

/**
 * The PNG picture format of the Export card: the region chosen in the Export card as one PNG picture at a
 * chosen dpi and background, under the shared export loss consent. The settings are kept only in this
 * component's state; changing either one drops a prepared picture and any loss offer. The region is read
 * when a new preview starts; accepting an offer keeps the region it was offered with.
 */
export function PngExportFlow({ document, editor, region }: { document: DocumentView; editor: DocumentEditor; region?: () => ExportRegion }) {
  const [dpiText, setDpiText] = useState(String(DEFAULT_PNG_DPI))
  const [background, setBackground] = useState<PngBackground>('transparent')
  const id = useId()
  const dpi = parsePngDpi(dpiText)
  const settings: PngExportSettings | null = dpi === null ? null : { dpi, background }

  function chooseBackground(event: ChangeEvent<HTMLSelectElement>) {
    const chosen = parsePngBackground(event.currentTarget.value)
    if (chosen !== null) setBackground(chosen)
  }

  return <div className="flex min-w-0 flex-col gap-3" data-testid="export-flow" data-format="png">
    <p className="leading-relaxed text-muted-foreground" data-testid="png-export-note">Writes the region chosen above as one PNG picture: the service draws the SVG picture of that region and rasterizes it with fonts bundled in the service, never the viewer's or system fonts. The PNG reports every loss of that SVG picture and two raster losses: a font face the bundle lacks is substituted, and a character no bundled face has is dropped and must be accepted first. It is a picture, not an interchange file, and cannot be imported back. The picture and its copy cover the region chosen above: with Whole drawing they are always the whole drawing, with a page exactly that page cell, and with Selection the whole items the selection touches, as selected when you press Preview.</p>
    <Field>
      <FieldLabel htmlFor={`${id}-dpi`}>Resolution (dpi)</FieldLabel>
      <Input id={`${id}-dpi`} type="number" min={MIN_PNG_DPI} max={MAX_PNG_DPI} step="any" inputMode="decimal" value={dpiText} disabled={editor.busy} aria-invalid={dpi === null} aria-describedby={`${id}-dpi-help`} onChange={(event) => setDpiText(event.target.value)} />
      <FieldDescription id={`${id}-dpi-help`}>From 72 to 600 dots per inch; 1 pt is dpi/72 pixels. Changing the resolution or the background drops a prepared picture and a loss offer.</FieldDescription>
    </Field>
    <Field>
      <FieldLabel htmlFor={`${id}-background`}>Background</FieldLabel>
      <select id={`${id}-background`} value={background} disabled={editor.busy} className="h-8 rounded-lg border border-input bg-transparent px-2 text-xs" onChange={chooseBackground}>
        {PNG_BACKGROUNDS.map((option) => <option key={option.id} value={option.id}>{option.label}</option>)}
      </select>
    </Field>
    {/* A new key remounts the picture flow, so a changed setting drops the prepared picture, any offer and late replies. */}
    <PngPictureFlow key={settings === null ? 'invalid' : `${settings.dpi}:${settings.background}`} document={document} editor={editor} settings={settings} region={region} />
  </div>
}

/**
 * The preview, consent and copy of one dpi and background. The parent mounts it with a key made from its
 * settings, so every change starts from an empty state.
 */
function PngPictureFlow({ document, editor, settings, region }: { document: DocumentView; editor: DocumentEditor; settings: PngExportSettings | null; region?: () => ExportRegion }) {
  const {
    exported,
    current: currentExport,
    offer,
    currentOffer,
    currentUnacceptable,
    pending,
    error,
    busy: exportBusy,
    preview,
    download,
    claim,
    discard,
  } = useConsentedExport<'png', PngExport>({
    document,
    editor,
    run: (id, _kind, accepted, chosen) => settings === null
      ? Promise.reject(new Error('Enter a resolution from 72 to 600 dpi.'))
      : editor.exportPng(id, settings, accepted, chosen),
    blob: (result) => pngBlob(result.content),
    fileName: () => exportFileName('png'),
    region,
  })
  const [clipboardWrite, setClipboardWrite] = useState<ClipboardWrite | null>(null)
  const currentWrite = clipboardWrite?.item === currentExport ? clipboardWrite : null
  const busy = exportBusy || currentWrite?.status === 'pending'

  function previewPng(acceptedStart?: string, changedStart?: boolean, regionStart?: ExportRegion) {
    // The copy status belongs to the prepared picture that this preview replaces.
    setClipboardWrite(null)
    return preview('png', acceptedStart, changedStart, regionStart)
  }

  async function copyPng(item: PreparedPng) {
    if (!editor.isCurrentConversion(item.snapshot, item.generation)) {
      discard('The drawing or service changed. Preview the export again.')
      return
    }
    const current = claim()
    const stillShown = () => current() && editor.isCurrentConversion(item.snapshot, item.generation)
    if (typeof ClipboardItem === 'undefined' || typeof navigator.clipboard?.write !== 'function') {
      setClipboardWrite({ item, status: 'failed', message: 'This browser cannot copy images. Use Download PNG instead.' })
      return
    }
    setClipboardWrite({ item, status: 'pending', message: 'Copying PNG image…' })
    try {
      // Write the already reviewed bytes in this click, before any await. Exporting again first, as
      // Download does, would lose the user activation the clipboard needs. There is no text fallback.
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': pngBlob(item.result.content) })])
      if (stillShown()) setClipboardWrite({ item, status: 'copied', message: 'PNG image copied.' })
    } catch (cause: unknown) {
      if (stillShown()) {
        setClipboardWrite({ item, status: 'failed', message: `The PNG image was not copied: ${cause instanceof Error ? cause.message : 'clipboard writing failed.'} Use Download PNG instead.` })
      }
    }
  }

  return <>
    <Button size="sm" variant="outline" disabled={busy || settings === null} onClick={() => void previewPng()}>Preview PNG picture</Button>
    {pending > 0 && <p role="status" className="flex items-center gap-2"><Spinner />Checking export…</p>}
    {error && <Alert variant="destructive"><AlertDescription>{error}</AlertDescription></Alert>}
    {currentUnacceptable && <div role="group" aria-label="Losses that need consent" className="flex max-h-64 flex-col gap-2 overflow-auto">
      <p>These losses ({currentUnacceptable.features.join(', ')}) need consent, but this reply has no consent digest to accept. No download is available.</p>
      <LossList losses={currentUnacceptable.losses} />
    </div>}
    {offer && !currentOffer && <p>The drawing or service changed. Preview the export again.</p>}
    {currentOffer && <div role="group" aria-label="Losses to accept before writing" className="flex max-h-64 flex-col gap-2 overflow-auto" data-testid="png-export-offer">
      {currentOffer.changed && <p>The losses changed since you accepted them. Review them again.</p>}
      <p>Writing this PNG needs these losses accepted: {currentOffer.features.join(', ')}.</p>
      <LossList losses={currentOffer.losses} />
      <Button size="sm" disabled={busy} onClick={() => void previewPng(currentOffer.digest, currentOffer.changed, currentOffer.region)}>
        Accept these losses and preview PNG
      </Button>
    </div>}
    {exported && !currentExport && <p>The drawing or service changed. Preview the export again.</p>}
    {currentExport && <div className="flex max-h-96 flex-col gap-2 overflow-auto" aria-live="polite" data-testid="png-export-written">
      <p>Prepared a PNG picture of {currentExport.result.width_px} × {currentExport.result.height_px} px at {currentExport.result.dpi} dpi on a {currentExport.result.background} background (model {currentExport.result.model}, font bundle {currentExport.result.font_bundle}).</p>
      <img src={currentExport.url} alt="Preview of the prepared PNG picture" data-testid="png-export-preview" className="max-h-48 max-w-full self-start rounded-md border bg-white object-contain" />
      {currentExport.result.background === 'transparent' && <p className="text-muted-foreground">The preview is shown on white; the picture's background stays transparent in the file.</p>}
      <LossList losses={currentExport.result.losses} />
      <div className="flex flex-wrap gap-2">
        <Button size="sm" disabled={busy} onClick={() => void download(currentExport)}>Download PNG</Button>
        <Button size="sm" variant="outline" disabled={busy} onClick={() => void copyPng(currentExport)}>
          {currentWrite?.status === 'pending' && <Spinner data-icon="inline-start" />}Copy PNG image
        </Button>
      </div>
      {currentWrite && (currentWrite.status === 'failed'
        ? <Alert variant="destructive"><AlertDescription>{currentWrite.message}</AlertDescription></Alert>
        : <p role="status">{currentWrite.message}</p>)}
    </div>}
  </>
}
