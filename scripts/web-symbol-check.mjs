// Real Symbol tool, symbol form and canvas marks (P36 S3b): a click places each kind at the pointer through one add_symbol, the
// canvas paints the kind's marks from render.scene, undo and redo restore a placed symbol, and the form sends each angle and
// colour as one update_symbol. The stored document is the reference for what the canvas must paint.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { isDeepStrictEqual } from 'node:util'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'
import { revealingSidePanel } from './lib/side-panel-tab.mjs'

/** The seven kinds in contract order: the picker's accessible name and glyph, and the marks each kind paints. */
const KINDS = [
  { symbol: 'plus', label: 'Plus', glyph: '+', marks: { strokes: 2, outlines: 0, dots: 0 } },
  { symbol: 'minus', label: 'Minus', glyph: '−', marks: { strokes: 1, outlines: 0, dots: 0 } },
  { symbol: 'circled_plus', label: 'Circled plus', glyph: '⊕', marks: { strokes: 2, outlines: 1, dots: 0 } },
  { symbol: 'circled_minus', label: 'Circled minus', glyph: '⊖', marks: { strokes: 1, outlines: 1, dots: 0 } },
  { symbol: 'radical', label: 'Radical', glyph: '•', marks: { strokes: 0, outlines: 0, dots: 1 } },
  { symbol: 'lone_pair', label: 'Lone pair', glyph: ':', marks: { strokes: 0, outlines: 0, dots: 2 } },
  { symbol: 'dagger', label: 'Dagger', glyph: '†', marks: { strokes: 2, outlines: 0, dots: 0 } },
]
/** Every mark a symbol paints; the transparent hit disc around its position is not a mark. */
const MARKS = ':is(line, circle:not([fill="transparent"]))'

