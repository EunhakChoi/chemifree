// Real backend browser check of the Page setup card: the page controls over the real API, the page grid drawn from
// render.scene, and page moves and duplicates that are planned read-only and committed only by their Confirm.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'

const OPERATIONS = '/api/v1/operations'
const WEB_PORT = 5173
const A4 = { width: 595.2756, height: 841.8898 }
const MARGINS = { top: 36, right: 36, bottom: 36, left: 36 }
const SETUP_KEYS = ['columns', 'margins_pt', 'origin_pt', 'preset', 'rows', 'size_pt']
// The window in which the service answers a commit that a plan wrongly sent: a local request takes far less.
const COMMIT_WINDOW_MS = 1500

// The two page edits take one flow: the button plans, Confirm commits the plan's own input, Undo reverts it.
const EDITS = {
  move: {
    button: 'Move',
    confirm: 'Confirm move',
    operation: 'document.page_move',
    // This flow moves page 1 onto the empty page 2, so the plan names only the moving page.
    planStart: (from) => `Page ${from + 1}'s content moves by `,
    planEnd: ' Confirm to apply it as one edit.',
    done: 'Moved as one edit. Undo restores the pages.',
  },
  duplicate: {
    button: 'Duplicate',
    confirm: 'Confirm duplicate',
    operation: 'document.page_duplicate',
    planStart: (from, to) => `Page ${from + 1}'s content is copied onto page ${to + 1}, offset by `,
    planEnd: ' Confirm to add the copies as one edit.',
    done: 'Copied as one edit; the copies are selected. Undo removes them.',
  },
}

// The page controls are mounted as the document workspace mounts them, with the layout that the canvas reports.
// The harness exposes the editor so that the selection can be read; it adds no behavior of its own.
function harnessSource(id) {
  return `
import React,{useEffect,useState} from 'react'
import {createRoot} from 'react-dom/client'
import {PageOperations} from '/src/components/page-operations.tsx'
import {PageSetupCard} from '/src/components/page-setup-card.tsx'
import {StructureCanvas} from '/src/editor/structure-canvas.tsx'
import {EMPTY_SCENE_LAYOUT} from '/src/editor/scene-layout.ts'
import {useDocumentEditor} from '/src/hooks/use-document-editor.ts'
import '/src/index.css'
function Harness(){
 const editor=useDocumentEditor()
 const [scene,setScene]=useState(EMPTY_SCENE_LAYOUT)
 useEffect(()=>{void editor.open(${JSON.stringify(id)})},[])
 window.pagesHarness=editor
 const doc=editor.current?.document
 return <main>
  <output aria-label="Pages revision">{doc ? String(doc.revision) : 'none'}</output>
  <output aria-label="Pages busy">{String(editor.busy)}</output>
  <output aria-label="Pages error">{editor.error?.message ?? ''}</output>
  <button disabled={editor.busy} onClick={()=>void editor.undo()}>Undo</button>
  {doc&&<>
   <div style={{width:900,height:600}}>
    <StructureCanvas key={doc.id} document={doc} tool="select" element="C" bondKind="single" selection={editor.selection} onSelectionChange={editor.setSelection} activePlacement="s1" onActivePlacementChange={()=>{}} serviceGeneration={editor.serviceGeneration} onCommands={(commands)=>void editor.apply(commands)} onMark={()=>{}} onSceneLayout={setScene} disabled={editor.busy}/>
   </div>
   <PageSetupCard key={'pages-'+doc.id} document={doc} editor={editor}>
    <PageOperations key={'page-ops-'+doc.id} document={doc} editor={editor} scene={scene}/>
   </PageSetupCard>
  </>}
 </main>
}
createRoot(document.getElementById('root')).render(<Harness/>)
`
}

