import { useId, useImperativeHandle, useRef, useState, type ChangeEvent, type Ref } from 'react'
import { flushSync } from 'react-dom'

import { CtExportFlow } from '@/components/ctfile-panel'
import { InterchangeExportFlow } from '@/components/interchange-export-panel'
import { PdfExportFlow, type PdfExportHandle } from '@/components/pdf-export-panel'
import { PngExportFlow } from '@/components/png-export-panel'
import { SmilesExportFlow } from '@/components/smiles-panel'
import { SvgExportFlow } from '@/components/svg-export-panel'
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field'
import { selectionSnapshot } from '@/editor/scene-selection'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import { DEFAULT_CTAB, type CtabChoice } from '@/lib/ct-conversion'
import type { DocumentView, SmilesStyle } from '@/lib/document-contract'
import { EXPORT_FORMATS, parseExportFormat, type ExportFormat } from '@/lib/export-formats'
import { availableRegionChoice, regionOptions, requestRegion, selectionIsEmpty, type RegionChoice } from '@/lib/export-region'

/** What the workspace calls for Print (PDF) in the Page setup card. */
export interface ExportCardHandle {
  /** Chooses the PDF document format and prints through it: that flow's own preview, consent and download. */
  printPdf: () => void
}

/**
 * The one Export card of an open drawing (P48 S5). The chosen format mounts that format's existing
 * export flow, keyed by the format, so changing the format drops a prepared result, an offer and late
 * replies. The MOL version and SMILES form live as long as the card, which the workspace keys by
 * document; nothing is stored in the browser or in preferences. Print (PDF) in the Page setup card chooses
 * the PDF document format here and runs its print (`ref`), so there is one PDF flow and one consent path.
 * SVG, PNG and PDF share one Region select; its region is kept while the card lives, the flow is keyed by
 * format and region, and Print (PDF) follows it.
 */
export function ExportCard({ document, editor, ref }: { document: DocumentView; editor: DocumentEditor; ref?: Ref<ExportCardHandle> }) {
  const [format, setFormat] = useState<ExportFormat | null>(null)
  const [ctab, setCtab] = useState<CtabChoice>(DEFAULT_CTAB)
  const [smilesStyle, setSmilesStyle] = useState<SmilesStyle>('recorded')
  const titleId = useId()
  const section = useRef<HTMLElement>(null)
  const pdfFlow = useRef<PdfExportHandle>(null)
  const [regionChoice, setRegionChoice] = useState<RegionChoice>('drawing')
  const region = availableRegionChoice(regionChoice, document)
  // A chosen page that no longer exists falls back to Whole drawing, and stays there if the page returns.
  if (region !== regionChoice) setRegionChoice(region)
  const selectionEmpty = selectionIsEmpty(selectionSnapshot(editor.selection, document))
  // Read when a preview starts, so the selection is frozen into that request.
  const regionAt = () => requestRegion(region, selectionSnapshot(editor.selectionAtPress(), document))
  const drawsRegion = format === 'svg' || format === 'png' || format === 'pdf'
  useImperativeHandle(ref, () => ({
    printPdf() {
      // Mount the PDF flow inside this click, so its handle exists before it is called. Choosing PDF when it is already
      // chosen keeps the mounted flow; its print then replaces a prepared PDF or an offer, as its preview does.
      flushSync(() => {
        setFormat('pdf')
      })
      pdfFlow.current?.printPdf()
      section.current?.scrollIntoView({ block: 'nearest' })
    },
  }), [])

  function chooseFormat(event: ChangeEvent<HTMLSelectElement>) {
    const next = parseExportFormat(event.currentTarget.value)
    if (next !== null) setFormat(next)
  }

  function chooseRegion(event: ChangeEvent<HTMLSelectElement>) {
    setRegionChoice(availableRegionChoice(event.currentTarget.value, document))
  }

  function renderFlow() {
    switch (format) {
      case null:
        return <p role="status" data-testid="export-choose">Choose a format. Nothing is sent until you press a preview or write button.</p>
      case 'smiles':
        return <SmilesExportFlow key="smiles" document={document} editor={editor} initialStyle={smilesStyle} onStyleChange={setSmilesStyle} />
      case 'mol':
      case 'sdf':
        return <CtExportFlow key={format} document={document} editor={editor} format={format} initialChoice={ctab} onChoiceChange={setCtab} />
      case 'cdxml':
      case 'cdx':
        return <InterchangeExportFlow key={format} document={document} editor={editor} format={format} />
      case 'svg':
        return <SvgExportFlow key={`svg:${region}`} document={document} editor={editor} region={regionAt} />
      case 'png':
        return <PngExportFlow key={`png:${region}`} document={document} editor={editor} region={regionAt} />
      case 'pdf':
        return <PdfExportFlow key={`pdf:${region}`} ref={pdfFlow} document={document} editor={editor} region={regionAt} />
    }
  }

  return (
    <section ref={section} aria-labelledby={titleId} data-testid="export-card" className="flex min-w-0 flex-col gap-3 rounded-lg border p-3 text-xs">
      <h3 id={titleId} className="text-sm font-medium">Export</h3>
      <p className="text-muted-foreground">SVG, PNG and PDF export the region chosen below: the whole drawing, one page, or the selection; the other formats always export the whole drawing. A file or text is offered only after any listed losses are accepted.</p>
      <Field>
        <FieldLabel htmlFor="export-format">Export format</FieldLabel>
        <select id="export-format" value={format ?? ''} disabled={editor.busy} className="h-8 rounded-lg border border-input bg-transparent px-2 text-xs" onChange={chooseFormat}>
          <option value="" disabled>Choose a format</option>
          {EXPORT_FORMATS.map(({ id, label }) => <option key={id} value={id}>{label}</option>)}
        </select>
        <FieldDescription>Changing the format drops a prepared result and a download still being checked; the MOL version and SMILES form are kept while this drawing stays open and are not saved in it.</FieldDescription>
      </Field>
      {drawsRegion && <Field>
        <FieldLabel htmlFor="export-region">Region</FieldLabel>
        <select id="export-region" value={region} disabled={editor.busy} className="h-8 rounded-lg border border-input bg-transparent px-2 text-xs" onChange={chooseRegion}>
          {regionOptions(document, selectionEmpty).map((option) => <option key={option.value} value={option.value} disabled={option.disabled}>{option.label}</option>)}
        </select>
        <FieldDescription>Whole drawing exports everything; a page exports exactly that page cell; Selection exports the whole items the current selection touches, as selected when you press a preview button. Changing the region drops a prepared result and an offer. If the chosen page no longer exists, the region returns to Whole drawing. Print (PDF) uses this region.</FieldDescription>
      </Field>}
      {renderFlow()}
    </section>
  )
}
