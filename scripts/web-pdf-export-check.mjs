// Real PDF document export panel and its Print (PDF) button in Chromium; only HTTP, the browser's print dialog and
// window opening are replaced, and the download is Chromium's own. It checks the panel's boundaries: the format list,
// the preview and its page sizes, consent, the download recheck, the service refusals, and that Print (PDF) downloads
// the consented PDF without opening the print dialog or a tab. The PDF writer and its bundled fonts are checked by the service.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'

import { keepRequestInterception } from './lib/request-interception.mjs'

// A minimal PDF in canonical base64, as the client requires. The panel never parses it: it saves the bytes.
const PDF_BYTES = Buffer.from('%PDF-1.4\n%chemifree fixture\n%%EOF\n', 'latin1')
const PDF = PDF_BYTES.toString('base64')
assert.equal(Buffer.from(PDF, 'base64').toString('base64'), PDF, 'the fixture is canonical base64')

const DIGEST = 'c'.repeat(64)
const PREPARED_TWO_PAGES = 'Prepared a PDF document of 2 pages (model chemifree-pdf-1, font bundle chemifree-raster-fonts-1).'
const PAGE_TEXTS = ['Page 1: 210 mm × 297 mm', 'Page 2: 297 mm × 210 mm']
// The two pages of the reply in pt: A4 portrait, then landscape.
const PAGES = [
  { index: 0, width_pt: 595.2756, height_pt: 841.8898 },
  { index: 1, width_pt: 841.8898, height_pt: 595.2756 },
]
// The service refusals as the client reads them. The panel must show each message unchanged.
const REFUSALS = {
  pdf_too_large: { outcome: 'error', message: 'The PDF is 2796204 bytes of base64, over the 2097152-byte reply limit.' },
  pdf_empty_drawing: { outcome: 'error', message: 'The drawing is empty and has no page setup: there is nothing to write.' },
  pdf_writer_unavailable: { outcome: 'unsupported', message: 'No PDF writer is connected. No PDF was written.' },
}
const CHEMICAL_LOSS = { feature: 'chemical_graph', source_path: 'document.atoms', disposition: 'dropped', reason: 'The picture keeps no chemical graph.', semantic_impact: 'chemistry' }
const FONT_LOSS = { feature: 'raster_font_substituted', source_path: 'document.settings.label_font', disposition: 'normalized', reason: 'A bundled face stands in for the label font.', semantic_impact: 'rendering' }
const OFF_GRID_LOSS = { feature: 'pdf_off_grid', source_path: 'document.scene.objects.s1', disposition: 'dropped', reason: 'These units lie on no page cell and are not printed: s1.', semantic_impact: 'rendering' }
const A4_SETUP = { preset: 'a4', size_pt: { width: 595.2756, height: 841.8898 }, orientation: 'portrait', margins_pt: { top: 36, right: 36, bottom: 36, left: 36 }, origin_pt: { x: 0, y: 0 }, columns: 1, rows: 1 }
// Print (PDF) works with and without a page setup, because a drawing without one prints as one page.
const PRINT_SETUPS = [
  { label: 'without a page setup', setup: null },
  { label: 'with an A4 page setup', setup: A4_SETUP },
]

const settings = { bond_length_pt: 30, line_width_pt: 1.2, label_font: 'sans-serif', label_weight: 'normal', label_style: 'normal', label_underline: false, label_outline: false, label_shadow: false, label_size_pt: 12, carbon_labels: 'default', display_unit: 'mm' }
const atom = (id, x) => ({ id, element: 'C', kind: 'element', query: null, charge: 0, isotope: null,
  hydrogens: { mode: 'inferred' }, radical: 'none', attachment_points: [], position: { x, y: 0 } })

// The drawing as the service returns it, with the page setup of the case. Built per call, so no case shares state.
function documentState(pageSetup) {
  return { api_version: 'v1', document: { id: 'drawing', title: 'Two atoms', revision: 3,
    atoms: [atom('a1', 0), atom('a2', 30)], bonds: [{ id: 'b1', begin: 'a1', end: 'a2', order: 'single', query: null, mark: null }],
    stereo: { atoms: [], bonds: [], groups: [] }, molecule: { id: 'm1' }, settings, page_setup: pageSetup,
    scene: { pages: [{ id: 'p1' }], instances: [{ id: 's1', page: 'p1', molecule: 'm1', positions: [{ atom: 'a1', x: 0, y: 0 }, { atom: 'a2', x: 30, y: 0 }] }],
      roots: ['s1'], objects: [{ kind: 'instance', id: 's1', parent: null, molecule: 'm1' }], references: [] }, selection: { objects: [], atoms: [], bonds: [] } },
  session: { saved_revision: 3, unsaved_changes: false, undo_depth: 0, redo_depth: 0, draft_revision: null }, recovery: null, notes: [] }
}

