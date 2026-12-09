// The Region select of the Export card in Chromium (P40 S5): the part of the drawing that the SVG picture, the PNG picture and
// the PDF document draw, and the region that Print (PDF) in the Page setup card follows. Only HTTP, the browser's print dialog
// and window opening are replaced; the download is Chromium's own. The service's region rules and writers are checked by the
// service and by the node client check. This check covers what the page sends, shows, keeps and drops when the region, the
// page setup or the selection changes.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'

import { keepRequestInterception } from './lib/request-interception.mjs'

// Minimal fixtures in canonical base64, as the client requires. The panels never parse them: they save the bytes.
const PDF_BYTES = Buffer.from('%PDF-1.4\n%chemifree fixture\n%%EOF\n', 'latin1')
const PDF = PDF_BYTES.toString('base64')
const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=='
const PNG_BYTES = Buffer.from(PNG, 'base64')
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="63" height="25" viewBox="0 0 63 25"></svg>'
assert.equal(Buffer.from(PDF, 'base64').toString('base64'), PDF, 'the PDF fixture is canonical base64')
assert.equal(Buffer.from(PNG, 'base64').toString('base64'), PNG, 'the PNG fixture is canonical base64')

const DIGEST = 'c'.repeat(64)
const VIEW_BOX = { x: 0, y: 0, width: 63, height: 25 }
const PAGES = [
  { index: 0, width_pt: 595.2756, height_pt: 841.8898 },
  { index: 1, width_pt: 841.8898, height_pt: 595.2756 },
]
const A4 = { preset: 'a4', size_pt: { width: 595.2756, height: 841.8898 }, orientation: 'portrait',
  margins_pt: { top: 36, right: 36, bottom: 36, left: 36 }, origin_pt: { x: 0, y: 0 } }
// Two page cells in one row, and one cell after the second column is removed.
const TWO_CELLS = { ...A4, columns: 2, rows: 1 }
const ONE_CELL = { ...A4, columns: 1, rows: 1 }
const CHEMICAL_LOSS = { feature: 'chemical_graph', source_path: 'document.atoms', disposition: 'dropped',
  reason: 'The picture keeps no chemical graph.', semantic_impact: 'chemistry' }
const REGION_LOSS = { feature: 'region_crossing', source_path: 'document.scene.objects.s1', disposition: 'dropped',
  reason: 'These units cross the region and are not drawn: s1.', semantic_impact: 'rendering' }
// The service refusals of a region, as operations/region.rs words them. The panel must show each message unchanged.
const REFUSALS = {
  page_setup_missing: { outcome: 'error', message: 'The document has no page setup, so it has no page to export.' },
  page_index_out_of_range: { outcome: 'error', message: 'Page index 2 is not a page cell of the page setup, which has 2 cells counted from 0.' },
  selection_unknown: { outcome: 'error', message: "The region's selection names atom a9, which does not exist." },
  region_empty: { outcome: 'error', message: "The region's selection draws nothing: there is nothing to export." },
}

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

// The three picture formats of the Region select, with the controls and file of each flow. `whole` is the request of the whole drawing.
const SVG_PICTURE = { format: 'svg', option: 'SVG picture', preview: 'Preview SVG drawing', accept: 'Accept these losses and preview SVG',
  download: 'Download SVG', offer: 'svg-export-offer', written: 'svg-export-written', file: 'chemifree.svg', bytes: Buffer.from(SVG, 'utf8'),
  whole: { format: 'svg', document_id: 'drawing' } }
const PNG_PICTURE = { format: 'png', option: 'PNG picture', preview: 'Preview PNG picture', accept: 'Accept these losses and preview PNG',
  download: 'Download PNG', offer: 'png-export-offer', written: 'png-export-written', file: 'chemifree.png', bytes: PNG_BYTES,
  whole: { format: 'png', document_id: 'drawing', dpi: 96, background: 'transparent' } }
const PDF_PICTURE = { format: 'pdf', option: 'PDF document', preview: 'Preview PDF document', accept: 'Accept these losses and preview PDF',
  download: 'Download PDF', offer: 'pdf-export-offer', written: 'pdf-export-written', file: 'chemifree.pdf', bytes: PDF_BYTES,
  whole: { format: 'pdf', document_id: 'drawing' } }
