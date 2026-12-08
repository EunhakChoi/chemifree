import { useImperativeHandle, useState, type Ref } from 'react'

import { LossList } from '@/components/loss-list'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Spinner } from '@/components/ui/spinner'
import { useConsentedExport } from '@/hooks/use-consented-export'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import { settingsOf, type DocumentView, type ExportRegion, type PdfExport } from '@/lib/document-contract'
import { exportFileName } from '@/lib/export-formats'
import { pdfBlob, pdfPageText } from '@/lib/pdf-export'

/** What the Export card calls for Print (PDF): the same preview, consent and download as this flow's buttons. */
export interface PdfExportHandle {
  /** Prepares the PDF and downloads it; when losses need consent, it downloads once they are accepted. */
  printPdf: () => void
}

/**
 * The PDF document format of the Export card (P40 S4b): the region chosen in the Export card as a PDF, under the shared
 * export loss consent. The whole drawing gives one page per page cell of the page setup, or one page without one; a page
 * or the selection gives one page of that region. Print (PDF) in the Page setup card runs this same flow through `ref`,
 * in the region the Export card currently chooses: it downloads the file and never opens the browser's print dialog or a
 * new tab.
 */
export function PdfExportFlow({ document, editor, ref, region }: { document: DocumentView; editor: DocumentEditor; ref?: Ref<PdfExportHandle>; region?: () => ExportRegion }) {
  const {
    exported,
    current: currentExport,
    offer,
    currentOffer,
    currentUnacceptable,
    pending,
    error,
    busy,
    preview,
    download,
  } = useConsentedExport<'pdf', PdfExport>({
    document,
    editor,
    run: (id, _kind, accepted, chosen) => editor.exportPdf(id, accepted, chosen),
    blob: (result) => pdfBlob(result.content),
    fileName: () => exportFileName('pdf'),
    region,
  })
  // True while a print waits for its PDF: a print that meets a loss offer downloads once the losses are accepted.
  const [printing, setPrinting] = useState(false)
  const unit = settingsOf(document).display_unit

  async function previewPdf(acceptedStart?: string, changedStart?: boolean, thenDownload = false, regionStart?: ExportRegion) {
    setPrinting(thenDownload)
    const prepared = await preview('pdf', acceptedStart, changedStart, regionStart)
    if (thenDownload && prepared !== null) {
      // The same download as the button: it exports again and compares the bytes and losses before saving.
      // A recheck that restarts the consent preview keeps the print, so accepting the new offer downloads.
      const outcome = await download(prepared)
      setPrinting(outcome === 'restarted')
    }
  }

  useImperativeHandle(ref, () => ({ printPdf: () => void previewPdf(undefined, false, true) }))

  return <div className="flex min-w-0 flex-col gap-3" data-testid="export-flow" data-format="pdf">
    <p className="leading-relaxed text-muted-foreground" data-testid="pdf-export-note">Writes the region chosen above as a PDF document. With Whole drawing and a page setup, one page per page cell, empty cells included, each showing the drawing clipped to its cell; without one, one page the size of the drawing. With a page or Selection, one page of exactly that region. The service draws this drawing's SVG picture with fonts bundled in the service, never the viewer's or system fonts, and keeps text as text. The PDF reports the SVG picture's losses except the page setup, which its pages lay out, then items that cross a page's printable area or lie outside every page (with a page or Selection: items that cross the region), and the PNG picture's two font losses; losses that need consent must be accepted first. It is not an interchange file and cannot be imported back. Print (PDF) in the Page setup card downloads this same PDF; nothing is sent to a printer.</p>
    <Button size="sm" variant="outline" disabled={busy} onClick={() => void previewPdf()}>Preview PDF document</Button>
    {pending > 0 && <p role="status" className="flex items-center gap-2"><Spinner />Checking export…</p>}
    {error && <Alert variant="destructive"><AlertDescription>{error}</AlertDescription></Alert>}
    {currentUnacceptable && <div role="group" aria-label="Losses that need consent" className="flex max-h-64 flex-col gap-2 overflow-auto">
      <p>These losses ({currentUnacceptable.features.join(', ')}) need consent, but this reply has no consent digest to accept. No download is available.</p>
      <LossList losses={currentUnacceptable.losses} />
    </div>}
    {offer && !currentOffer && <p>The drawing or service changed. Preview the export again.</p>}
    {currentOffer && <div role="group" aria-label="Losses to accept before writing" className="flex max-h-64 flex-col gap-2 overflow-auto" data-testid="pdf-export-offer">
      {currentOffer.changed && <p>The losses changed since you accepted them. Review them again.</p>}
      <p>Writing this PDF needs these losses accepted: {currentOffer.features.join(', ')}.</p>
      {printing && <p>Print (PDF) downloads the PDF once these losses are accepted.</p>}
      <LossList losses={currentOffer.losses} />
      <Button size="sm" disabled={busy} onClick={() => void previewPdf(currentOffer.digest, currentOffer.changed, printing, currentOffer.region)}>
        Accept these losses and preview PDF
      </Button>
    </div>}
    {exported && !currentExport && <p>The drawing or service changed. Preview the export again.</p>}
    {currentExport && <div className="flex max-h-96 flex-col gap-2 overflow-auto" aria-live="polite" data-testid="pdf-export-written">
      <p>Prepared a PDF document of {currentExport.result.page_count} {currentExport.result.page_count === 1 ? 'page' : 'pages'} (model {currentExport.result.model}, font bundle {currentExport.result.font_bundle}).</p>
      <ul className="list-disc space-y-1 pl-4" aria-label="PDF pages" data-testid="pdf-export-pages">
        {currentExport.result.pages.map((page) => <li key={page.index}>{pdfPageText(page, unit)}</li>)}
      </ul>
      <LossList losses={currentExport.result.losses} />
      <Button size="sm" className="self-start" disabled={busy} onClick={() => void download(currentExport)}>Download PDF</Button>
    </div>}
  </div>
}