const fixture = `
import React, { useEffect, useRef } from 'react'
import { createRoot } from 'react-dom/client'
import { ExportCard } from '/src/components/export-card.tsx'
import { PageSetupCard } from '/src/components/page-setup-card.tsx'
import { useDocumentEditor } from '/src/hooks/use-document-editor.ts'
import '/src/index.css'
function Harness() {
  const editor = useDocumentEditor()
  const exportCard = useRef(null)
  useEffect(() => { void editor.open('drawing') }, [])
  return <main className="flex flex-col gap-4 p-4">
    {editor.current && <ExportCard key={'export-' + editor.current.document.id} ref={exportCard} document={editor.current.document} editor={editor} />}
    {editor.current && <PageSetupCard key={'pages-' + editor.current.document.id} document={editor.current.document} editor={editor} onPrint={() => exportCard.current?.printPdf()} />}
  </main>
}
createRoot(document.getElementById('root')).render(<Harness />)
`
const server = await createServer({
  root: fileURLToPath(new URL('../apps/web', import.meta.url)),
  configFile: fileURLToPath(new URL('../apps/web/vite.config.ts', import.meta.url)),
  server: { host: '127.0.0.1', port: 0, strictPort: false },
  plugins: [{
    name: 'pdf-export-check-fixture',
    configureServer(vite) {
      vite.middlewares.use('/pdf-export-check', async (_request, response) => {
        const html = await vite.transformIndexHtml('/pdf-export-check', '<!doctype html><html><head><title>PDF export check</title><meta name="viewport" content="width=device-width, initial-scale=1"></head><body><div id="root"></div><script type="module" src="/pdf-export-harness.tsx"></script></body></html>')
        response.setHeader('content-type', 'text/html')
        response.end(html)
      })
    },
    resolveId(id) { if (id === '/pdf-export-harness.tsx') return id },
    load(id) { if (id === '/pdf-export-harness.tsx') return fixture },
  }],
})

// Runs in the page before its scripts. The print dialog and window opening are observable; the download is Chromium's own.
function installBrowserStubs() {
  window.pdfPrintCalls = 0
  window.print = () => { window.pdfPrintCalls += 1 }
  window.pdfOpenCalls = 0
  window.open = () => { window.pdfOpenCalls += 1; return null }
}

function reply(request, fields) {
  return { contract: 1, envelope: 'operation_result', request_id: request.request_id, operation: request.operation,
    profile: 'preserve-semantics', diagnostics: [], ...fields }
}

function pdfReply(control, request) {
  const snapshot = documentState(control.setup)
  return reply(request, {
    document_revision: snapshot.document.revision, model_id: 'chemifree-pdf-1', outcome: 'partial',
    loss_report: [CHEMICAL_LOSS, FONT_LOSS],
    result: { content: PDF, media_type: 'application/pdf', page_count: PAGES.length, pages: PAGES,
      font_bundle: 'chemifree-raster-fonts-1', snapshot },
  })
}

function consentReply(request) {
  return reply(request, {
    document_revision: null, outcome: 'error', loss_report: [], result: null,
    diagnostics: [{ code: 'loss_consent_required', message: 'Writing this PDF needs the off-grid loss accepted.',
      details: { features: ['pdf_off_grid'], losses: [OFF_GRID_LOSS], loss_digest: DIGEST } }],
  })
}

function refusalReply(request, code) {
  const { outcome, message } = REFUSALS[code]
  return reply(request, { document_revision: null, outcome, loss_report: [], result: null, diagnostics: [{ code, message }] })
}

function exportReply(control, request) {
  if (control.mode === 'consent' && request.parameters.accepted_losses !== DIGEST) return consentReply(request)
  if (control.mode === 'ok' || control.mode === 'consent') return pdfReply(control, request)
  return refusalReply(request, control.mode)
}