const PICTURES = [SVG_PICTURE, PNG_PICTURE, PDF_PICTURE]

// The regions the Export card can send: Page 2 is the page cell with index 1, and a selection is the one the preview froze.
const PAGE_2 = { kind: 'page', index: 1 }
const selectionOf = (atoms) => ({ kind: 'selection', selection: { objects: [], atoms, bonds: [] } })

// The result of each picture format for a region. The reply echoes the region, as the service does.
const RESULTS = {
  svg: (request, snapshot, region) => ({ model_id: 'chemifree-svg-11', result: { content: SVG, media_type: 'image/svg+xml', view_box: VIEW_BOX,
    font_table: 'chemifree-label-advance-1', snapshot, region } }),
  png: (request, snapshot, region) => ({ model_id: 'chemifree-png-1', result: { content: PNG, media_type: 'image/png', view_box: VIEW_BOX,
    font_table: 'chemifree-label-advance-1', width_px: 1, height_px: 1, dpi: request.parameters.dpi, background: request.parameters.background,
    font_bundle: 'chemifree-raster-fonts-1', snapshot, region } }),
  pdf: (request, snapshot, region) => {
    // A page or a selection is one page of that region, numbered by its cell (0 for a selection); the whole drawing keeps
    // the reviewed pages.
    const pages = region.kind === 'drawing' ? PAGES : [{ ...PAGES[0], index: region.kind === 'page' ? region.index : 0 }]
    return { model_id: 'chemifree-pdf-1', result: { content: PDF, media_type: 'application/pdf', page_count: pages.length, pages,
      font_bundle: 'chemifree-raster-fonts-1', snapshot, region } }
  },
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
  // The check sets the selection and reopens the drawing through this handle.
  useEffect(() => { window.harness = { editor } })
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
    name: 'region-export-check-fixture',
    configureServer(vite) {
      vite.middlewares.use('/region-export-check', async (_request, response) => {
        const html = await vite.transformIndexHtml('/region-export-check', '<!doctype html><html><head><title>Export region check</title><meta name="viewport" content="width=device-width, initial-scale=1"></head><body><div id="root"></div><script type="module" src="/region-export-harness.tsx"></script></body></html>')
        response.setHeader('content-type', 'text/html')
        response.end(html)
      })
    },
    resolveId(id) { if (id === '/region-export-harness.tsx') return id },
    load(id) { if (id === '/region-export-harness.tsx') return fixture },
  }],
})

// Runs in the page before its scripts. The print dialog and window opening are observable; the download is Chromium's own.
function installBrowserStubs() {
  window.printCalls = 0
  window.print = () => { window.printCalls += 1 }
  window.openCalls = 0
  window.open = () => { window.openCalls += 1; return null }
}

function reply(request, fields) {
  return { contract: 1, envelope: 'operation_result', request_id: request.request_id, operation: request.operation,
    profile: 'preserve-semantics', diagnostics: [], ...fields }
}

// A drawn reply. Its region is the one the request named, or the whole drawing, which the client accepts as no region.
function drawnReply(control, request) {
  const build = RESULTS[request.parameters.format]
  assert.ok(build, `unexpected picture format ${request.parameters.format}`)
  const snapshot = documentState(control.setup)
  const drawn = build(request, snapshot, request.parameters.region ?? { kind: 'drawing' })
  return reply(request, {
    document_revision: snapshot.document.revision, model_id: drawn.model_id, outcome: 'partial',
    loss_report: control.mode === 'consent' ? [REGION_LOSS] : [CHEMICAL_LOSS], result: drawn.result,
  })
}

function consentReply(request) {
  return reply(request, {
    document_revision: null, outcome: 'error', loss_report: [], result: null,
    diagnostics: [{ code: 'loss_consent_required', message: 'Writing this region needs the region crossing loss accepted.',
      details: { features: ['region_crossing'], losses: [REGION_LOSS], loss_digest: DIGEST } }],
  })
}

function refusalReply(request, code) {
  const { outcome, message } = REFUSALS[code]
  return reply(request, { document_revision: null, outcome, loss_report: [], result: null, diagnostics: [{ code, message }] })
}

