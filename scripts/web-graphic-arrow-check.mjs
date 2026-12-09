// Real arrow form (P36 S1b), renderer, editor queue, HTTP application and native store: heads and variants are set
// through set_graphic_arrow, the canvas paints the laid-out marks, undo/redo and save/reopen keep them, and the form
// appears only for arrows and splines.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'

const work = mkdtempSync(join(tmpdir(), 'chemifree-graphic-arrow-'))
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'graphic-arrow-browser-create', title: 'Graphic arrows' }) })
  assert.equal(create.status, 201)
  const id = (await create.json()).document.id
  const seed = await fetch(`${base}/api/v1/documents/${id}/transactions`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'graphic-arrow-browser-seed', expected_revision: 0, commands: [
    { op: 'add_graphic', shape: 'line', points: [{ x: 10, y: 40 }, { x: 60, y: 40 }] },
    { op: 'add_graphic', shape: 'arrow', points: [{ x: 10, y: 80 }, { x: 70, y: 80 }] },
    { op: 'add_spline', points: [{ x: 10, y: 120 }, { x: 30, y: 100 }, { x: 50, y: 140 }, { x: 70, y: 120 }] },
  ] }) })
  assert.equal(seed.status, 200, await seed.clone().text())
  const graphics = (await seed.json()).document.scene.objects.filter((object) => object.kind === 'graphic')
  const line = graphics.find((object) => object.shape === 'line')
  const arrow = graphics.find((object) => object.shape === 'arrow')
  const spline = graphics.find((object) => object.shape === 'spline')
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
 window.arrowHarness=editor
 return <main>
  ${graphics.map((graphic) => `<button disabled={editor.busy} onClick={()=>editor.setSelection(new Set([${JSON.stringify(graphic.id)}]))}>Select ${graphic.shape}</button>`).join('\n')}
  <button disabled={editor.busy} onClick={()=>void editor.undo()}>Undo arrow</button>
  <button disabled={editor.busy} onClick={()=>void editor.redo()}>Redo arrow</button>
  <button disabled={editor.busy} onClick={()=>void editor.save()}>Save arrows</button>
  <output aria-label="Arrow snapshot">{JSON.stringify(editor.current)}</output>
  <output aria-label="Arrow busy">{String(editor.busy)}</output>
  {editor.current&&<><GraphicPointsPanel document={editor.current.document} editor={editor}/>
   <div style={{width:800,height:400}}><StructureCanvas document={editor.current.document} tool="select" element="C" bondKind="single" selection={editor.selection} onSelectionChange={editor.setSelection} activePlacement="s1" onActivePlacementChange={()=>{}} onGraphicPoints={(edit)=>void editor.apply((latest)=>graphicPointsCommands(latest,edit))} onCommands={(commands)=>void editor.apply(commands)} onMark={()=>{}} disabled={editor.busy}/></div></>}
 </main>
}
createRoot(document.getElementById('root')).render(<Harness/>)
`
  server = await createServer({ root: fileURLToPath(new URL('../apps/web', import.meta.url)), configFile: fileURLToPath(new URL('../apps/web/vite.config.ts', import.meta.url)), server: { host: '127.0.0.1', port: 5173, strictPort: true, proxy: { '/api': base } },
    plugins: [{ name: 'graphic-arrow-fixture', configureServer(vite) { vite.middlewares.use('/graphic-arrow-check', async (_request, response) => { response.setHeader('content-type', 'text/html'); response.end(await vite.transformIndexHtml('/graphic-arrow-check', '<!doctype html><html><head><title>Graphic arrow</title></head><body><div id="root"></div><script type="module" src="/graphic-arrow-harness.tsx"></script></body></html>')) }) }, resolveId(path) { if (path === '/graphic-arrow-harness.tsx') return path }, load(path) { if (path === '/graphic-arrow-harness.tsx') return fixture } }],
  })
  await server.listen()
  browser = await chromium.launch({ executablePath: process.env.CHEMIFREE_BROWSER, headless: true })
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
  const errors = []
  const writes = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('request', (request) => { if (request.method() === 'POST' && request.url().endsWith('/transactions')) writes.push(request.postDataJSON()) })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const snapshot = async () => JSON.parse(await page.getByLabel('Arrow snapshot', { exact: true }).textContent())
  const idle = () => page.waitForFunction(() => document.querySelector('[aria-label="Arrow busy"]').textContent === 'false')
  const graphicAt = async (target) => (await snapshot()).document.scene.objects.find((object) => object.id === target)
  async function waitRevision(revision) { await page.waitForFunction((revision) => JSON.parse(document.querySelector('[aria-label="Arrow snapshot"]').textContent).document.revision === revision, revision); await idle() }
  async function choose(label, option) {
    await page.getByLabel(label, { exact: true }).click()
    await page.getByRole('option', { name: option, exact: true }).click()
    // The popup closes with a transition; the next Select opens only after it has left the page.
    await page.getByRole('listbox').waitFor({ state: 'detached' })
    assert.match(await page.getByLabel(label, { exact: true }).textContent(), new RegExp(option.replace(/[()]/g, '\\$&')))
  }
  /** Apply one arrow through the form and check that only that graphic's arrow changed. */
  async function applied(target, action, expected) {
    const before = (await snapshot()).document
    await button(action).click(); await waitRevision(before.revision + 1)
    const after = (await snapshot()).document
    const scene = structuredClone(before.scene); scene.objects.find((object) => object.id === target).arrow = expected
    assert.deepEqual(after.scene, scene, 'only the selected graphic arrow changes')
    assert.deepEqual(writes.at(-1).commands, [{ op: 'set_graphic_arrow', object: target, arrow: expected }])
  }
  /** Wait for the canvas to paint `count` marks of `tag` (render.scene arrives one reply after the revision). */
  async function painted(target, selector, count) {
    const marks = page.locator(`[data-scene-object="${target}"] ${selector}`)
    await page.waitForFunction(({ target, selector, count }) => document.querySelectorAll(`[data-scene-object="${target}"] ${selector}`).length === count, { target, selector, count }, { timeout: 5000 }).catch(() => {})
    assert.equal(await marks.count(), count, `${target} paints ${count} ${selector}`)
  }

  stage = 'the form appears only for arrows and splines'
  await page.goto('http://127.0.0.1:5173/graphic-arrow-check')
  await button('Select line').click()
  await page.getByRole('form', { name: `Graphic line width at ${line.id}` }).waitFor()
  assert.equal(await page.getByRole('form', { name: `Arrow appearance at ${line.id}` }).count(), 0)
  for (const graphic of graphics) assert.equal((await graphicAt(graphic.id)).arrow, null)

  stage = 'an arrow starts from its default appearance and takes heads'
  await button('Select arrow').click()
  await page.getByRole('form', { name: `Arrow appearance at ${arrow.id}` }).waitFor()
  assert.equal(await button('Use default appearance').isDisabled(), true)
  assert.match(await page.getByLabel('End head', { exact: true }).textContent(), /Full/)
  await painted(arrow.id, 'polygon.fill-foreground', 1)
  await choose('Start head', 'Open')
  await choose('End head', 'Half (left)')
  await applied(arrow.id, 'Apply arrow', { start: 'open', end: 'half_left', variant: 'single' })
  await painted(arrow.id, 'polyline.stroke-foreground', 1)
  await painted(arrow.id, 'polygon.fill-foreground', 1)
  assert.equal(await button('Apply arrow').isDisabled(), true, 'an unchanged arrow is not sent again')

  stage = 'a non-single variant clears and locks the heads'
  await choose('Variant', 'Equilibrium')
  assert.equal(await page.getByLabel('Start head', { exact: true }).isDisabled(), true)
  assert.equal(await page.getByLabel('End head', { exact: true }).isDisabled(), true)
  await applied(arrow.id, 'Apply arrow', { start: 'none', end: 'none', variant: 'equilibrium' })
  await painted(arrow.id, 'line.stroke-foreground', 2)
  await painted(arrow.id, 'polygon.fill-foreground', 2)
  await choose('Variant', 'Resonance')
  await applied(arrow.id, 'Apply arrow', { start: 'none', end: 'none', variant: 'resonance' })
  await painted(arrow.id, 'polygon.fill-foreground', 2)

  stage = 'undo, redo and the default appearance'
  const beforeUndo = (await snapshot()).document.revision
  await button('Undo arrow').click(); await waitRevision(beforeUndo + 1)
  assert.deepEqual((await graphicAt(arrow.id)).arrow, { start: 'none', end: 'none', variant: 'equilibrium' })
  await button('Redo arrow').click(); await waitRevision(beforeUndo + 2)
  assert.deepEqual((await graphicAt(arrow.id)).arrow, { start: 'none', end: 'none', variant: 'resonance' })
  await applied(arrow.id, 'Use default appearance', null)
  await painted(arrow.id, 'polygon.fill-foreground', 1)
  await choose('Variant', 'Retrosynthetic')
  await applied(arrow.id, 'Apply arrow', { start: 'none', end: 'none', variant: 'retrosynthetic' })
  await painted(arrow.id, 'polyline.stroke-foreground', 1)

  stage = 'a spline takes heads but no variant'
  await button('Select spline').click()
  await page.getByRole('form', { name: `Arrow appearance at ${spline.id}` }).waitFor()
  assert.equal(await page.getByLabel('Variant', { exact: true }).count(), 0)
  await painted(spline.id, 'polygon.fill-foreground', 0)
  await choose('End head', 'Full')
  await choose('Start head', 'Half (right)')
  await applied(spline.id, 'Apply arrow', { start: 'half_right', end: 'full', variant: 'single' })
  await painted(spline.id, 'polygon.fill-foreground', 2)

  stage = 'a queued arrow edit lapses after an earlier revision'
  await choose('End head', 'Open')
  const beforeQueue = (await snapshot()).document
  const queueWrites = writes.length
  await page.evaluate(() => { void window.arrowHarness.apply([{ op: 'rename', title: 'Arrow queue revision' }]); document.querySelector('form[aria-label^="Arrow appearance at"]').requestSubmit() })
  await waitRevision(beforeQueue.revision + 1)
  assert.equal(writes.length, queueWrites + 1)
  assert.deepEqual((await graphicAt(spline.id)).arrow, { start: 'half_right', end: 'full', variant: 'single' })

  stage = 'native v37 save and reopen keep every arrow'
  await button('Save arrows').click()
  await page.waitForFunction(() => JSON.parse(document.querySelector('[aria-label="Arrow snapshot"]').textContent).session.unsaved_changes === false)
  const native = JSON.parse(readFileSync(join(work, 'documents', `${id}.json`), 'utf8'))
  assert.equal(native.format_version, 37)
  const stored = (await snapshot()).document
  await page.reload(); await button('Select arrow').click()
  assert.deepEqual((await snapshot()).document.scene, stored.scene)
  await painted(arrow.id, 'polyline.stroke-foreground', 1)
  await painted(spline.id, 'polygon.fill-foreground', 2)
  assert.deepEqual(errors, [])
  passed = true
  console.log('Graphic arrow form, heads, variants, painting, undo/redo, queue lapse and native roundtrip passed.')
} finally {
  await browser?.close(); await server?.close()
  if (api?.pid && api.exitCode === null && api.signalCode === null) { const exited = once(api, 'exit'); api.kill('SIGTERM'); const force = setTimeout(() => api.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Graphic arrow browser failed at ${stage}; artifacts: ${work}\n${log}`)
}
