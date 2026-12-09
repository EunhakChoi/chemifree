// Real style form (P36 S2b), renderer, editor queue, HTTP application and native store: stroke colour, dash and fill
// are set through set_graphic_style, the canvas paints them from render.scene, undo/redo and save/reopen keep them, and
// the fill field appears only for rectangles, ellipses and polygons.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'

const work = mkdtempSync(join(tmpdir(), 'chemifree-graphic-style-'))
let api
let server
let browser
let log = ''
let stage = 'build'
let passed = false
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'graphic-style-browser-create', title: 'Graphic styles' }) })
  assert.equal(create.status, 201)
  const id = (await create.json()).document.id
  const seed = await fetch(`${base}/api/v1/documents/${id}/transactions`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'graphic-style-browser-seed', expected_revision: 0, commands: [
    { op: 'add_graphic', shape: 'line', points: [{ x: 10, y: 40 }, { x: 60, y: 40 }] },
    { op: 'add_graphic', shape: 'arrow', points: [{ x: 10, y: 80 }, { x: 70, y: 80 }] },
    { op: 'add_graphic', shape: 'rectangle', points: [{ x: 90, y: 30 }, { x: 140, y: 70 }] },
  ] }) })
  assert.equal(seed.status, 200, await seed.clone().text())
  const graphics = (await seed.json()).document.scene.objects.filter((object) => object.kind === 'graphic')
  const line = graphics.find((object) => object.shape === 'line')
  const arrow = graphics.find((object) => object.shape === 'arrow')
  const rectangle = graphics.find((object) => object.shape === 'rectangle')
  const fixture = `
import React,{useEffect} from 'react'
import {createRoot} from 'react-dom/client'
import {GraphicPointsPanel} from '/src/components/graphic-points-panel.tsx'
import {StructureCanvas} from '/src/editor/structure-canvas.tsx'
import {graphicPointsCommands} from '/src/editor/graphic-points.ts'
import {useDocumentEditor} from '/src/hooks/use-document-editor.ts'
import '/src/index.css'
function Harness(){
 const editor=useDocumentEditor()
 useEffect(()=>{void editor.open(${JSON.stringify(id)})},[])
 window.styleHarness=editor
 return <main>
  ${graphics.map((graphic) => `<button disabled={editor.busy} onClick={()=>editor.setSelection(new Set([${JSON.stringify(graphic.id)}]))}>Select ${graphic.shape}</button>`).join('\n')}
  <button disabled={editor.busy} onClick={()=>void editor.undo()}>Undo style</button>
  <button disabled={editor.busy} onClick={()=>void editor.redo()}>Redo style</button>
  <button disabled={editor.busy} onClick={()=>void editor.save()}>Save styles</button>
  <output aria-label="Style snapshot">{JSON.stringify(editor.current)}</output>
  <output aria-label="Style busy">{String(editor.busy)}</output>
  {editor.current&&<><GraphicPointsPanel document={editor.current.document} editor={editor}/>
   <div style={{width:800,height:400}}><StructureCanvas document={editor.current.document} tool="select" element="C" bondKind="single" selection={editor.selection} onSelectionChange={editor.setSelection} activePlacement="s1" onActivePlacementChange={()=>{}} onGraphicPoints={(edit)=>void editor.apply((latest)=>graphicPointsCommands(latest,edit))} onCommands={(commands)=>void editor.apply(commands)} onMark={()=>{}} disabled={editor.busy}/></div></>}
 </main>
}
createRoot(document.getElementById('root')).render(<Harness/>)
`
  server = await createServer({ root: fileURLToPath(new URL('../apps/web', import.meta.url)), configFile: fileURLToPath(new URL('../apps/web/vite.config.ts', import.meta.url)), server: { host: '127.0.0.1', port: 5173, strictPort: true, proxy: { '/api': base } },
    plugins: [{ name: 'graphic-style-fixture', configureServer(vite) { vite.middlewares.use('/graphic-style-check', async (_request, response) => { response.setHeader('content-type', 'text/html'); response.end(await vite.transformIndexHtml('/graphic-style-check', '<!doctype html><html><head><title>Graphic style</title></head><body><div id="root"></div><script type="module" src="/graphic-style-harness.tsx"></script></body></html>')) }) }, resolveId(path) { if (path === '/graphic-style-harness.tsx') return path }, load(path) { if (path === '/graphic-style-harness.tsx') return fixture } }],
  })
  await server.listen()
  browser = await chromium.launch({ executablePath: process.env.CHEMIFREE_BROWSER, headless: true })
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
  const errors = []
  const writes = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('request', (request) => { if (request.method() === 'POST' && request.url().endsWith('/transactions')) writes.push(request.postDataJSON()) })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const snapshot = async () => JSON.parse(await page.getByLabel('Style snapshot', { exact: true }).textContent())
  const idle = () => page.waitForFunction(() => document.querySelector('[aria-label="Style busy"]').textContent === 'false')
  const graphicAt = async (target) => (await snapshot()).document.scene.objects.find((object) => object.id === target)
  async function waitRevision(revision) { await page.waitForFunction((revision) => JSON.parse(document.querySelector('[aria-label="Style snapshot"]').textContent).document.revision === revision, revision); await idle() }
  async function choose(label, option) {
    await page.getByLabel(label, { exact: true }).click()
    await page.getByRole('option', { name: option, exact: true }).click()
    // The popup closes with a transition; the next Select opens only after it has left the page.
    await page.getByRole('listbox').waitFor({ state: 'detached' })
    assert.match(await page.getByLabel(label, { exact: true }).textContent(), new RegExp(option.replace(/[()]/g, '\\$&')))
  }
  /** Apply one style through the form and check that only that graphic's style changed. */
  async function applied(target, action, expected) {
    const before = (await snapshot()).document
    await button(action).click(); await waitRevision(before.revision + 1)
    const after = (await snapshot()).document
    const scene = structuredClone(before.scene); scene.objects.find((object) => object.id === target).style = expected
    assert.deepEqual(after.scene, scene, 'only the selected graphic style changes')
    assert.deepEqual(writes.at(-1).commands, [{ op: 'set_graphic_style', object: target, style: expected }])
  }
  /** Wait for the canvas to paint `count` marks of `tag` (render.scene arrives one reply after the revision). */
  async function painted(target, selector, count) {
    const marks = page.locator(`[data-scene-object="${target}"] ${selector}`)
    await page.waitForFunction(({ target, selector, count }) => document.querySelectorAll(`[data-scene-object="${target}"] ${selector}`).length === count, { target, selector, count }, { timeout: 5000 }).catch(() => {})
    assert.equal(await marks.count(), count, `${target} paints ${count} ${selector}`)
  }

  const field = (name) => page.getByRole('textbox', { name, exact: true })

  stage = 'every graphic starts with the default style and only closed shapes offer a fill'
  await page.goto('http://127.0.0.1:5173/graphic-style-check')
  await button('Select line').click()
  await page.getByRole('form', { name: `Graphic style at ${line.id}` }).waitFor()
  for (const graphic of graphics) assert.equal((await graphicAt(graphic.id)).style, null)
  assert.equal(await field('Fill color').count(), 0)
  assert.equal(await button('Use default style').isDisabled(), true)
  assert.equal(await button('Apply style').isDisabled(), true, 'the default style is unchanged')
  await painted(line.id, 'line.stroke-foreground', 1)

  stage = 'colour input is strict and an explicit colour and dash paint the line'
  const beforeInvalid = writes.length
  for (const invalid of ['#1a2b3c', '#ABC', 'red']) {
    await field('Stroke color').fill(invalid)
    assert.equal(await button('Apply style').isDisabled(), true, invalid)
    assert.equal(await field('Stroke color').getAttribute('aria-invalid'), 'true')
  }
  assert.equal(writes.length, beforeInvalid)
  await field('Stroke color').fill('#1A2B3C')
  await choose('Dash', 'Dashed')
  await applied(line.id, 'Apply style', { color: '#1A2B3C', dash: 'dashed', fill: null })
  await painted(line.id, 'line[stroke="#1A2B3C"][stroke-dasharray]', 1)
  await painted(line.id, 'line.stroke-foreground', 0)
  assert.equal(await button('Apply style').isDisabled(), true, 'an unchanged style is not sent again')

  stage = 'an arrow head takes the colour and stays solid'
  await button('Select arrow').click()
  await page.getByRole('form', { name: `Graphic style at ${arrow.id}` }).waitFor()
  await field('Stroke color').fill('#FF0000')
  await choose('Dash', 'Dotted')
  await applied(arrow.id, 'Apply style', { color: '#FF0000', dash: 'dotted', fill: null })
  await painted(arrow.id, 'polygon[fill="#FF0000"]', 1)
  await painted(arrow.id, 'polygon[stroke-dasharray]', 0)
  await painted(arrow.id, 'line[stroke="#FF0000"][stroke-dasharray]', 1)

  stage = 'a rectangle takes a fill independent of its stroke'
  await button('Select rectangle').click()
  await page.getByRole('form', { name: `Graphic style at ${rectangle.id}` }).waitFor()
  await field('Fill color').fill('#00FF00')
  await applied(rectangle.id, 'Apply style', { color: null, dash: 'solid', fill: '#00FF00' })
  await painted(rectangle.id, 'rect.stroke-foreground[fill="#00FF00"]', 1)

  stage = 'undo, redo and the default style'
  const beforeUndo = (await snapshot()).document.revision
  await button('Undo style').click(); await waitRevision(beforeUndo + 1)
  assert.equal((await graphicAt(rectangle.id)).style, null)
  await button('Redo style').click(); await waitRevision(beforeUndo + 2)
  assert.deepEqual((await graphicAt(rectangle.id)).style, { color: null, dash: 'solid', fill: '#00FF00' })
  await applied(rectangle.id, 'Use default style', null)
  await painted(rectangle.id, 'rect[fill="#00FF00"]', 0)
  await field('Fill color').fill('#00FF00')
  await field('Fill color').fill('')
  assert.equal(await button('Apply style').isDisabled(), true, 'clearing every field is the default again')

  stage = 'a queued style edit lapses after an earlier revision'
  await field('Stroke color').fill('#000000')
  const beforeQueue = (await snapshot()).document
  const queueWrites = writes.length
  await page.evaluate(() => { void window.styleHarness.apply([{ op: 'rename', title: 'Style queue revision' }]); document.querySelector('form[aria-label^="Graphic style at"]').requestSubmit() })
  await waitRevision(beforeQueue.revision + 1)
  assert.equal(writes.length, queueWrites + 1)
  assert.equal((await graphicAt(rectangle.id)).style, null)

  stage = 'native v37 save and reopen keep every style'
  await button('Save styles').click()
  await page.waitForFunction(() => JSON.parse(document.querySelector('[aria-label="Style snapshot"]').textContent).session.unsaved_changes === false)
  const native = JSON.parse(readFileSync(join(work, 'documents', `${id}.json`), 'utf8'))
  assert.equal(native.format_version, 37)
  const stored = (await snapshot()).document
  await page.reload(); await button('Select line').click()
  assert.deepEqual((await snapshot()).document.scene, stored.scene)
  await painted(line.id, 'line[stroke="#1A2B3C"][stroke-dasharray]', 1)
  await painted(arrow.id, 'polygon[fill="#FF0000"]', 1)
  assert.deepEqual(errors, [])
  passed = true
  console.log('Graphic style form, strict colours, dash, fill, head colour, undo/redo, queue lapse and native roundtrip passed.')
} finally {
  await browser?.close(); await server?.close()
  if (api?.pid && api.exitCode === null && api.signalCode === null) { const exited = once(api, 'exit'); api.kill('SIGTERM'); const force = setTimeout(() => api.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Graphic style browser failed at ${stage}; artifacts: ${work}\n${log}`)
}