// The mode of a case is 'ok', 'consent' (losses need the digest) or one refusal code.
function exportReply(control, request) {
  if (REFUSALS[control.mode]) return refusalReply(request, control.mode)
  if (control.mode === 'consent' && request.parameters.accepted_losses !== DIGEST) return consentReply(request)
  return drawnReply(control, request)
}

function fulfill(route, body) {
  return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body) })
}

async function answer(route, control) {
  const path = new URL(route.request().url()).pathname
  if (path === '/api/v1/session') return fulfill(route, { header: 'x-chemifree-session', token: 'region-export-check' })
  if (path === '/api/v1/documents' || path === '/api/v1/trash') return fulfill(route, { api_version: 'v1', documents: [], unreadable: [] })
  if (path === '/api/v1/documents/drawing') return fulfill(route, documentState(control.setup))
  assert.equal(path, '/api/v1/operations', `unexpected request ${path}`)
  const request = route.request().postDataJSON()
  control.requests.push(request)
  assert.equal(request.operation, 'document.export', 'the Export card only exports')
  const hold = control.hold
  control.hold = null
  if (hold) await hold.released
  return fulfill(route, exportReply(control, request))
}

// Holds the next export reply until the test releases it, so the region can change while that request is in flight.
function holdNextReply(control) {
  const hold = {}
  hold.released = new Promise((resolve) => { hold.release = resolve })
  control.hold = hold
  return hold
}

// The Export card's controls, found the way a person finds them.
function controls(panel) {
  return {
    format: panel.getByRole('combobox', { name: 'Export format', exact: true }),
    region: panel.getByRole('combobox', { name: 'Region', exact: true }),
  }
}

function pictureControls(panel, picture) {
  return {
    preview: panel.getByRole('button', { name: picture.preview, exact: true }),
    accept: panel.getByRole('button', { name: picture.accept, exact: true }),
    download: panel.getByRole('button', { name: picture.download, exact: true }),
    offer: panel.getByTestId(picture.offer),
    written: panel.getByTestId(picture.written),
  }
}

function printButton(page) {
  return page.getByRole('region', { name: 'Page setup', exact: true }).getByRole('button', { name: 'Print (PDF)', exact: true })
}

async function chooseFormat(panel, format) {
  await controls(panel).format.selectOption(format)
}

// Waits until the option is enabled, because a person can only choose an enabled option.
async function chooseRegion(panel, value) {
  const region = controls(panel).region
  await region.locator(`option[value="${value}"]:not([disabled])`).waitFor({ state: 'attached' })
  await region.selectOption(value)
}

// The options of the Region select as a person reads them: their value, their text and whether they are disabled.
function readRegionOptions(panel) {
  return controls(panel).region.locator('option').evaluateAll((options) =>
    options.map((option) => ({ value: option.value, text: option.textContent, disabled: option.disabled })))
}

// The options over the two page cells of TWO_CELLS, with Selection disabled or enabled.
function twoCellOptions({ selectionDisabled }) {
  return [
    { value: 'drawing', text: 'Whole drawing', disabled: false },
    { value: 'page-0', text: 'Page 1 (row 1, column 1)', disabled: false },
    { value: 'page-1', text: 'Page 2 (row 1, column 2)', disabled: false },
    { value: 'selection', text: 'Selection', disabled: selectionDisabled },
  ]
}

// Sets the editor's live selection, as a selection on the canvas does.
function setSelection(page, ids) {
  return page.evaluate((selected) => window.harness.editor.setSelection(new Set(selected)), ids)
}

// Playwright waits for elements, not for a select's value or its option texts, so the page is asked until they match.
function waitForRegionValue(page, value) {
  return page.waitForFunction((expected) => document.getElementById('export-region')?.value === expected, value)
}

function waitForRegionTexts(page, texts) {
  return page.waitForFunction((expected) => {
    const options = [...(document.getElementById('export-region')?.options ?? [])]
    return JSON.stringify(options.map((option) => option.textContent)) === JSON.stringify(expected)
  }, texts)
}

// Presses the preview of a picture format and waits for the prepared picture.
async function previewPicture(panel, picture) {
  const c = pictureControls(panel, picture)
  await c.preview.click()
  await c.written.waitFor()
}

