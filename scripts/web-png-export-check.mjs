// Real PNG picture export panel, client, hook and editor in Chromium; only HTTP and the browser clipboard
// are replaced, and the download is Chromium's own. It checks the panel's boundaries: settings and their
// refusals, consent, the whole-drawing request, the blob preview, the download recheck, the reviewed
// clipboard write and the service refusals. The rasterizer and its bundled fonts are checked by the service.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'

import { keepRequestInterception } from './lib/request-interception.mjs'

// A one-pixel PNG in canonical base64, as the client requires. The preview decodes it, so it is 1 by 1.
const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=='
const PNG_BYTES = Buffer.from(PNG, 'base64')
assert.equal(PNG_BYTES.toString('base64'), PNG, 'the fixture is canonical base64')
assert.equal(PNG_BYTES.readUInt32BE(16), 1, 'the fixture is one pixel wide')
assert.equal(PNG_BYTES.readUInt32BE(20), 1, 'the fixture is one pixel high')

const DIGEST = 'c'.repeat(64)
const PREPARED_150_WHITE = 'Prepared a PNG picture of 63 × 25 px at 150 dpi on a white background (model chemifree-png-1, font bundle chemifree-raster-fonts-1).'
// The service refusals as the client reads them. The panel must show each message unchanged.
const REFUSALS = {
  png_too_large: { outcome: 'error', message: 'The picture would be 20000 x 40 px; at most 16384 px a side and 4194304 px in all are drawn.' },
  png_empty_drawing: { outcome: 'error', message: 'The drawing is empty: there is nothing to rasterize.' },
  png_rasterizer_unavailable: { outcome: 'unsupported', message: 'No PNG rasterizer is connected. No picture was drawn.' },
}
const CHEMICAL_LOSS = { feature: 'chemical_graph', source_path: 'document.atoms', disposition: 'dropped', reason: 'The picture keeps no chemical graph.', semantic_impact: 'chemistry' }
const FONT_LOSS = { feature: 'raster_font_substituted', source_path: 'document.settings.label_font', disposition: 'normalized', reason: 'A bundled face stands in for the label font.', semantic_impact: 'rendering' }
const GLYPH_LOSS = { feature: 'raster_glyph_missing', source_path: 'document.atoms.a1', disposition: 'dropped', reason: 'No bundled face has this character.', semantic_impact: 'rendering' }

const settings = { bond_length_pt: 30, line_width_pt: 1.2, label_font: 'sans-serif', label_weight: 'normal', label_style: 'normal', label_underline: false, label_outline: false, label_shadow: false, label_size_pt: 12, carbon_labels: 'default', display_unit: 'pt' }
const atom = (id, x) => ({ id, element: 'C', kind: 'element', query: null, charge: 0, isotope: null,
  hydrogens: { mode: 'inferred' }, radical: 'none', attachment_points: [], position: { x, y: 0 } })
const state = { api_version: 'v1', document: { id: 'drawing', title: 'Two atoms', revision: 3,
  atoms: [atom('a1', 0), atom('a2', 30)], bonds: [{ id: 'b1', begin: 'a1', end: 'a2', order: 'single', query: null, mark: null }],
  stereo: { atoms: [], bonds: [], groups: [] }, molecule: { id: 'm1' }, settings,
  scene: { pages: [{ id: 'p1' }], instances: [{ id: 's1', page: 'p1', molecule: 'm1', positions: [{ atom: 'a1', x: 0, y: 0 }, { atom: 'a2', x: 30, y: 0 }] }],
    roots: ['s1'], objects: [{ kind: 'instance', id: 's1', parent: null, molecule: 'm1' }], references: [] }, selection: { objects: [], atoms: [], bonds: [] } },
  session: { saved_revision: 3, unsaved_changes: false, undo_depth: 0, redo_depth: 0, draft_revision: null }, recovery: null, notes: [] }

