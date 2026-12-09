// Real image Crop form, editor queue, HTTP application and canvas (P36 S5b): numeric insets of the original PNG send one set_image_crop; the canvas draws the kept region; Undo and Remove crop restore the whole PNG.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'
import { pngFixture, screenshotPixels } from './lib/web-png-fixture.mjs'

const INSET_LABELS = ['Left', 'Top', 'Right', 'Bottom']
const NO_INSETS = { Left: '0', Top: '0', Right: '0', Bottom: '0' }
const work = mkdtempSync(join(tmpdir(), 'chemifree-image-crop-'))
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'image-crop-browser-create', title: 'Image crop drawing' }) })
  assert.equal(create.status, 201)
  const id = (await create.json()).document.id
  async function transact(revision, commands) {
    const response = await fetch(`${base}/api/v1/documents/${id}/transactions`, { method: 'POST', headers, body: JSON.stringify({ request_id: crypto.randomUUID(), expected_revision: revision, commands }) })
    assert.equal(response.status, 200, await response.clone().text())
    return (await response.json()).document
  }
  stage = 'seed'
  await transact(0, [{ op: 'add_graphic', shape: 'line', points: [{ x: 0, y: 100 }, { x: 30, y: 100 }] }])
  const png = pngFixture()
  const data = png.toString('base64')
  const fixture = `
import React,{useEffect} from 'react'
import {createRoot} from 'react-dom/client'
import {EmbeddedImagePanel} from '/src/components/embedded-image-panel.tsx'
import {StructureCanvas} from '/src/editor/structure-canvas.tsx'
import {useDocumentEditor} from '/src/hooks/use-document-editor.ts'
import '/src/index.css'
function Harness(){
 const editor=useDocumentEditor();useEffect(()=>{void editor.open(${JSON.stringify(id)})},[])
 window.imageCropHarness={editor}
 const objects=editor.current?.document.scene.objects??[]
 const image=objects.find((o)=>o.kind==='image')
 const line=objects.find((o)=>o.kind==='graphic')
 return <main>
  <button onClick={()=>editor.setSelection(new Set())}>Clear selection</button>
  <button disabled={!image||editor.busy} onClick={()=>editor.setSelection(new Set([image.id]))}>Select image</button>
  <button disabled={!image||!line||editor.busy} onClick={()=>editor.setSelection(new Set([image.id,line.id]))}>Select image and line</button>
  <button disabled={editor.busy} onClick={()=>void editor.undo()}>Undo image</button>
  <button disabled={editor.busy} onClick={()=>void editor.redo()}>Redo image</button>
  <output className="block break-all" aria-label="Image snapshot">{JSON.stringify(editor.current)}</output>
  <output aria-label="Image busy">{String(editor.busy)}</output>
  <output aria-label="Image error">{editor.error?.message}</output>
  {editor.current&&<>
   <EmbeddedImagePanel document={editor.current.document} editor={editor}/>
   <div style={{width:800,height:550}}><StructureCanvas document={editor.current.document} tool="select" serviceGeneration={editor.serviceGeneration} element="C" bondKind="single" selection={editor.selection} onSelectionChange={editor.setSelection} activePlacement="s1" onActivePlacementChange={()=>{}} onCommands={(commands)=>void editor.apply(commands)} onMark={()=>{}} disabled={editor.busy}/></div></>}
 </main>
}
createRoot(document.getElementById('root')).render(<Harness/>)
`
  stage = 'insert'
  server = await createServer({
    root: fileURLToPath(new URL('../apps/web', import.meta.url)),
    configFile: fileURLToPath(new URL('../apps/web/vite.config.ts', import.meta.url)),
    // The default bundle loader writes node_modules/.vite-temp, which a read-only node_modules refuses.
    configLoader: 'runner',
    // The API accepts browser origins only from its default web origins, which include port 5173 (apps/api/src/lib.rs check_same_site).
    server: { host: '127.0.0.1', port: 5173, strictPort: true, proxy: { '/api': base } },
    plugins: [{
      name: 'image-crop-fixture',
      configureServer(vite) {
        vite.middlewares.use('/image-crop-check', async (_request, response) => {
          const html = await vite.transformIndexHtml('/image-crop-check', '<!doctype html><html><head><title>Image crop</title></head><body><div id="root"></div><script type="module" src="/image-crop-harness.tsx"></script></body></html>')
          response.setHeader('content-type', 'text/html')
          response.end(html)
        })
      },
      resolveId(path) { if (path === '/image-crop-harness.tsx') return path },
      load(path) { if (path === '/image-crop-harness.tsx') return fixture },
    }],
  })
  await server.listen()
  browser = await chromium.launch({ executablePath: process.env.CHEMIFREE_BROWSER, headless: true })
  const page = await browser.newPage({ viewport: { width: 1400, height: 1000 }, colorScheme: 'light' })
  const errors = []
  const writes = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('request', (request) => { if (request.method() === 'POST' && request.url().endsWith('/transactions')) writes.push(request.postDataJSON()) })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const snapshot = async () => JSON.parse(await page.getByLabel('Image snapshot', { exact: true }).textContent())
  const idle = () => page.waitForFunction(() => document.querySelector('[aria-label="Image busy"]').textContent === 'false')
  async function revision(value) {
    await page.waitForFunction((value) => JSON.parse(document.querySelector('[aria-label="Image snapshot"]').textContent).document.revision === value, value)
    await idle()
  }
  const selectionSize = (size) => page.waitForFunction((size) => window.imageCropHarness.editor.selection.size === size, size)
  const add = () => page.getByRole('form', { name: 'Add PNG image', exact: true })
  const crop = (id) => page.getByRole('form', { name: 'Crop of ' + id, exact: true })
  const applyButton = (id) => crop(id).getByRole('button', { name: 'Apply crop', exact: true })
  const removeButton = (id) => crop(id).getByRole('button', { name: 'Remove crop', exact: true })
  const inset = (id, label) => crop(id).getByRole('textbox', { name: label, exact: true })
  const image = (id) => page.locator('[data-scene-image="' + id + '"]')
  const hit = (id) => page.locator('[data-image-hit="' + id + '"]')
  const currentImage = async (id) => (await snapshot()).document.scene.objects.find((o) => o.id === id)
  const otherObjects = (document, id) => document.scene.objects.filter((o) => o.id !== id)
  const rectOf = (locator) => locator.evaluate((node) => ({ x: Number(node.getAttribute('x')), y: Number(node.getAttribute('y')), width: Number(node.getAttribute('width')), height: Number(node.getAttribute('height')) }))
  // The hit rectangle is the displayed box; the nested svg's own bounding box also counts the clipped PNG overflow.
  // Each fraction samples the kept column's half of the box, away from the smoothing blend with the cropped-away column.
  async function colours(id, fractions) {
    const pixels = screenshotPixels(await hit(id).screenshot())
    const middle = Math.floor(pixels.height / 2)
    return fractions.map((fraction) => pixels.at(Math.floor(pixels.width * fraction), middle))
  }
  async function insetValues(id) {
    const values = {}
    for (const label of INSET_LABELS) values[label] = await inset(id, label).inputValue()
    return values
  }
  async function rectangle(form, origin, size) {
    for (const [label, value] of [['Image origin x (pt)', origin.x], ['Image origin y (pt)', origin.y], ['Image width (pt)', size.x], ['Image height (pt)', size.y]]) await form.getByRole('textbox', { name: label, exact: true }).fill(String(value))
  }

  await page.goto('http://127.0.0.1:5173/image-crop-check')
  await page.waitForFunction(() => !!window.imageCropHarness.editor.current)
  await button('Reset zoom (100%)').click()
  await add().getByLabel('PNG file', { exact: true }).setInputFiles({ name: 'drawing.png', mimeType: 'image/png', buffer: png })
  await page.getByRole('status').filter({ hasText: 'drawing.png: image/png' }).waitFor()
  await rectangle(add(), { x: 50, y: 60 }, { x: 40, y: 20 })
  const beforeAdd = await snapshot()
  const addWrites = writes.length
  await add().getByRole('button', { name: 'Add PNG image', exact: true }).click()
  await revision(beforeAdd.document.revision + 1)
  const created = (await snapshot()).document.scene.objects.find((o) => o.kind === 'image')
  const iid = created.id
  assert.equal(writes.length, addWrites + 1)
  assert.deepEqual(writes.at(-1).commands, [{ op: 'add_image', mime_type: 'image/png', data_base64: data, origin: { x: 50, y: 60 }, size_pt: { x: 40, y: 20 } }])
  assert.equal(created.crop, null)
  assert.equal(created.pixel_width, 2)
  assert.equal(created.pixel_height, 2)

  stage = 'form visibility and prefill'
  await button('Clear selection').click()
  await selectionSize(0)
  assert.equal(await crop(iid).count(), 0)
  await button('Select image and line').click()
  await selectionSize(2)
  assert.equal(await page.getByRole('form', { name: /^Crop of / }).count(), 0)
  await button('Select image').click()
  await selectionSize(1)
  await crop(iid).waitFor()
  assert.deepEqual(await insetValues(iid), NO_INSETS)
  for (const label of INSET_LABELS) assert.equal(await inset(iid, label).getAttribute('inputmode'), 'numeric')
  await crop(iid).getByText('Pixels of the original PNG, before rotation and mirroring.', { exact: true }).waitFor()
  await crop(iid).getByText('Original size 2 × 2 px; kept size 2 × 2 px.', { exact: true }).waitFor()
  assert.equal(await applyButton(iid).isDisabled(), true)
  assert.equal(await removeButton(iid).isDisabled(), true)

  stage = 'invalid insets send nothing'
  const invalid = [
    { name: 'blank Left', values: { Left: '' }, offending: ['Left'] },
    { name: 'decimal Left', values: { Left: '1.5' }, offending: ['Left'] },
    { name: 'zero kept width', values: { Left: '1', Right: '1' }, offending: ['Left', 'Right'] },
  ]
  for (const { name, values, offending } of invalid) {
    const before = writes.length
    for (const [label, text] of Object.entries(values)) await inset(iid, label).fill(text)
    assert.equal(await applyButton(iid).isDisabled(), true, name)
    assert.equal(await crop(iid).getByRole('alert').textContent(), 'Enter whole pixels; at least 1 px must remain in each direction.', name)
    for (const label of offending) assert.equal(await inset(iid, label).getAttribute('aria-invalid'), 'true', name)
    await crop(iid).evaluate((form) => form.requestSubmit())
    await idle()
    assert.equal(writes.length, before, name)
    for (const label of INSET_LABELS) await inset(iid, label).fill('0')
    assert.equal(await crop(iid).getByRole('alert').count(), 0, name)
  }

  stage = 'IME composition sends nothing'
  await inset(iid, 'Right').fill('1')
  await crop(iid).getByText('Original size 2 × 2 px; kept size 1 × 2 px.', { exact: true }).waitFor()
  assert.equal(await applyButton(iid).isDisabled(), false)
  await inset(iid, 'Right').dispatchEvent('compositionstart')
  assert.equal(await applyButton(iid).isDisabled(), true)
  const composingWrites = writes.length
  await crop(iid).evaluate((form) => form.requestSubmit())
  await idle()
  assert.equal(writes.length, composingWrites)
  await inset(iid, 'Right').dispatchEvent('compositionend')
  assert.equal(await applyButton(iid).isDisabled(), false)

  stage = 'Apply crop sends one set_image_crop and draws the smaller box'
  const beforeApply = await snapshot()
  const applyWrites = writes.length
  await applyButton(iid).click()
  await revision(beforeApply.document.revision + 1)
  assert.equal(writes.length, applyWrites + 1)
  assert.deepEqual(writes.at(-1).commands, [{ op: 'set_image_crop', object: iid, crop: { x: 0, y: 0, width: 1, height: 2 } }])
  const cropped = await currentImage(iid)
  assert.deepEqual(cropped, { ...created, crop: { x: 0, y: 0, width: 1, height: 2 }, origin: { x: 50, y: 60 }, size_pt: { x: 20, y: 20 } })
  assert.equal(cropped.data_base64, data, 'the stored PNG bytes are never re-encoded by a crop')
  assert.deepEqual(otherObjects((await snapshot()).document, iid), otherObjects(beforeApply.document, iid))

  stage = 'canvas draws the cropped region'
  await image(iid).locator('svg[viewBox="0 0 1 2"]').waitFor()
  assert.deepEqual(await rectOf(hit(iid)), { x: 50, y: 60, width: 20, height: 20 })
  assert.deepEqual(await colours(iid, [1 / 8, 3 / 8]), [[255, 0, 0], [255, 0, 0]])
  await crop(iid).waitFor()
  assert.deepEqual(await insetValues(iid), { Left: '0', Top: '0', Right: '1', Bottom: '0' })
  assert.equal(await applyButton(iid).isDisabled(), true)
  assert.equal(await removeButton(iid).isDisabled(), false)

  stage = 'Undo restores the whole PNG'
  const beforeUndo = await snapshot()
  await button('Undo image').click()
  await revision(beforeUndo.document.revision + 1)
  assert.deepEqual(await currentImage(iid), created)
  assert.deepEqual(otherObjects((await snapshot()).document, iid), otherObjects(beforeUndo.document, iid))
  assert.equal(await image(iid).locator('svg[viewBox]').count(), 0)
  assert.equal(await image(iid).locator('image').count(), 1)
  await crop(iid).waitFor()
  assert.deepEqual(await insetValues(iid), NO_INSETS)
  assert.equal(await removeButton(iid).isDisabled(), true)

  stage = 'Apply crop keeps the transparent column'
  await inset(iid, 'Left').fill('1')
  const beforeLeft = await snapshot()
  await applyButton(iid).click()
  await revision(beforeLeft.document.revision + 1)
  assert.deepEqual(writes.at(-1).commands, [{ op: 'set_image_crop', object: iid, crop: { x: 1, y: 0, width: 1, height: 2 } }])
  assert.deepEqual(await currentImage(iid), { ...created, crop: { x: 1, y: 0, width: 1, height: 2 }, origin: { x: 70, y: 60 }, size_pt: { x: 20, y: 20 } })
  await image(iid).locator('svg[viewBox="1 0 1 2"]').waitFor()
  assert.deepEqual(await rectOf(hit(iid)), { x: 70, y: 60, width: 20, height: 20 })
  assert.deepEqual(await colours(iid, [5 / 8, 7 / 8]), [[255, 255, 255], [255, 255, 255]])

  stage = 'Remove crop restores the whole PNG'
  const beforeRemove = await snapshot()
  await removeButton(iid).click()
  await revision(beforeRemove.document.revision + 1)
  assert.deepEqual(writes.at(-1).commands, [{ op: 'set_image_crop', object: iid, crop: null }])
  assert.deepEqual(await currentImage(iid), created)
  assert.equal(await image(iid).locator('svg[viewBox]').count(), 0)
  await crop(iid).waitFor()
  assert.deepEqual(await insetValues(iid), NO_INSETS)
  assert.equal(await removeButton(iid).isDisabled(), true)

  stage = 'compact layout'
  await page.setViewportSize({ width: 320, height: 900 })
  const formBox = await crop(iid).boundingBox()
  assert.notEqual(formBox, null)
  assert.equal(formBox.x >= 0 && formBox.x + formBox.width <= 320, true, 'the crop form fits the compact viewport')
  assert.equal(await crop(iid).evaluate((form) => form.scrollWidth <= form.clientWidth), true)
  assert.deepEqual(errors, [])
  passed = true
  console.log('Image crop form, cropped canvas region, Undo and Remove crop passed.')
} finally {
  await browser?.close(); await server?.close()
  if (api?.pid && api.exitCode === null && api.signalCode === null) { const exited = once(api, 'exit'); api.kill('SIGTERM'); const force = setTimeout(() => api.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error('Image crop browser failed at ' + stage + '; artifacts: ' + work + '\n' + log)
}