// Two frames after a reply settles, so a change that a late reply would make has time to appear.
function twoAnimationFrames(page) {
  return page.evaluate(() => new Promise((resolve) => { requestAnimationFrame(() => requestAnimationFrame(() => resolve(undefined))) }))
}

async function assertDownloaded(download, picture) {
  assert.equal(download.suggestedFilename(), picture.file)
  assert.deepEqual(await readFile(await download.path()), picture.bytes, `${picture.file} holds the bytes the service returned`)
}

function regionCase(name, mode, run, setup = TWO_CELLS) {
  return { name, mode, run, setup }
}

const cases = [
  ...PICTURES.map((picture) => regionCase(`${picture.option} shows the Region select: Whole drawing, one option per page cell, and Selection until an item is selected`, 'ok', async ({ page, panel }) => {
    await chooseFormat(panel, picture.format)
    assert.equal(await controls(panel).region.inputValue(), 'drawing', 'Whole drawing is the region when the card opens')
    assert.deepEqual(await readRegionOptions(panel), twoCellOptions({ selectionDisabled: true }),
      'one option per page cell, and Selection is disabled while nothing is selected')
    await setSelection(page, ['a1'])
    await controls(panel).region.locator('option[value="selection"]:not([disabled])').waitFor({ state: 'attached' })
    assert.deepEqual(await readRegionOptions(panel), twoCellOptions({ selectionDisabled: false }),
      'Selection is enabled once an item is selected')
  })),
  ...PICTURES.map((picture) => regionCase(`${picture.option} without a page setup offers Whole drawing and Selection only`, 'ok', async ({ panel }) => {
    await chooseFormat(panel, picture.format)
    assert.deepEqual(await readRegionOptions(panel), [
      { value: 'drawing', text: 'Whole drawing', disabled: false },
      { value: 'selection', text: 'Selection', disabled: true },
    ], 'no page cell is offered without a page setup')
  }, null)),
  ...[{ format: 'mol', label: 'MOL' }, { format: 'smiles', label: 'SMILES' }].map(({ format, label }) =>
    regionCase(`${label} has no Region select`, 'ok', async ({ panel }) => {
      await chooseFormat(panel, format)
      assert.equal(await controls(panel).region.count(), 0, 'the region applies only to the SVG, PNG and PDF formats')
    })),
  ...PICTURES.map((picture) => regionCase(`${picture.option} sends the request without a region for Whole drawing`, 'ok', async ({ panel, control }) => {
    await chooseFormat(panel, picture.format)
    await previewPicture(panel, picture)
    assert.deepEqual(control.requests.map((request) => request.parameters), [picture.whole], 'Whole drawing adds no region parameter')
  })),
  ...PICTURES.map((picture) => regionCase(`${picture.option} sends Page 2 as the page region with index 1`, 'ok', async ({ panel, control }) => {
    await chooseFormat(panel, picture.format)
    await chooseRegion(panel, 'page-1')
    await previewPicture(panel, picture)
    assert.deepEqual(control.requests.map((request) => request.parameters), [{ ...picture.whole, region: PAGE_2 }],
      'the other parameters, including the PNG resolution and background, are unchanged')
  })),
  ...PICTURES.map((picture) => regionCase(`changing the region drops a prepared ${picture.option} and sends no request`, 'ok', async ({ panel, control }) => {
    const c = pictureControls(panel, picture)
    await chooseFormat(panel, picture.format)
    await previewPicture(panel, picture)
    await c.download.waitFor()
    await chooseRegion(panel, 'page-1')
    await c.download.waitFor({ state: 'detached' })
    assert.equal(await c.written.count(), 0, 'the prepared picture is dropped with the region')
    assert.equal(control.requests.length, 1, 'changing the region sends no request')
  })),
  ...PICTURES.flatMap((picture) => [
    { mode: 'ok', late: 'picture reply' },
    { mode: 'consent', late: 'loss offer' },
  ].map(({ mode, late }) => regionCase(`a late ${late} for ${picture.option} is dropped after the region changes`, mode, async ({ page, panel, control }) => {
    const c = pictureControls(panel, picture)
    const hold = holdNextReply(control)
    await chooseFormat(panel, picture.format)
    // Waits, with Playwright's timeout, until the page has sent the request, so the region changes while it is in flight.
    const sent = page.waitForRequest((request) => new URL(request.url()).pathname === '/api/v1/operations')
    await c.preview.click()
    await sent
    await chooseRegion(panel, 'page-1')
    const replied = page.waitForResponse((response) => new URL(response.url()).pathname === '/api/v1/operations')
    hold.release()
    await replied
    await twoAnimationFrames(page)
    assert.equal(control.requests.length, 1, 'the late reply answers the one preview')
    assert.equal(await c.written.count(), 0, 'the late reply prepares no picture')
    assert.equal(await c.offer.count(), 0, 'the late reply offers no losses')
    assert.equal(await c.download.count(), 0, 'the late reply offers no download')
  }))),
  regionCase('the download recheck resends the selection frozen at the preview, not the live selection', 'ok', async ({ page, panel, control }) => {
    const c = pictureControls(panel, PNG_PICTURE)
    await chooseFormat(panel, 'png')
    await setSelection(page, ['a1'])
    await chooseRegion(panel, 'selection')
    await previewPicture(panel, PNG_PICTURE)
    await setSelection(page, ['a2'])
    const [download] = await Promise.all([page.waitForEvent('download'), c.download.click()])
    await assertDownloaded(download, PNG_PICTURE)
    assert.deepEqual(control.requests.map((request) => request.parameters), [
      { ...PNG_PICTURE.whole, region: selectionOf(['a1']) },
      { ...PNG_PICTURE.whole, region: selectionOf(['a1']) },
    ], 'the preview and the recheck both carry the selection frozen at the preview')
  }),
  regionCase('accepting a loss offer resends the selection frozen when its preview started', 'consent', async ({ page, panel, control, downloads }) => {
    const c = pictureControls(panel, PNG_PICTURE)
    await chooseFormat(panel, 'png')
    await setSelection(page, ['a1'])
    await chooseRegion(panel, 'selection')
    await c.preview.click()
    await c.offer.waitFor()
    const group = panel.getByRole('group', { name: 'Losses to accept before writing', exact: true })
    assert.equal(await group.locator('[data-feature="region_crossing"]').count(), 1, 'the offer lists the region crossing loss')
    assert.equal(downloads.length, 0, 'nothing is saved before the losses are accepted')
    await setSelection(page, ['a2'])
    await c.accept.click()
    await c.written.waitFor()
    const [download] = await Promise.all([page.waitForEvent('download'), c.download.click()])
    await assertDownloaded(download, PNG_PICTURE)
    assert.deepEqual(control.requests.map((request) => request.parameters), [
      { ...PNG_PICTURE.whole, region: selectionOf(['a1']) },
      { ...PNG_PICTURE.whole, region: selectionOf(['a1']), accepted_losses: DIGEST },
      { ...PNG_PICTURE.whole, region: selectionOf(['a1']), accepted_losses: DIGEST },
    ], 'the accept and the recheck carry the selection frozen at the preview')
  }),
  ...[
    { label: 'Page 2', value: 'page-1', ids: [], region: PAGE_2 },
    { label: 'the selection', value: 'selection', ids: ['a1'], region: selectionOf(['a1']) },
  ].map(({ label, value, ids, region }) => regionCase(`Print (PDF) follows the region the Export card chose: ${label}`, 'ok', async ({ context, page, panel, control }) => {
    const tabs = context.pages().length
    await setSelection(page, ids)
    await chooseFormat(panel, 'svg')
    await chooseRegion(panel, value)
    const [download] = await Promise.all([page.waitForEvent('download'), printButton(page).click()])
    const c = controls(panel)
    assert.equal(await c.format.inputValue(), 'pdf', 'Print (PDF) chooses the PDF document format')
    assert.equal(await c.region.inputValue(), value, 'the region the Export card chose is kept')
    await assertDownloaded(download, PDF_PICTURE)
    assert.equal(await page.evaluate(() => window.printCalls), 0, 'the browser print dialog is never opened')
    assert.equal(await page.evaluate(() => window.openCalls), 0, 'no tab is opened by window.open')
    assert.equal(context.pages().length, tabs, 'no tab is opened')
    assert.deepEqual(control.requests.map((request) => request.parameters), [
      { ...PDF_PICTURE.whole, region },
      { ...PDF_PICTURE.whole, region },
    ], 'the print previews and rechecks the region chosen in the Export card')
  })),
  regionCase('a chosen page that disappears falls back to Whole drawing and stays there', 'ok', async ({ page, panel, control }) => {
    await chooseFormat(panel, 'svg')
    await chooseRegion(panel, 'page-1')
    control.setup = ONE_CELL
    await page.evaluate(() => window.harness.editor.open('drawing'))
    await waitForRegionValue(page, 'drawing')
    assert.deepEqual(await readRegionOptions(panel), [
      { value: 'drawing', text: 'Whole drawing', disabled: false },
      { value: 'page-0', text: 'Page 1 (row 1, column 1)', disabled: false },
      { value: 'selection', text: 'Selection', disabled: true },
    ], 'the page that no longer exists is not offered')
    await previewPicture(panel, SVG_PICTURE)
    assert.deepEqual(control.requests.map((request) => request.parameters), [SVG_PICTURE.whole],
      'the next preview sends the whole drawing')
    control.setup = TWO_CELLS
    await page.evaluate(() => window.harness.editor.open('drawing'))
    await waitForRegionTexts(page, ['Whole drawing', 'Page 1 (row 1, column 1)', 'Page 2 (row 1, column 2)', 'Selection'])
    assert.equal(await controls(panel).region.inputValue(), 'drawing', 'the region stays Whole drawing when the page comes back')
  }),
  ...[
    { code: 'page_index_out_of_range', picture: SVG_PICTURE, value: 'page-1', ids: [] },
    { code: 'page_setup_missing', picture: PNG_PICTURE, value: 'page-1', ids: [] },
    { code: 'selection_unknown', picture: PDF_PICTURE, value: 'selection', ids: ['a1'] },
    { code: 'region_empty', picture: SVG_PICTURE, value: 'selection', ids: ['a1'] },
  ].map(({ code, picture, value, ids }) => regionCase(`${code} shows the service message as the only alert and prepares nothing for ${picture.option}`, code, async ({ page, panel, control }) => {
    const c = pictureControls(panel, picture)
    const { message } = REFUSALS[code]
    await setSelection(page, ids)
    await chooseFormat(panel, picture.format)
    await chooseRegion(panel, value)
    await c.preview.click()
    await panel.getByRole('alert').getByText(message, { exact: true }).waitFor()
    assert.equal(await panel.getByRole('alert').textContent(), message, 'the alert text is the service message')
    assert.equal(control.requests.length, 1, 'the refusal comes from one request')
    assert.equal(await c.written.count(), 0, 'a refusal prepares no picture')
    assert.equal(await c.offer.count(), 0, 'a refusal offers no losses')
    assert.equal(await c.download.count(), 0, 'a refusal offers no download')
  })),
]