function fulfill(route, body) {
  return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body) })
}

async function answer(route, control) {
  const path = new URL(route.request().url()).pathname
  if (path === '/api/v1/session') return fulfill(route, { header: 'x-chemifree-session', token: 'pdf-export-check' })
  if (path === '/api/v1/documents' || path === '/api/v1/trash') return fulfill(route, { api_version: 'v1', documents: [], unreadable: [] })
  if (path === '/api/v1/documents/drawing') return fulfill(route, documentState(control.setup))
  assert.equal(path, '/api/v1/operations', `unexpected request ${path}`)
  const request = route.request().postDataJSON()
  control.requests.push(request)
  assert.equal(request.operation, 'document.export', 'the PDF panel only exports')
  return fulfill(route, exportReply(control, request))
}

// The panel's controls, found the way a person finds them.
function controls(panel) {
  return {
    format: panel.getByRole('combobox', { name: 'Export format', exact: true }),
    flow: panel.locator('[data-format="pdf"]'),
    preview: panel.getByRole('button', { name: 'Preview PDF document', exact: true }),
    accept: panel.getByRole('button', { name: 'Accept these losses and preview PDF', exact: true }),
    download: panel.getByRole('button', { name: 'Download PDF', exact: true }),
    offer: panel.getByTestId('pdf-export-offer'),
    written: panel.getByTestId('pdf-export-written'),
    pages: panel.getByRole('list', { name: 'PDF pages', exact: true }),
  }
}

function printButton(page) {
  return page.getByRole('region', { name: 'Page setup', exact: true }).getByRole('button', { name: 'Print (PDF)', exact: true })
}

async function previewDocument(c) {
  await c.preview.click()
  await c.written.waitFor()
}

// Two frames after a reply settles, so a download that a late reply would start has time to begin.
function twoAnimationFrames(page) {
  return page.evaluate(() => new Promise((resolve) => { requestAnimationFrame(() => requestAnimationFrame(() => resolve(undefined))) }))
}

async function assertDownloadedPdf(download) {
  assert.equal(download.suggestedFilename(), 'chemifree.pdf')
  const bytes = await readFile(await download.path())
  assert.deepEqual(bytes, PDF_BYTES, 'the file holds the reviewed PDF bytes')
  assert.equal(bytes.subarray(0, 5).toString('latin1'), '%PDF-', 'the file starts with the PDF signature')
}

function pdfCase(name, mode, run, setup = null) {
  return { name, mode, run, setup }
}