const fixture = `
import React, { useEffect } from 'react'
import { createRoot } from 'react-dom/client'
import { ExportCard } from '/src/components/export-card.tsx'
import { useDocumentEditor } from '/src/hooks/use-document-editor.ts'
import '/src/index.css'
function Harness() {
  const editor = useDocumentEditor()
  useEffect(() => { void editor.open('drawing') }, [])
  window.pngHarness = { editor }
  return <main className="p-4">
    {editor.current && <ExportCard key={'export-' + editor.current.document.id} document={editor.current.document} editor={editor} />}
  </main>
}
createRoot(document.getElementById('root')).render(<Harness />)
`
const server = await createServer({
  root: fileURLToPath(new URL('../apps/web', import.meta.url)),
  configFile: fileURLToPath(new URL('../apps/web/vite.config.ts', import.meta.url)),
  server: { host: '127.0.0.1', port: 0, strictPort: false },
  plugins: [{
    name: 'png-export-check-fixture',
    configureServer(vite) {
      vite.middlewares.use('/png-export-check', async (_request, response) => {
        const html = await vite.transformIndexHtml('/png-export-check', '<!doctype html><html><head><title>PNG export check</title><meta name="viewport" content="width=device-width, initial-scale=1"></head><body><div id="root"></div><script type="module" src="/png-export-harness.tsx"></script></body></html>')
        response.setHeader('content-type', 'text/html')
        response.end(html)
      })
    },
    resolveId(id) { if (id === '/png-export-harness.tsx') return id },
    load(id) { if (id === '/png-export-harness.tsx') return fixture },
  }],
})

// Runs in the page before its scripts. The clipboard, ClipboardItem and blob revocation are observable.
function installBrowserStubs() {
  window.pngClipboard = { writes: [], textWrites: 0, reads: 0, mode: 'ok' }
  window.pngRevoked = []
  window.ClipboardItem = class {
    constructor(items) {
      this.items = items
      this.types = Object.keys(items)
    }
  }
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: {
    readText: async () => {
      window.pngClipboard.reads += 1
      throw new Error('Copy must not read the clipboard.')
    },
    writeText: () => {
      window.pngClipboard.textWrites += 1
      return Promise.resolve()
    },
    write: (items) => {
      const clipboard = window.pngClipboard
      const entry = { types: items[0].types, active: navigator.userActivation.isActive, bytes: null }
      clipboard.writes.push(entry)
      if (clipboard.mode === 'deny') return Promise.reject(new Error('Permission denied.'))
      return items[0].items['image/png'].arrayBuffer().then((buffer) => {
        entry.bytes = [...new Uint8Array(buffer)]
      })
    },
  } })
  const revoke = URL.revokeObjectURL.bind(URL)
  URL.revokeObjectURL = (url) => {
    window.pngRevoked.push(url)
    revoke(url)
  }
}

function reply(request, fields) {
  return { contract: 1, envelope: 'operation_result', request_id: request.request_id, operation: request.operation,
    profile: 'preserve-semantics', diagnostics: [], ...fields }
}

function pictureReply(request) {
  const { dpi, background } = request.parameters
  return reply(request, {
    document_revision: state.document.revision, model_id: 'chemifree-png-1', outcome: 'partial',
    loss_report: [CHEMICAL_LOSS, FONT_LOSS],
    result: {
      content: PNG, media_type: 'image/png', view_box: { x: 0, y: 0, width: 30, height: 12 },
      font_table: 'chemifree-label-advance-1', width_px: Math.ceil(30 * dpi / 72), height_px: Math.ceil(12 * dpi / 72),
      dpi, background, font_bundle: 'chemifree-raster-fonts-1', snapshot: state,
    },
  })
}

function consentReply(request) {
  return reply(request, {
    document_revision: null, outcome: 'error', loss_report: [], result: null,
    diagnostics: [{ code: 'loss_consent_required', message: 'Writing this PNG needs the raster glyph loss accepted.',
      details: { features: ['raster_glyph_missing'], losses: [GLYPH_LOSS], loss_digest: DIGEST } }],
  })
}

function refusalReply(request, code) {
  const { outcome, message } = REFUSALS[code]
  return reply(request, { document_revision: null, outcome, loss_report: [], result: null, diagnostics: [{ code, message }] })
}

function exportReply(mode, request) {
  if (mode === 'consent' && request.parameters.accepted_losses !== DIGEST) return consentReply(request)
  if (mode === 'ok' || mode === 'consent') return pictureReply(request)
  return refusalReply(request, mode)
}

function fulfill(route, body) {
  return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body) })
}