// Each case gets its own page, so no case depends on the state or the order of another.
async function runCase(context, url, testCase) {
  const control = { mode: testCase.mode, setup: testCase.setup, requests: [], hold: null }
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
    await page.waitForFunction(() => window.harness !== undefined)
    await testCase.run({ context, page, panel, control, downloads })
    assert.deepEqual(errors, [], `${testCase.name}: the page reported errors`)
  } finally {
    await page.close()
  }
}

// REGION_CHECK_CASE selects the cases whose name contains it, for one-case runs. Unset, all cases run.
const only = process.env.REGION_CHECK_CASE ?? ''
const selected = cases.filter((testCase) => testCase.name.includes(only))
assert.ok(selected.length > 0, `no case matches REGION_CHECK_CASE=${only}`)

let browser
try {
  await server.listen()
  const address = server.httpServer.address()
  assert.ok(address && typeof address !== 'string')
  const url = `http://127.0.0.1:${address.port}/region-export-check`
  browser = await chromium.launch({ executablePath: process.env.CHEMIFREE_BROWSER, headless: true })
  const context = await browser.newContext({ viewport: { width: 1000, height: 800 } })
  await keepRequestInterception(context)
  for (const testCase of selected) {
    await runCase(context, url, testCase)
    console.log(`ok - ${testCase.name}`)
  }
  console.log(`Export region checks passed: ${selected.length} cases.`)
} finally {
  await browser?.close()
  await server.close()
}