const cases = [
  pdfCase('choosing PDF document sends nothing, lists it after PNG picture and keeps Preview PDF document the only preview', 'ok', async ({ panel, control }) => {
    const c = controls(panel)
    assert.deepEqual(await c.format.locator('option').allTextContents(),
      ['Choose a format', 'SMILES', 'MOL', 'SDF', 'CDXML', 'CDX', 'SVG picture', 'PNG picture', 'PDF document'], 'the PDF document follows the PNG picture')
    assert.deepEqual(await c.format.locator('option').evaluateAll((options) => options.map((option) => option.value)),
      ['', 'smiles', 'mol', 'sdf', 'cdxml', 'cdx', 'svg', 'png', 'pdf'], 'the option values')
    await c.format.selectOption('pdf')
    assert.equal(control.requests.length, 0, 'choosing a format sends nothing')
    assert.deepEqual(await panel.getByRole('button', { name: /^Preview/ }).allTextContents(), ['Preview PDF document'],
      'Preview PDF document is the only preview button')
    assert.equal(await c.written.count(), 0, 'nothing is prepared before a preview')
    assert.equal(await c.download.count(), 0, 'nothing is downloadable before a preview')
  }),
  pdfCase('Preview PDF document shows the page count, each page size in mm, the model, font bundle and losses, and draws no picture', 'ok', async ({ panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('pdf')
    await previewDocument(c)
    assert.equal(control.requests.length, 1, 'the preview sends one export request')
    assert.deepEqual(control.requests[0].parameters, { format: 'pdf', document_id: 'drawing' }, 'the preview asks for the whole drawing as a PDF')
    assert.equal(await c.written.getByText(PREPARED_TWO_PAGES, { exact: true }).count(), 1, 'the prepared PDF names its pages, model and font bundle')
    assert.deepEqual(await c.pages.getByRole('listitem').allTextContents(), PAGE_TEXTS, 'each page shows its size in the display unit')
    assert.equal(await c.written.locator('[data-feature="chemical_graph"]').count(), 1, 'the loss list shows the chemical graph loss')
    assert.equal(await c.written.locator('[data-feature="raster_font_substituted"]').count(), 1, 'the loss list shows the raster font loss')
    assert.equal(await c.flow.locator('img, iframe, embed, object, canvas').count(), 0, 'the PDF is not drawn inline')
    assert.equal(await c.download.count(), 1, 'the prepared PDF can be downloaded')
  }),
  pdfCase('Download PDF re-checks the same export and saves chemifree.pdf with the service bytes', 'ok', async ({ page, panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('pdf')
    await previewDocument(c)
    const [download] = await Promise.all([page.waitForEvent('download'), c.download.click()])
    await assertDownloadedPdf(download)
    assert.equal(control.requests.length, 2, 'the download asks the service once more')
    assert.deepEqual(control.requests[1].parameters, { format: 'pdf', document_id: 'drawing' }, 'the recheck asks for the same export')
  }),
  pdfCase('consent offers the losses first, sends the digest only when accepted, and the download sends it again', 'consent', async ({ page, panel, control, downloads }) => {
    const c = controls(panel)
    await c.format.selectOption('pdf')
    await c.preview.click()
    await c.offer.waitFor()
    const group = panel.getByRole('group', { name: 'Losses to accept before writing', exact: true })
    assert.equal(await group.locator('[data-feature="pdf_off_grid"]').count(), 1, 'the offer lists the off-grid loss')
    assert.equal(await c.written.count(), 0, 'nothing is prepared before the losses are accepted')
    assert.equal(await c.download.count(), 0, 'nothing is downloadable before the losses are accepted')
    assert.equal(downloads.length, 0, 'nothing is saved before the losses are accepted')
    assert.equal(control.requests.length, 1, 'the offer comes from one request')
    assert.deepEqual(control.requests[0].parameters, { format: 'pdf', document_id: 'drawing' }, 'the first request carries no digest')
    await c.accept.click()
    await c.written.waitFor()
    assert.equal(control.requests.length, 2, 'accepting sends one more request')
    assert.deepEqual(control.requests[1].parameters, { format: 'pdf', document_id: 'drawing', accepted_losses: DIGEST },
      'the accepted digest is sent with the same request')
    assert.equal(await c.offer.count(), 0, 'the offer is replaced by the prepared PDF')
    assert.equal(await c.download.count(), 1, 'Download PDF appears once the losses are accepted')
    const [download] = await Promise.all([page.waitForEvent('download'), c.download.click()])
    await assertDownloadedPdf(download)
    assert.equal(control.requests.length, 3, 'the download asks the service once more')
    assert.deepEqual(control.requests[2].parameters, { format: 'pdf', document_id: 'drawing', accepted_losses: DIGEST }, 'the recheck sends the accepted digest')
  }),
  ...Object.entries(REFUSALS).map(([code, { message }]) => pdfCase(`${code} shows the service message as the only alert and no PDF or download`, code, async ({ panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('pdf')
    await c.preview.click()
    await panel.getByRole('alert').getByText(message, { exact: true }).waitFor()
    assert.equal(await panel.getByRole('alert').textContent(), message, 'the alert text is the service message')
    assert.equal(control.requests.length, 1, 'the refusal comes from one request')
    assert.equal(await c.offer.count(), 0, 'a refusal offers no losses')
    assert.equal(await c.written.count(), 0, 'a refusal prepares no PDF')
    assert.equal(await c.download.count(), 0, 'a refusal offers no download')
  })),
  ...PRINT_SETUPS.map(({ label, setup }) => pdfCase(`Print without consent ${label} chooses PDF document, downloads chemifree.pdf and never prints or opens a tab`, 'ok', async ({ context, page, panel, control }) => {
    const c = controls(panel)
    const tabs = context.pages().length
    assert.equal(await c.format.inputValue(), '', 'no format is chosen before printing')
    const [download] = await Promise.all([page.waitForEvent('download'), printButton(page).click()])
    assert.equal(await c.format.inputValue(), 'pdf', 'Print (PDF) chooses the PDF document format')
    await assertDownloadedPdf(download)
    assert.equal(await page.evaluate(() => window.pdfPrintCalls), 0, 'the browser print dialog is never opened')
    assert.equal(await page.evaluate(() => window.pdfOpenCalls), 0, 'no tab is opened by window.open')
    assert.equal(context.pages().length, tabs, 'no tab is opened')
    assert.deepEqual(control.requests.map((request) => request.parameters),
      [{ format: 'pdf', document_id: 'drawing' }, { format: 'pdf', document_id: 'drawing' }],
      'the print previews and rechecks the whole drawing without a digest')
  }, setup)),
  pdfCase('Print with consent offers the losses, downloads only after they are accepted and never prints', 'consent', async ({ page, panel, control, downloads }) => {
    const c = controls(panel)
    await printButton(page).click()
    await c.offer.waitFor()
    assert.equal(await c.offer.getByText('Print (PDF) downloads the PDF once these losses are accepted.', { exact: true }).count(), 1,
      'the offer says the print waits for the losses')
    await twoAnimationFrames(page)
    assert.equal(downloads.length, 0, 'nothing is saved before the losses are accepted')
    assert.equal(control.requests.length, 1, 'the print asks once before the losses are accepted')
    const [download] = await Promise.all([page.waitForEvent('download'), c.accept.click()])
    await assertDownloadedPdf(download)
    assert.equal(await page.evaluate(() => window.pdfPrintCalls), 0, 'the browser print dialog is never opened')
    assert.deepEqual(control.requests.map((request) => request.parameters), [
      { format: 'pdf', document_id: 'drawing' },
      { format: 'pdf', document_id: 'drawing', accepted_losses: DIGEST },
      { format: 'pdf', document_id: 'drawing', accepted_losses: DIGEST },
    ], 'the print asks, accepts with the digest, and rechecks it with the digest')
  }),
  ...PRINT_SETUPS.map(({ label, setup }) => pdfCase(`Print (PDF) is visible and enabled in the Page setup card ${label}`, 'ok', async ({ page }) => {
    const button = printButton(page)
    await button.waitFor({ state: 'visible' })
    // A trial click only waits until the button is enabled, so the check does not race the editor's first load.
    await button.click({ trial: true })
    assert.equal(await button.isEnabled(), true, 'Print (PDF) is enabled')
  }, setup)),
]

// Each case gets its own page, so no case depends on the state or the order of another.
async function runCase(context, url, testCase) {
  const control = { mode: testCase.mode, setup: testCase.setup, requests: [] }
  const page = await context.newPage()
  const errors = []
  const downloads = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('download', (download) => downloads.push(download))
  try {
    await page.route('**/api/v1/**', (route) => answer(route, control))
    await page.addInitScript(installBrowserStubs)
    await page.goto(url)
    const panel = page.getByRole('region', { name: 'Export', exact: true })
    await panel.waitFor()
    await page.getByRole('region', { name: 'Page setup', exact: true }).waitFor()
    await testCase.run({ context, page, panel, control, downloads })
    assert.deepEqual(errors, [], `${testCase.name}: the page reported errors`)
  } finally {
    await page.close()
  }
}

// PDF_CHECK_CASE selects the cases whose name contains it, for one-case mutation runs. Unset, all cases run.
const only = process.env.PDF_CHECK_CASE ?? ''
const selected = cases.filter((testCase) => testCase.name.includes(only))
assert.ok(selected.length > 0, `no case matches PDF_CHECK_CASE=${only}`)

let browser
try {
  await server.listen()
  const address = server.httpServer.address()
  assert.ok(address && typeof address !== 'string')
  const url = `http://127.0.0.1:${address.port}/pdf-export-check`
  browser = await chromium.launch({ executablePath: process.env.CHEMIFREE_BROWSER, headless: true })
  const context = await browser.newContext({ viewport: { width: 1000, height: 800 } })
  await keepRequestInterception(context)
  for (const testCase of selected) {
    await runCase(context, url, testCase)
    console.log(`ok - ${testCase.name}`)
  }
  console.log(`PDF document export panel checks passed: ${selected.length} cases.`)
} finally {
  await browser?.close()
  await server.close()
}