async function answer(route, control) {
  const path = new URL(route.request().url()).pathname
  if (path === '/api/v1/session') return fulfill(route, { header: 'x-chemifree-session', token: 'png-export-check' })
  if (path === '/api/v1/documents' || path === '/api/v1/trash') return fulfill(route, { api_version: 'v1', documents: [], unreadable: [] })
  if (path === '/api/v1/documents/drawing') return fulfill(route, state)
  assert.equal(path, '/api/v1/operations', `unexpected request ${path}`)
  const request = route.request().postDataJSON()
  control.requests.push(request)
  assert.equal(request.operation, 'document.export', 'the PNG panel only exports')
  return fulfill(route, exportReply(control.mode, request))
}

// The panel's controls, found the way a person finds them.
function controls(panel) {
  return {
    format: panel.getByRole('combobox', { name: 'Export format', exact: true }),
    dpi: panel.getByLabel('Resolution (dpi)', { exact: true }),
    background: panel.getByLabel('Background', { exact: true }),
    note: panel.getByTestId('png-export-note'),
    preview: panel.getByRole('button', { name: 'Preview PNG picture', exact: true }),
    accept: panel.getByRole('button', { name: 'Accept these losses and preview PNG', exact: true }),
    download: panel.getByRole('button', { name: 'Download PNG', exact: true }),
    copy: panel.getByRole('button', { name: 'Copy PNG image', exact: true }),
    offer: panel.getByTestId('png-export-offer'),
    written: panel.getByTestId('png-export-written'),
    image: panel.getByTestId('png-export-preview'),
  }
}

async function previewPicture(c) {
  await c.preview.click()
  await c.written.waitFor()
}

async function previewAndAccept(c) {
  await c.preview.click()
  await c.offer.waitFor()
  await c.accept.click()
  await c.written.waitFor()
}

async function assertPreviewDecodes(c) {
  assert.ok((await c.image.getAttribute('src'))?.startsWith('blob:'), 'the preview is a blob URL')
  assert.deepEqual(await c.image.evaluate(async (node) => {
    await node.decode()
    return [node.naturalWidth, node.naturalHeight]
  }), [1, 1], 'the preview decodes to the prepared picture')
}

// A changed resolution or background drops everything prepared for the old settings, and sends nothing.
async function assertSettingsChangeDropped(c, control, sent) {
  assert.equal(await c.download.count(), 0, 'the prepared picture is no longer downloadable')
  assert.equal(await c.copy.count(), 0, 'the prepared picture is no longer copyable')
  assert.equal(await c.image.count(), 0, 'the preview is gone')
  assert.equal(await c.written.count(), 0, 'the prepared picture is gone')
  assert.equal(control.requests.length, sent, 'the change sends nothing')
}

function pngCase(name, mode, run) {
  return { name, mode, run }
}

const INVALID_RESOLUTIONS = ['71', '601', '']
const COPY_UNAVAILABLE = [
  ['ClipboardItem is missing', () => { window.ClipboardItem = undefined }],
  ['clipboard.write is missing', () => {
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { readText: navigator.clipboard.readText, writeText: navigator.clipboard.writeText } })
  }],
]