const work = mkdtempSync(join(tmpdir(), 'chemifree-pages-'))
let api
let server
let browser
let log = ''
let stage = 'building the API'
let passed = false
// What the browser did and what the service answered, printed only when the check fails.
let page
const errors = []
const requests = []
const responses = []
const failedRequests = []
const consoleMessages = []
try {
  execFileSync('cargo', ['build', '--locked', '--package', 'chemifree-api'], { stdio: 'inherit' })
  const metadata = JSON.parse(execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked'], { encoding: 'utf8' }))
  const env = { ...process.env, CHEMIFREE_DATA_DIR: work }
  delete env.CHEMIFREE_MODEL_DATA_ROOT
  delete env.CHEMIFREE_MODEL_TRUSTED_REGISTRY
  api = spawn(resolve(metadata.target_directory, 'debug', `chemifree-api${process.platform === 'win32' ? '.exe' : ''}`), ['--port', '0'], { env, stdio: ['ignore', 'ignore', 'pipe'] })
  const base = await new Promise((ready, reject) => {
    const timer = setTimeout(() => reject(new Error(`API startup timed out: ${log}`)), 15_000)
    api.once('error', (error) => { clearTimeout(timer); reject(error) })
    api.once('exit', (code) => { clearTimeout(timer); reject(new Error(`API exited (${code}): ${log}`)) })
    api.stderr.on('data', (data) => {
      log += data.toString()
      const match = log.match(/listening on (http:\/\/127\.0\.0\.1:\d+)/)
      if (match) { clearTimeout(timer); ready(match[1]) }
    })
  })
  const token = await (await fetch(`${base}/api/v1/session`)).json()
  const headers = { 'content-type': 'application/json', [token.header]: token.token, origin: base }
  const post = async (path, body) => {
    const response = await fetch(base + path, { method: 'POST', headers, body: JSON.stringify(body) })
    return { status: response.status, body: await response.json() }
  }
  const created = await post('/api/v1/documents', { request_id: crypto.randomUUID(), title: 'Page setup' })
  assert.equal(created.status, 201, JSON.stringify(created.body))
  const id = created.body.document.id
  const serverDocument = async () => (await (await fetch(`${base}/api/v1/documents/${id}`, { headers })).json()).document
  // Edits the drawing over HTTP, as another client would. The browser sees the edit only after it reloads or plans again.
  async function transact(commands) {
    const current = await serverDocument()
    const reply = await post(`/api/v1/documents/${id}/transactions`, { request_id: crypto.randomUUID(), expected_revision: current.revision, commands })
    assert.equal(reply.status, 200, JSON.stringify(reply.body))
    return reply.body.document
  }
  // The layout of the drawing as the service answers it: the view box, and the pages once there is a page setup.
  async function renderScene() {
    const reply = await post(OPERATIONS, { contract: 1, request_id: crypto.randomUUID(), profile: 'preserve-semantics', operation: 'render.scene', parameters: { document_id: id } })
    assert.equal(reply.body.outcome, 'ok', JSON.stringify(reply.body))
    return reply.body.result
  }
  // Two carbon atoms bonded at (100, 100) and (126, 115): the chain that page 1 holds.
  await transact([
    { op: 'add_atom', element: 'C', position: { x: 100, y: 100 } },
    { op: 'add_atom', element: 'C', position: { x: 126, y: 115 }, bond_to: { atom: '$0', order: 'single' } },
  ])

  stage = 'starting the web server'
  server = await createServer({
    root: fileURLToPath(new URL('../apps/web', import.meta.url)),
    configFile: fileURLToPath(new URL('../apps/web/vite.config.ts', import.meta.url)),
    // The API accepts the development origin on this port only (apps/api, the allowed local origins).
    server: { host: '127.0.0.1', port: WEB_PORT, strictPort: true, proxy: { '/api': base } },
    plugins: [{
      name: 'pages-check-fixture',
      configureServer(vite) {
        vite.middlewares.use('/pages-check', async (_request, response) => {
          response.setHeader('content-type', 'text/html')
          response.end(await vite.transformIndexHtml('/pages-check', '<!doctype html><html><head><title>Page setup check</title></head><body><div id="root"></div><script type="module" src="/pages-harness.tsx"></script></body></html>'))
        })
      },
      resolveId(path) { if (path === '/pages-harness.tsx') return path },
      load(path) { if (path === '/pages-harness.tsx') return harnessSource(id) },
    }],
  })
  await server.listen()
  const webBase = `http://127.0.0.1:${WEB_PORT}`

  stage = 'starting the browser'
  browser = await chromium.launch({ executablePath: process.env.CHEMIFREE_BROWSER, headless: true })
  page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('console', (message) => { if (message.type() === 'error' || message.type() === 'warning') consoleMessages.push(message.text()) })
  page.on('requestfailed', (request) => failedRequests.push(`${request.method()} ${request.url()} ${request.failure()?.errorText ?? ''}`))
  page.on('response', (response) => { if (response.request().method() === 'POST') responses.push(`${response.status()} ${new URL(response.url()).pathname}`) })
  // Every page edit and transaction the browser sends, in order.
  page.on('request', (request) => {
    const path = new URL(request.url()).pathname
    if (request.method() === 'POST' && (path === OPERATIONS || path.endsWith('/transactions'))) requests.push({ path, body: request.postDataJSON() })
  })

  const card = page.getByTestId('page-setup-card')
  const canvas = page.locator('svg[data-structure-canvas]')
  const field = (name) => card.getByRole('textbox', { name, exact: true })
  const item = (index) => card.getByTestId('page-list').locator(`li[data-page-index="${index}"]`)
  // The page_setup values the browser sent, in order: null for a removal.
  const setupsSent = () => requests
    .filter((request) => request.path.endsWith('/transactions'))
    .flatMap((request) => request.body.commands)
    .filter((command) => command.op === 'set_page_setup')
    .map((command) => command.page_setup)
  const isOperation = (request, operation) => request.method() === 'POST' && new URL(request.url()).pathname === OPERATIONS && request.postDataJSON()?.operation === operation
  const commitsSent = (kind) => requests.filter((request) => request.path === OPERATIONS && request.body.operation === EDITS[kind].operation)
  // Waits until the page shows `revision` and the editor is idle.
  const settle = (revision) => page.waitForFunction((expected) =>
    document.querySelector('[aria-label="Pages revision"]')?.textContent === String(expected) &&
    document.querySelector('[aria-label="Pages busy"]')?.textContent === 'false', revision)
  // Also waits until the canvas has laid out that revision, so that the page grid and the page list are of it.
  async function settleLayout(revision) {
    await settle(revision)
    await page.waitForFunction((expected) => document.querySelector('svg[data-structure-canvas]')?.getAttribute('data-scene-layout-revision') === String(expected), revision)
  }
  // One edit of the drawing: waits for its revision and layout, then reads the service's copy.
  async function afterEdit(revision) {
    await settleLayout(revision)
    return serverDocument()
  }
  async function choose(label, option) {
    await card.getByRole('combobox', { name: label, exact: true }).click()
    await page.getByRole('option', { name: option, exact: true }).click()
  }
  async function undo(revision) {
    await page.getByRole('button', { name: 'Undo', exact: true }).click()
    await settleLayout(revision)
  }
  // Set before a plan button is clicked: true when a commit of `kind` is answered within the window a plan would need.
  const commitAnsweredSoon = (kind) => page.waitForResponse((response) => isOperation(response.request(), EDITS[kind].operation), { timeout: COMMIT_WINDOW_MS }).then(() => true, () => false)
  // A plan changes nothing. A commit it wrongly sent is answered within the window, so the revision is read after that.
  async function expectNoCommit(kind, before, answeredSoon) {
    const answered = await answeredSoon
    assert.equal((await serverDocument()).revision, before.revision, `${kind} plan leaves the revision unchanged`)
    assert.equal(answered, false, `${kind} plan sends no commit`)
  }
  // Plans the edit, checks its text, and commits the plan's own input only when Confirm is clicked.
  async function planAndConfirm(kind, from, to) {
    const edit = EDITS[kind]
    const before = await serverDocument()
    const answeredSoon = commitAnsweredSoon(kind)
    await card.getByRole('button', { name: edit.button, exact: true }).click()
    await expectNoCommit(kind, before, answeredSoon)
    const result = page.getByTestId('page-op-result')
    await result.waitFor()
    const planText = (await result.textContent()).trim()
    assert.ok(planText.startsWith(edit.planStart(from, to)) && planText.endsWith(edit.planEnd), planText)
    await card.getByRole('button', { name: edit.confirm, exact: true }).click()
    const done = page.getByTestId('page-op-done')
    await done.waitFor()
    assert.equal((await done.textContent()).trim(), edit.done)
    await settleLayout(before.revision + 1)
    assert.equal(commitsSent(kind).length, 1, `${kind} Confirm sends one commit`)
    return { before, planText }
  }

  stage = 'turning pages on sends one default setup whose origin is the view box less the margins'
  const drawn = await serverDocument()
  const view = (await renderScene()).view_box
  await page.goto(`${webBase}/pages-check`)
  await settle(drawn.revision)
  const pagesSwitch = card.getByRole('switch', { name: 'Pages', exact: true })
  assert.equal(await pagesSwitch.getAttribute('aria-checked'), 'false')
  await pagesSwitch.click()
  let current = await afterEdit(drawn.revision + 1)
  let revision = current.revision
  const origin = { x: Math.floor(view.x - MARGINS.left), y: Math.floor(view.y - MARGINS.top) }
  const defaultSetup = { preset: 'a4', size_pt: A4, margins_pt: MARGINS, origin_pt: origin, columns: 1, rows: 1 }
  assert.deepEqual(current.page_setup, { ...defaultSetup, orientation: 'portrait' })
  assert.deepEqual(setupsSent(), [defaultSetup])

  stage = 'typed columns send the whole setup and keep the origin; the page list counts each page'
  await field('Columns').fill('2')
  await field('Columns').press('Enter')
  revision += 1
  current = await afterEdit(revision)
  assert.deepEqual(current.page_setup, { ...defaultSetup, columns: 2, orientation: 'portrait' })
  assert.deepEqual(setupsSent().at(-1), { ...defaultSetup, columns: 2 })
  assert.equal((await item(1).textContent()).trim(), 'Page 2 (row 1, column 2): 0 on the page, 0 crossing the printable area')
  assert.equal((await card.getByTestId('page-off-grid').textContent()).trim(), '0 outside every page')

  stage = 'the canvas draws each page under the chemistry, its printable area dashed, outside the pointer path'
  assert.equal(await page.locator('[data-page-grid] [data-page-cell]').count(), 2)
  const grid = page.locator('[data-page-grid]')
  assert.equal(await grid.getAttribute('pointer-events'), 'none')
  assert.equal(await grid.getAttribute('aria-hidden'), 'true')
  assert.equal(await canvas.evaluate((svg) => svg.firstElementChild?.hasAttribute('data-page-grid') ?? false), true)
  assert.equal(await page.locator('[data-page-grid] [data-page-cell="0"] rect.stroke-border').count(), 1)
  const printable = page.locator('[data-page-printable="0"]')
  assert.match(await printable.getAttribute('class'), /\bstroke-muted-foreground\b/)
  assert.notEqual(await printable.getAttribute('stroke-dasharray'), null)

  stage = 'paper size, orientation and a custom width each send the whole setup; Width is typed only for a custom size'
  await choose('Paper size', 'Letter')
  revision += 1
  current = await afterEdit(revision)
  const letterPortrait = { preset: 'letter', size_pt: { width: 612, height: 792 }, margins_pt: MARGINS, origin_pt: origin, columns: 2, rows: 1 }
  assert.deepEqual(current.page_setup, { ...letterPortrait, orientation: 'portrait' })
  await card.getByRole('button', { name: 'Landscape', exact: true }).click()
  revision += 1
  current = await afterEdit(revision)
  const letterLandscape = { ...letterPortrait, size_pt: { width: 792, height: 612 } }
  assert.deepEqual(current.page_setup, { ...letterLandscape, orientation: 'landscape' })
  assert.deepEqual(setupsSent().at(-1), letterLandscape)
  assert.equal(await field('Width').isDisabled(), true)
  assert.equal(await field('Height').isDisabled(), true)
  await choose('Paper size', 'Custom')
  revision += 1
  current = await afterEdit(revision)
  assert.equal(await field('Width').isEnabled(), true)
  await field('Width').fill('700')
  await field('Width').press('Enter')
  revision += 1
  current = await afterEdit(revision)
  const custom = { ...letterLandscape, preset: 'custom', size_pt: { width: 700, height: 612 } }
  assert.deepEqual(current.page_setup, { ...custom, orientation: 'landscape' })
  assert.deepEqual(setupsSent().at(-1), custom)
  assert.deepEqual(setupsSent().map((setup) => Object.keys(setup).sort()), setupsSent().map(() => SETUP_KEYS))

  stage = 'an invalid margin is refused by the service, the card names the field, and the setup is unchanged'
  const beforeRefusal = current
  await field('Left margin').fill('1000')
  await field('Left margin').press('Enter')
  const refusal = card.getByTestId('page-setup-refusal')
  await refusal.waitFor()
  assert.ok((await refusal.textContent()).includes('page_setup.margins_pt'), await refusal.textContent())
  current = await afterEdit(revision)
  assert.deepEqual(current.page_setup, beforeRefusal.page_setup)
  assert.deepEqual(setupsSent().at(-1), { ...custom, margins_pt: { ...MARGINS, left: 1000 } })

  stage = 'Fit drawing frames the pages as well as the drawing'
  await page.getByRole('button', { name: 'Fit drawing', exact: true }).click()
  await page.waitForFunction(() => {
    const [vx, vy, vw, vh] = document.querySelector('svg[data-structure-canvas]').getAttribute('viewBox').trim().split(/\s+/).map(Number)
    const cell = document.querySelector('[data-page-grid] [data-page-cell="1"] rect.stroke-border')
    const [x, y, width, height] = ['x', 'y', 'width', 'height'].map((name) => Number(cell.getAttribute(name)))
    return x >= vx && y >= vy && x + width <= vx + vw && y + height <= vy + vh
  })

  stage = 'Move plans without changing the drawing; Confirm commits one edit that moves page 1 by a page width; Undo restores it'
  const moved = await planAndConfirm('move', 0, 1)
  revision = moved.before.revision + 1
  current = await serverDocument()
  assert.equal(moved.planText, "Page 1's content moves by 700 pt across and 0 pt down onto empty page 2. Confirm to apply it as one edit.")
  assert.deepEqual(current.atoms, moved.before.atoms.map((atom) => ({ ...atom, position: { x: atom.position.x + 700, y: atom.position.y } })))
  await undo(revision + 1)
  revision += 1
  assert.deepEqual((await serverDocument()).atoms, moved.before.atoms)

  stage = 'ink in page 2 survives a reload and is counted by the page list'
  const page2 = (await renderScene()).pages.cells[1].printable_rect_pt
  const inPage2 = await transact([
    { op: 'add_atom', element: 'C', position: { x: page2.x + 20, y: page2.y + 20 } },
    { op: 'add_atom', element: 'C', position: { x: page2.x + 46, y: page2.y + 35 }, bond_to: { atom: '$0', order: 'single' } },
  ])
  await page.reload()
  revision = inPage2.revision
  current = await afterEdit(revision)
  assert.equal((await item(1).textContent()).trim(), 'Page 2 (row 1, column 2): 1 on the page, 0 crossing the printable area')

  stage = 'Duplicate into a page with ink is refused with a sentence and commits nothing'
  const beforeRefused = current
  const refusedSoon = commitAnsweredSoon('duplicate')
  await card.getByRole('button', { name: 'Duplicate', exact: true }).click()
  const refused = page.getByTestId('page-op-refusal')
  await refused.waitFor()
  assert.equal(await refused.getAttribute('data-page-reason'), 'page_target_not_empty')
  assert.equal((await refused.textContent()).trim(), 'Page 2 (row 1, column 2) is not empty. Duplicate into an empty page.')
  await expectNoCommit('duplicate', beforeRefused, refusedSoon)

  stage = 'Duplicate into an empty page commits the copies as one edit, selects them, and Undo removes them'
  await field('Rows').fill('2')
  await field('Rows').press('Enter')
  revision += 1
  current = await afterEdit(revision)
  assert.equal(current.page_setup.rows, 2)
  await item(3).waitFor()
  await choose('To', 'Page 3 (row 2, column 1)')
  const copy = await planAndConfirm('duplicate', 0, 2)
  revision = copy.before.revision + 1
  current = await serverDocument()
  const copies = current.atoms.filter((atom) => !copy.before.atoms.some((old) => old.id === atom.id)).map((atom) => atom.id)
  assert.equal(current.atoms.length, copy.before.atoms.length + 2)
  assert.equal(copies.length, 2)
  await page.waitForFunction((ids) => ids.every((atomId) => window.pagesHarness.selection.has(atomId)), copies)
  await undo(revision + 1)
  revision += 1
  assert.deepEqual((await serverDocument()).atoms, copy.before.atoms)

  stage = 'a Confirm after the drawing changed outside the page says to try again and changes nothing'
  await choose('To', 'Page 2 (row 1, column 2)')
  const stale = await serverDocument()
  await card.getByRole('button', { name: 'Move', exact: true }).click()
  await page.getByTestId('page-op-result').waitFor()
  await transact([{ op: 'rename', title: 'Changed elsewhere' }])
  await card.getByRole('button', { name: 'Confirm move', exact: true }).click()
  const outdated = page.getByTestId('page-op-refusal')
  await outdated.waitFor()
  assert.equal((await outdated.textContent()).trim(), 'The drawing changed after this plan. Try again.')
  assert.deepEqual((await serverDocument()).atoms, stale.atoms)

  stage = 'a unit that crosses its printable area is drawn destructive, a unit outside every page is counted, and Move is refused'
  const scene = await renderScene()
  const cell0 = scene.pages.cells[0].printable_rect_pt
  const middle = cell0.y + cell0.height / 2
  // Past the far edge of the last cell, so that the chain lies outside every page.
  const lastCell = scene.pages.cells[3].rect_pt
  const outside = lastCell.x + lastCell.width + 100
  const crossing = await transact([
    { op: 'add_atom', element: 'C', position: { x: cell0.x + cell0.width - 2, y: middle } },
    { op: 'add_atom', element: 'C', position: { x: cell0.x + cell0.width + 20, y: middle }, bond_to: { atom: '$0', order: 'single' } },
    { op: 'add_atom', element: 'C', position: { x: outside, y: middle } },
    { op: 'add_atom', element: 'C', position: { x: outside + 26, y: middle }, bond_to: { atom: '$2', order: 'single' } },
  ])
  await page.reload()
  current = await afterEdit(crossing.revision)
  assert.ok((await page.locator('[data-page-printable="0"]').getAttribute('class')).includes('stroke-destructive'))
  assert.equal((await item(0).textContent()).trim(), 'Page 1 (row 1, column 1): 1 on the page, 1 crossing the printable area')
  assert.equal((await card.getByTestId('page-off-grid').textContent()).trim(), '1 outside every page')
  assert.equal((await page.getByTestId('page-grid-status').textContent()).trim(), 'Page 1 (row 1, column 1): 1 item crosses the printable area. 1 item lies outside every page.')
  const beforeBlocked = current
  const blockedSoon = commitAnsweredSoon('move')
  await card.getByRole('button', { name: 'Move', exact: true }).click()
  const blocked = page.getByTestId('page-op-refusal')
  await blocked.waitFor()
  assert.equal(await blocked.getAttribute('data-page-reason'), 'page_crossing_unit')
  assert.equal((await blocked.textContent()).trim(), 'Page 1 (row 1, column 1) has an item that crosses its printable area. Move it inside the dashed rectangle first.')
  await expectNoCommit('move', beforeBlocked, blockedSoon)

  stage = 'Pages off sends null, and the grid, the page list and the status line go'
  const beforeOff = current
  await pagesSwitch.click()
  await settle(beforeOff.revision + 1)
  current = await serverDocument()
  assert.equal(current.page_setup, null)
  assert.equal(setupsSent().at(-1), null)
  assert.equal(await pagesSwitch.getAttribute('aria-checked'), 'false')
  await page.locator('[data-page-grid]').waitFor({ state: 'detached' })
  await card.getByTestId('page-list').waitFor({ state: 'detached' })
  await page.getByTestId('page-grid-status').waitFor({ state: 'detached' })
  assert.deepEqual(errors, [])
  passed = true
  console.log('Page setup card, page grid, page move and page duplicate browser checks passed.')
} finally {
  if (!passed) {
    const state = page ? await page.evaluate(() => ({
      revision: document.querySelector('[aria-label="Pages revision"]')?.textContent ?? null,
      busy: document.querySelector('[aria-label="Pages busy"]')?.textContent ?? null,
      error: document.querySelector('[aria-label="Pages error"]')?.textContent ?? null,
      alerts: [...document.querySelectorAll('[role="alert"]')].map((node) => node.textContent),
    })).catch((failure) => ({ unavailable: failure.message })) : null
    const sent = requests.map((request) => [request.path, request.body?.operation ?? request.body?.commands?.map((command) => command.op)])
    console.error(`Page state at failure: ${JSON.stringify({ state, sent, responses, failedRequests, errors, consoleMessages })}`)
  }
  await browser?.close()
  await server?.close()
  if (api?.pid && api.exitCode === null && api.signalCode === null) {
    const exited = once(api, 'exit')
    api.kill('SIGTERM')
    const force = setTimeout(() => api.kill('SIGKILL'), 5000)
    await exited
    clearTimeout(force)
  }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Page setup browser check failed at ${stage}; artifacts: ${work}\n${log}`)
}