const work = mkdtempSync(join(tmpdir(), 'chemifree-symbol-'))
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers: { 'content-type': 'application/json', [token.header]: token.token, origin: base }, body: JSON.stringify({ request_id: 'symbol-browser-create', title: 'Symbols' }) })
  assert.equal(create.status, 201)
  const id = (await create.json()).document.id
  server = await createServer({
    root: fileURLToPath(new URL('../apps/web', import.meta.url)),
    configFile: fileURLToPath(new URL('../apps/web/vite.config.ts', import.meta.url)),
    server: { host: '127.0.0.1', port: 5173, strictPort: true, proxy: { '/api': base } },
  })
  await server.listen()
  browser = await chromium.launch({ executablePath: process.env.CHEMIFREE_BROWSER, headless: true })
  const page = revealingSidePanel(await browser.newPage({ locale: 'en-US', viewport: { width: 1280, height: 900 } }))
  const errors = []
  const writes = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('request', (request) => { if (request.method() === 'POST' && request.url().endsWith('/transactions')) writes.push(request.postDataJSON()) })

  const button = (name) => page.getByRole('button', { name, exact: true })
  const canvas = page.locator('svg[data-structure-canvas]')
  const kindGroup = page.getByRole('group', { name: 'Symbol kind', exact: true })
  const kindButton = (label) => kindGroup.getByRole('button', { name: label, exact: true })
  const toolButton = (label) => page.getByRole('group', { name: 'Tool', exact: true }).getByRole('button', { name: label, exact: true })
  const sceneToggle = (target) => page.getByRole('button', { name: `Select scene object ${target}`, exact: true })
  const formFor = (target) => page.getByRole('form', { name: `Symbol at ${target}`, exact: true })
  const formButton = (target, name) => formFor(target).getByRole('button', { name, exact: true })
  const angleField = (target) => formFor(target).getByRole('textbox', { name: 'Angle', exact: true })
  const colourField = (target) => formFor(target).getByRole('textbox', { name: 'Color', exact: true })
  /** Waits until the Angle field of the symbol's form shows `text`: the form is rebuilt from the stored symbol after each update. */
  const angleShows = (target, text) => page.waitForFunction(({ target, text }) => {
    const field = [...document.querySelectorAll(`form[aria-label="Symbol at ${target}"] input`)].find((input) => input.labels?.[0]?.textContent === 'Angle')
    return field?.value === text
  }, { target, text }, { timeout: 5000 })
  const stored = async () => (await (await fetch(`${base}/api/v1/documents/${id}`)).json()).document
  const storedObject = async (target) => (await stored()).scene.objects.find((object) => object.id === target)
  /** The stem and crossbar lines of a symbol as the canvas paints them: their attribute values. */
  const inkLines = (target) => page.locator(`[data-scene-object="${target}"] line.stroke-foreground`).evaluateAll((lines) => lines.map((line) => ({
    x1: Number(line.getAttribute('x1')), y1: Number(line.getAttribute('y1')), x2: Number(line.getAttribute('x2')), y2: Number(line.getAttribute('y2')),
  })))

  async function screenPoint(point) {
    await canvas.scrollIntoViewIfNeeded()
    return canvas.evaluate((svg, point) => { const at = new DOMPoint(point.x, point.y).matrixTransform(svg.getScreenCTM()); return { x: at.x, y: at.y } }, point)
  }
  /** The page point at the canvas centre, rounded to whole pt, moved `dx` pt to the right. */
  async function centrePoint(dx) {
    await canvas.scrollIntoViewIfNeeded()
    const box = await canvas.boundingBox()
    const centre = await canvas.evaluate((svg, screen) => { const at = new DOMPoint(screen.x, screen.y).matrixTransform(svg.getScreenCTM().inverse()); return { x: at.x, y: at.y } }, { x: box.x + box.width / 2, y: box.y + box.height / 2 })
    return { x: Math.round(centre.x) + dx, y: Math.round(centre.y) }
  }
  /** The reply to the one transaction that carries exactly `commands`; any other transaction does not match. */
  function transactionReply(commands) {
    return page.waitForResponse((candidate) => candidate.request().method() === 'POST' && candidate.url().endsWith('/transactions') && isDeepStrictEqual(candidate.request().postDataJSON().commands, commands))
  }
  /** Clicks `action` and returns the document of the one transaction it sends, which must carry exactly `commands`. */
  async function sends(action, commands) {
    const [reply] = await Promise.all([transactionReply(commands), action.click()])
    assert.equal(reply.status(), 200, await reply.text())
    return (await reply.json()).document
  }
  /** Clicks the canvas at `point` with the current tool and returns the document of the one transaction it sends. */
  async function place(point, commands) {
    const at = await screenPoint(point)
    const [reply] = await Promise.all([transactionReply(commands), page.mouse.click(at.x, at.y)])
    assert.equal(reply.status(), 200, await reply.text())
    return (await reply.json()).document
  }
  /** Clicks the toolbar's Undo or Redo and waits for the history request it sends. */
  async function history(name) {
    const [reply] = await Promise.all([
      page.waitForResponse((candidate) => candidate.request().method() === 'POST' && candidate.url().endsWith(`/${name.toLowerCase()}`)),
      button(name).click(),
    ])
    assert.equal(reply.status(), 200, await reply.text())
  }
  /** Waits for the canvas to paint `count` marks matching `selector` under `target`; the assertion reports what it found. */
  async function painted(target, selector, count) {
    await page.waitForFunction(({ target, selector, count }) => document.querySelectorAll(`[data-scene-object="${target}"] ${selector}`).length === count,
      { target, selector, count }, { timeout: 5000 }).catch(() => {})
    assert.equal(await page.locator(`[data-scene-object="${target}"] ${selector}`).count(), count, `${target} paints ${count} ${selector}`)
  }

  /** Picks `kind`, clicks the canvas `(index - 3) * 14` pt from its centre, and checks the transaction and the marks it paints. */
  async function placeKind(kind, index) {
    stage = `place a ${kind.symbol}`
    await kindButton(kind.label).click()
    const point = await centrePoint((index - 3) * 14)
    const before = await stored()
    const writesBefore = writes.length
    const after = await place(point, [{ op: 'add_symbol', symbol: kind.symbol, position: point }])
    assert.equal(writes.length, writesBefore + 1, `one click sends one transaction for ${kind.symbol}`)
    assert.deepEqual(writes.at(-1).commands, [{ op: 'add_symbol', symbol: kind.symbol, position: point }])
    assert.equal(writes.at(-1).expected_revision, before.revision, 'the transaction names the revision the click was pressed at')
    const created = after.scene.objects.find((object) => !before.scene.objects.some((old) => old.id === object.id))
    assert.deepEqual(created, { id: created?.id, kind: 'symbol', parent: null, symbol: kind.symbol, position: point, angle_deg: 0, color: null })
    const { strokes, outlines, dots } = kind.marks
    await painted(created.id, MARKS, strokes + outlines + dots)
    await painted(created.id, 'line.stroke-foreground', strokes)
    await painted(created.id, 'circle[fill="none"].stroke-foreground', outlines)
    await painted(created.id, 'circle.fill-foreground', dots)
    assert.equal(await page.getByRole('form', { name: /^Symbol at / }).count(), 0, 'creation does not select the symbol')
    assert.equal(await sceneToggle(created.id).getAttribute('aria-pressed'), 'false')
    return created
  }
  /** Undo takes the symbol off the canvas and out of the document; redo brings back the same symbol with the same fields. */
  async function undoAndRedo(kind, symbol) {
    stage = 'undo and redo creation'
    await history('Undo')
    await page.locator(`[data-scene-object="${symbol.id}"]`).waitFor({ state: 'detached' })
    assert.equal(await storedObject(symbol.id), undefined, 'undo removes the symbol from the document')
    await history('Redo')
    await painted(symbol.id, 'line.stroke-foreground', kind.marks.strokes)
    assert.deepEqual(await storedObject(symbol.id), symbol, 'redo restores the same id and fields')
  }

  stage = 'the Symbol tool and its kind picker'
  await page.goto('http://127.0.0.1:5173/')
  await page.getByText('No document open').waitFor()
  await page.locator(`li[data-document-id="${id}"]`).getByRole('button', { name: 'Open', exact: true }).click()
  await canvas.waitFor()
  await toolButton('Select and move').click()
  await page.keyboard.press('s')
  await kindGroup.waitFor()
  assert.equal(await toolButton('Symbol').getAttribute('aria-pressed'), 'true')
  assert.deepEqual(await kindGroup.getByRole('button').evaluateAll((buttons) => buttons.map((item) => item.getAttribute('aria-label'))), KINDS.map((kind) => kind.label))
  assert.deepEqual(await kindGroup.getByRole('button').allTextContents(), KINDS.map((kind) => kind.glyph))
  assert.deepEqual(await kindGroup.getByRole('button').evaluateAll((buttons) => buttons.map((item) => item.getAttribute('aria-pressed'))), ['true', 'false', 'false', 'false', 'false', 'false', 'false'])

  stage = 'place each kind'
  const placed = new Map()
  for (const [index, kind] of KINDS.entries()) {
    const symbol = await placeKind(kind, index)
    placed.set(kind.symbol, symbol)
    if (index === 0) await undoAndRedo(kind, symbol)
  }

  stage = 'a drag with the Symbol tool places nothing'
  assert.equal(await kindButton('Dagger').getAttribute('aria-pressed'), 'true')
  const centre = await centrePoint(0)
  const from = await screenPoint({ x: centre.x, y: centre.y + 30 })
  const writesBefore = writes.length
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(from.x + 40, from.y, { steps: 4 })
  await page.mouse.up()
  const point = await centrePoint(-56)
  await place(point, [{ op: 'add_symbol', symbol: 'dagger', position: point }])
  assert.equal(writes.length, writesBefore + 1, 'the drag sent no transaction and the click sent one')
  assert.deepEqual(writes.at(-1).commands, [{ op: 'add_symbol', symbol: 'dagger', position: point }])

  stage = 'the form shows for exactly one selected symbol and its kind is read-only'
  const plus = placed.get('plus')
  const dagger = placed.get('dagger')
  assert.equal(await page.getByRole('form', { name: /^Symbol at / }).count(), 0)
  await sceneToggle(plus.id).click()
  await formFor(plus.id).waitFor()
  assert.match(await formFor(plus.id).textContent(), /Kind: Plus\./)
  assert.equal(await formFor(plus.id).getByRole('combobox').count(), 0, 'the kind is not a choice')
  await sceneToggle(dagger.id).click()
  await formFor(plus.id).waitFor({ state: 'detached' })
  assert.equal(await page.getByRole('form', { name: /^Symbol at / }).count(), 0, 'two selected symbols show no symbol form')
  await sceneToggle(plus.id).click()
  await formFor(dagger.id).waitFor()

  stage = 'an angle is parsed as typed, stored normalised and painted rotated clockwise'
  for (const invalid of ['', 'abc']) {
    await angleField(dagger.id).fill(invalid)
    assert.equal(await angleField(dagger.id).getAttribute('aria-invalid'), 'true', `"${invalid}" is not an angle`)
    assert.equal(await formButton(dagger.id, 'Apply').isDisabled(), true, `"${invalid}" keeps Apply disabled`)
  }
  await angleField(dagger.id).fill('450')
  assert.equal(await angleField(dagger.id).getAttribute('aria-invalid'), 'false')
  assert.equal(await formButton(dagger.id, 'Apply').isDisabled(), false)
  await sends(formButton(dagger.id, 'Apply'), [{ op: 'update_symbol', object: dagger.id, angle_deg: 450, color: null }])
  assert.equal((await storedObject(dagger.id)).angle_deg, 90, 'the server stores 450 as 90')
  // The layout of the new angle arrives one reply after the revision: wait for its horizontal stem, which 0 degrees does not have.
  await page.waitForFunction(({ target, y }) => [...document.querySelectorAll(`[data-scene-object="${target}"] line.stroke-foreground`)].some((line) =>
    Number(line.getAttribute('y1')) === y && Number(line.getAttribute('y2')) === y && Math.abs(Number(line.getAttribute('x2')) - Number(line.getAttribute('x1'))) === 10),
  { target: dagger.id, y: dagger.position.y }, { timeout: 5000 }).catch(() => {})
  const lines = await inkLines(dagger.id)
  assert.ok(lines.some((line) => line.y1 === line.y2 && line.y1 === dagger.position.y && Math.abs(line.x2 - line.x1) === 10),
    'the stem is horizontal through the position at 90 degrees')
  assert.ok(lines.some((line) => line.x1 === line.x2 && line.x1 === dagger.position.x + 2 && Math.abs(line.y2 - line.y1) === 5),
    'the crossbar is vertical 2 pt right of the position, so the mark turned clockwise')
  await angleShows(dagger.id, '90')
  assert.equal(await formButton(dagger.id, 'Apply').isDisabled(), true, 'the form shows the stored angle and nothing to apply')
  await angleField(dagger.id).fill('450')
  assert.equal(await formButton(dagger.id, 'Apply').isDisabled(), true, '450 is the stored angle 90 again, so Apply stays disabled')

  stage = '+90 and -90 apply at once and keep the stored colour'
  await sends(formButton(dagger.id, '+90'), [{ op: 'update_symbol', object: dagger.id, angle_deg: 180, color: null }])
  assert.equal((await storedObject(dagger.id)).angle_deg, 180)
  await angleShows(dagger.id, '180')
  await sends(formButton(dagger.id, '-90'), [{ op: 'update_symbol', object: dagger.id, angle_deg: 90, color: null }])
  assert.equal((await storedObject(dagger.id)).angle_deg, 90)
  await angleShows(dagger.id, '90')

  stage = 'the colour is strict and an uppercase colour paints the marks'
  await colourField(dagger.id).fill('#1a2b3c')
  assert.equal(await colourField(dagger.id).getAttribute('aria-invalid'), 'true')
  await formFor(dagger.id).getByRole('alert').filter({ hasText: 'uppercase' }).waitFor()
  assert.equal(await formButton(dagger.id, 'Apply').isDisabled(), true, 'a lowercase colour is not sent')
  await colourField(dagger.id).fill('#1A2B3C')
  assert.equal(await colourField(dagger.id).getAttribute('aria-invalid'), 'false')
  await sends(formButton(dagger.id, 'Apply'), [{ op: 'update_symbol', object: dagger.id, angle_deg: 90, color: '#1A2B3C' }])
  await painted(dagger.id, 'line[stroke="#1A2B3C"]', 2)

  stage = 'use default sends angle 0 and no colour, and undo restores the appearance'
  await sends(formButton(dagger.id, 'Use default'), [{ op: 'update_symbol', object: dagger.id, angle_deg: 0, color: null }])
  const reset = await storedObject(dagger.id)
  assert.deepEqual([reset.angle_deg, reset.color], [0, null])
  await angleShows(dagger.id, '0')
  assert.equal(await formButton(dagger.id, 'Use default').isDisabled(), true, 'the default symbol has nothing to reset')
  await history('Undo')
  const restored = await storedObject(dagger.id)
  assert.deepEqual([restored.angle_deg, restored.color], [90, '#1A2B3C'])
  await painted(dagger.id, 'line[stroke="#1A2B3C"]', 2)

  assert.deepEqual(errors, [])
  passed = true
  console.log('Symbol tool placement of every kind, picker, form, angle, colour, default and undo passed.')
} finally {
  await browser?.close()
  await server?.close()
  if (api?.pid && api.exitCode === null && api.signalCode === null) { const exited = once(api, 'exit'); api.kill('SIGTERM'); const force = setTimeout(() => api.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Symbol browser failed at ${stage}; artifacts: ${work}\n${log}`)
}