const cases = [
  pngCase('choosing PNG picture sends nothing and shows 96 dpi on a transparent background', 'ok', async ({ panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('png')
    assert.equal(control.requests.length, 0, 'choosing a format sends nothing')
    assert.equal(await c.dpi.inputValue(), '96')
    assert.equal(await c.dpi.getAttribute('aria-invalid'), 'false')
    assert.equal(await c.background.inputValue(), 'transparent')
    assert.equal(await c.preview.isEnabled(), true)
    assert.equal(await c.image.count(), 0)
    assert.equal(await c.download.count(), 0)
    assert.equal(await c.copy.count(), 0)
    assert.ok((await c.note.textContent())?.includes('always the whole drawing'), 'the note says the picture is the whole drawing')
  }),
  ...INVALID_RESOLUTIONS.map((value) => pngCase(`resolution ${JSON.stringify(value)} marks the field invalid and disables Preview`, 'ok', async ({ panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('png')
    await c.dpi.fill(value)
    assert.equal(await c.dpi.getAttribute('aria-invalid'), 'true')
    assert.equal(await c.preview.isDisabled(), true, 'an invalid resolution cannot be previewed')
    await c.dpi.fill('150')
    assert.equal(await c.dpi.getAttribute('aria-invalid'), 'false')
    assert.equal(await c.preview.isEnabled(), true)
    assert.equal(control.requests.length, 0, 'an invalid resolution sends nothing')
  })),
  pngCase('consent offers the losses first, and the picture is the whole drawing even with a selection', 'consent', async ({ page, panel, control }) => {
    const c = controls(panel)
    await page.evaluate(() => window.pngHarness.editor.setSelection(new Set(['a1'])))
    await c.format.selectOption('png')
    await c.dpi.fill('150')
    await c.background.selectOption('white')
    await c.preview.click()
    await c.offer.waitFor()
    assert.equal(await c.offer.locator('[data-feature="raster_glyph_missing"]').count(), 1, 'the offer lists the glyph loss')
    assert.equal(await c.image.count(), 0, 'nothing is previewed before the losses are accepted')
    assert.equal(await c.download.count(), 0, 'nothing is downloadable before the losses are accepted')
    assert.equal(await c.copy.count(), 0, 'nothing is copyable before the losses are accepted')
    assert.equal(control.requests.length, 1)
    assert.deepEqual(control.requests[0].parameters, { format: 'png', document_id: 'drawing', dpi: 150, background: 'white' }, 'the request is the whole drawing at the chosen settings')
    await c.accept.click()
    await c.written.waitFor()
    assert.equal(control.requests.length, 2)
    assert.deepEqual(control.requests[1].parameters, { format: 'png', document_id: 'drawing', dpi: 150, background: 'white', accepted_losses: DIGEST }, 'the accepted digest is sent with the same request')
    assert.equal(await c.offer.count(), 0, 'the offer is replaced by the prepared picture')
    await c.written.getByText(PREPARED_150_WHITE, { exact: true }).waitFor()
    await assertPreviewDecodes(c)
    assert.equal(await c.written.locator('[data-feature="raster_font_substituted"]').count(), 1, 'the raster font loss is listed')
    assert.equal(await c.written.locator('[data-feature="chemical_graph"]').count(), 1, 'the chemical graph loss is listed')
  }),
  pngCase('Download PNG saves chemifree.png with the reviewed bytes after rechecking the same request', 'consent', async ({ page, panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('png')
    await c.dpi.fill('150')
    await c.background.selectOption('white')
    await previewAndAccept(c)
    const accepted = control.requests.at(-1)
    const [download] = await Promise.all([page.waitForEvent('download'), c.download.click()])
    assert.equal(download.suggestedFilename(), 'chemifree.png')
    assert.deepEqual(await readFile(await download.path()), PNG_BYTES, 'the file holds the reviewed PNG bytes')
    assert.equal(control.requests.length, 3, 'the download asks the service once more')
    assert.deepEqual(control.requests[2].parameters, accepted.parameters, 'the recheck asks for the same picture with the same digest')
  }),
  pngCase('a changed resolution or background drops the prepared picture, its blob URL and a pending offer', 'ok', async ({ page, panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('png')
    await previewPicture(c)
    const firstSource = await c.image.getAttribute('src')
    let sent = control.requests.length
    await c.dpi.fill('200')
    await assertSettingsChangeDropped(c, control, sent)
    await page.waitForFunction((source) => window.pngRevoked.includes(source), firstSource)

    await previewPicture(c)
    const secondSource = await c.image.getAttribute('src')
    sent = control.requests.length
    await c.background.selectOption('white')
    await assertSettingsChangeDropped(c, control, sent)
    await page.waitForFunction((source) => window.pngRevoked.includes(source), secondSource)

    control.mode = 'consent'
    await c.preview.click()
    await c.offer.waitFor()
    sent = control.requests.length
    await c.background.selectOption('transparent')
    assert.equal(await c.offer.count(), 0, 'a changed background drops the pending offer')
    assert.equal(control.requests.length, sent, 'the change sends nothing')

    await c.preview.click()
    await c.offer.waitFor()
    sent = control.requests.length
    await c.dpi.fill('150')
    assert.equal(await c.offer.count(), 0, 'a changed resolution drops the pending offer')
    assert.equal(control.requests.length, sent, 'the change sends nothing')
  }),
  pngCase('Copy PNG image writes one image/png item with the reviewed bytes and sends no request', 'ok', async ({ page, panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('png')
    await previewPicture(c)
    const sent = control.requests.length
    await c.copy.click()
    await panel.getByText('PNG image copied.', { exact: true }).waitFor()
    assert.deepEqual(await page.evaluate(() => window.pngClipboard.writes), [{ types: ['image/png'], active: true, bytes: [...PNG_BYTES] }], 'one image/png item with the reviewed bytes, written during the click')
    assert.equal(control.requests.length, sent, 'copying sends no export request')
    assert.deepEqual(await page.evaluate(() => [window.pngClipboard.textWrites, window.pngClipboard.reads]), [0, 0], 'copying never writes or reads text')
  }),
  pngCase('a rejected image write shows an alert that points to Download PNG and writes no text', 'ok', async ({ page, panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('png')
    await previewPicture(c)
    const sent = control.requests.length
    await page.evaluate(() => { window.pngClipboard.mode = 'deny' })
    await c.copy.click()
    await panel.getByRole('alert').getByText('The PNG image was not copied: Permission denied. Use Download PNG instead.', { exact: true }).waitFor()
    assert.equal(await panel.getByText('PNG image copied.', { exact: true }).count(), 0)
    assert.equal(await page.evaluate(() => window.pngClipboard.writes.length), 1, 'the attempt is recorded once')
    assert.deepEqual(await page.evaluate(() => [window.pngClipboard.textWrites, window.pngClipboard.reads]), [0, 0], 'there is no text fallback')
    assert.equal(await c.download.count(), 1, 'the prepared picture stays downloadable')
    assert.equal(control.requests.length, sent, 'copying sends no export request')
  }),
  ...COPY_UNAVAILABLE.map(([label, remove]) => pngCase(`copy says to use Download PNG when the ${label}`, 'ok', async ({ page, panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('png')
    await previewPicture(c)
    const sent = control.requests.length
    await page.evaluate(remove)
    await c.copy.click()
    await panel.getByRole('alert').getByText('This browser cannot copy images. Use Download PNG instead.', { exact: true }).waitFor()
    assert.deepEqual(await page.evaluate(() => [window.pngClipboard.writes.length, window.pngClipboard.textWrites, window.pngClipboard.reads]), [0, 0, 0], 'nothing is written or read')
    assert.equal(control.requests.length, sent, 'copying sends no export request')
  })),
  ...Object.keys(REFUSALS).map((code) => pngCase(`${code} shows the service message and no picture`, code, async ({ panel, control }) => {
    const c = controls(panel)
    await c.format.selectOption('png')
    await c.preview.click()
    await panel.getByRole('alert').getByText(REFUSALS[code].message, { exact: true }).waitFor()
    assert.equal(control.requests.length, 1)
    assert.equal(await c.offer.count(), 0, 'a refusal offers no losses')
    assert.equal(await c.image.count(), 0, 'a refusal previews nothing')
    assert.equal(await c.download.count(), 0, 'a refusal offers no download')
    assert.equal(await c.copy.count(), 0, 'a refusal offers no copy')
  })),
]

// Each case gets its own page, so no case depends on the state or the order of another.
async function runCase(context, url, testCase) {
  const control = { mode: testCase.mode, requests: [] }
  const page = await context.newPage()
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  try {
    await page.route('**/api/v1/**', (route) => answer(route, control))
    await page.addInitScript(installBrowserStubs)
    await page.goto(url)
    const panel = page.getByRole('region', { name: 'Export', exact: true })
    await panel.waitFor()
    await testCase.run({ page, panel, control })
    assert.deepEqual(errors, [], `${testCase.name}: the page reported errors`)
  } finally {
    await page.close()
  }
}

// PNG_CHECK_CASE selects the cases whose name contains it, for one-case mutation runs. Unset, all cases run.
const only = process.env.PNG_CHECK_CASE ?? ''
const selected = cases.filter((testCase) => testCase.name.includes(only))
assert.ok(selected.length > 0, `no case matches PNG_CHECK_CASE=${only}`)

let browser
try {
  await server.listen()
  const address = server.httpServer.address()
  assert.ok(address && typeof address !== 'string')
  const url = `http://127.0.0.1:${address.port}/png-export-check`
  browser = await chromium.launch({ executablePath: process.env.CHEMIFREE_BROWSER, headless: true })
  const context = await browser.newContext({ viewport: { width: 1000, height: 800 } })
  await keepRequestInterception(context)
  for (const testCase of selected) {
    await runCase(context, url, testCase)
    console.log(`ok - ${testCase.name}`)
  }
  console.log(`PNG picture export panel checks passed: ${selected.length} cases.`)
} finally {
  await browser?.close()
  await server.close()
}
