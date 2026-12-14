// Real Orbital tool, orbital form and canvas marks (P36 S4b): the kind and fill pickers offer the nine kinds, and Shaded only where a kind
// allows it; a click places one orbital through one add_orbital, a drag places nothing, and the canvas paints the marks of each orbital's
// render.scene layout. The form sends each size, angle, fill and colour as one update_orbital built from the stored orbital.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'
import { revealingSidePanel } from './lib/side-panel-tab.mjs'

/** The nine kinds in contract order: the picker's accessible name and text, whether Shaded is offered, and the fill the picker shows after a switch from Shaded. */
const KINDS = [
  { name: 's orbital', text: 's', shadingOffered: true, fillFromShaded: 'Shaded' },
  { name: 'Oval', text: 'oval', shadingOffered: true, fillFromShaded: 'Shaded' },
  { name: 'Lobe', text: 'lobe', shadingOffered: true, fillFromShaded: 'Shaded' },
  { name: 'p orbital', text: 'p', shadingOffered: true, fillFromShaded: 'Shaded' },
  { name: 'Hybrid plus', text: 'sp+', shadingOffered: false, fillFromShaded: 'Filled' },
  { name: 'Hybrid minus', text: 'sp−', shadingOffered: false, fillFromShaded: 'Filled' },
  { name: 'dz2 plus', text: 'dz²+', shadingOffered: false, fillFromShaded: 'Filled' },
  { name: 'dz2 minus', text: 'dz²−', shadingOffered: false, fillFromShaded: 'Filled' },
  { name: 'dxy orbital', text: 'dxy', shadingOffered: false, fillFromShaded: 'Filled' },
]
/** Every ink mark of an orbital; the pointer targets and the selection underlay are not ink. */
const INK = 'path[pointer-events="none"]:not([class*="stroke-primary"])'
/** The ink marks painted solid with the theme foreground; a coloured solid mark carries its colour as its fill attribute instead. */
const SOLID = `${INK}.fill-foreground`

const work = mkdtempSync(join(tmpdir(), 'chemifree-orbital-'))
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers: { 'content-type': 'application/json', [token.header]: token.token, origin: base }, body: JSON.stringify({ request_id: 'orbital-browser-create', title: 'Orbitals' }) })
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
  const toolButton = (label) => page.getByRole('group', { name: 'Tool', exact: true }).getByRole('button', { name: label, exact: true })
  const kindGroup = page.getByRole('group', { name: 'Orbital kind', exact: true })
  const fillGroup = page.getByRole('group', { name: 'Orbital fill', exact: true })
  const kindButton = (name) => kindGroup.getByRole('button', { name, exact: true })
  const fillButton = (name) => fillGroup.getByRole('button', { name, exact: true })
  const sceneToggle = (target) => page.getByRole('button', { name: `Select scene object ${target}`, exact: true })
  const formFor = (target) => page.getByRole('form', { name: `Orbital at ${target}`, exact: true })
  const formButton = (target, name) => formFor(target).getByRole('button', { name, exact: true })
  const fieldFor = (target, label) => formFor(target).getByRole('textbox', { name: label, exact: true })
  const fillSelect = (target) => formFor(target).getByLabel('Fill', { exact: true })
  const alertFor = (target) => formFor(target).getByRole('alert')
  const stored = async () => (await (await fetch(`${base}/api/v1/documents/${id}`)).json()).document
  const storedObject = async (target) => (await stored()).scene.objects.find((object) => object.id === target)
  /** Opens the Fill choices of `target`'s form and returns their labels once the popup has mounted them. */
  async function openFillChoices(target) {
    await fillSelect(target).click()
    await page.getByRole('listbox').getByRole('option').first().waitFor()
    return page.getByRole('listbox').getByRole('option').allTextContents()
  }
  /** Waits until the form's `label` field shows `text` with the editor idle, then checks it: the form is rebuilt from the stored orbital after each update. */
  async function fieldShows(target, label, text) {
    await page.waitForFunction(({ target, label, text }) => {
      const field = [...document.querySelectorAll(`form[aria-label="Orbital at ${target}"] input`)].find((input) => input.labels?.[0]?.textContent === label)
      return field?.value === text && !field.disabled
    }, { target, label, text }, { timeout: 5000 }).catch(() => {})
    assert.equal(await fieldFor(target, label).inputValue(), text, `the ${label} field shows the stored orbital`)
  }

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
  /** The reply to the next transaction the page sends, from the moment it is called. */
  function nextTransaction() {
    return page.waitForResponse((candidate) => candidate.request().method() === 'POST' && candidate.url().endsWith('/transactions'))
  }
  /** Clicks `action`; the one transaction it sends must carry exactly `commands`. Returns the document it replied with. */
  async function sends(action, commands) {
    const [reply] = await Promise.all([nextTransaction(), action.click()])
    assert.deepEqual(reply.request().postDataJSON().commands, commands, 'the click sends the commands the form builds from the stored orbital')
    assert.equal(reply.status(), 200, await reply.text())
    return (await reply.json()).document
  }
  /** Clicks the canvas at `point` with the current tool; the one transaction it sends must carry exactly `commands`. */
  async function place(point, commands) {
    const at = await screenPoint(point)
    const [reply] = await Promise.all([nextTransaction(), page.mouse.click(at.x, at.y)])
    assert.deepEqual(reply.request().postDataJSON().commands, commands, 'the click sends the one add_orbital for the pointer')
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
  /** One click with the Orbital tool at `point`: one transaction that carries `command`, and the orbital it stores, paints and leaves unselected. */
  async function placeOrbital(point, command, expected, paint) {
    const before = await stored()
    const writesBefore = writes.length
    const after = await place(point, [command])
    assert.equal(writes.length, writesBefore + 1, 'one click sends one transaction')
    assert.equal(writes.at(-1).expected_revision, before.revision, 'the transaction names the revision the click was pressed at')
    const created = after.scene.objects.find((object) => !before.scene.objects.some((old) => old.id === object.id))
    assert.ok(created, 'the click adds one orbital')
    assert.deepEqual(await storedObject(created.id), { kind: 'orbital', id: created.id, parent: null, ...expected })
    await painted(created.id, INK, paint.ink)
    await painted(created.id, SOLID, paint.solid)
    assert.equal(await page.getByRole('form', { name: /^Orbital at / }).count(), 0, 'creation does not select the orbital')
    assert.equal(await sceneToggle(created.id).getAttribute('aria-pressed'), 'false')
    return storedObject(created.id)
  }
  /** Undo takes the orbital off the canvas and out of the document; redo brings back the same orbital with the same fields. */
  async function undoAndRedo(orbital, ink) {
    await history('Undo')
    await page.locator(`[data-scene-object="${orbital.id}"]`).waitFor({ state: 'detached' })
    assert.equal(await storedObject(orbital.id), undefined, 'undo removes the orbital from the document')
    await history('Redo')
    await painted(orbital.id, INK, ink)
    assert.deepEqual(await storedObject(orbital.id), orbital, 'redo restores the same id and fields')
  }

  stage = 'the Orbital tool and its kind and fill pickers'
  await page.goto('http://127.0.0.1:5173/')
  await page.getByText('No document open').waitFor()
  await page.locator(`li[data-document-id="${id}"]`).getByRole('button', { name: 'Open', exact: true }).click()
  await canvas.waitFor()
  await toolButton('Select and move').click()
  await page.keyboard.press('o')
  await kindGroup.waitFor()
  assert.equal(await toolButton('Orbital').getAttribute('aria-pressed'), 'true')
  assert.deepEqual(await kindGroup.getByRole('button').evaluateAll((buttons) => buttons.map((item) => item.getAttribute('aria-label'))), KINDS.map((kind) => kind.name))
  assert.deepEqual(await kindGroup.getByRole('button').allTextContents(), KINDS.map((kind) => kind.text))
  assert.deepEqual(await kindGroup.getByRole('button').evaluateAll((buttons) => buttons.map((item) => item.getAttribute('aria-pressed'))), ['false', 'false', 'false', 'true', 'false', 'false', 'false', 'false', 'false'])
  assert.deepEqual(await fillGroup.getByRole('button').allTextContents(), ['Open', 'Filled', 'Shaded'])
  assert.deepEqual(await fillGroup.getByRole('button').evaluateAll((buttons) => buttons.map((item) => item.getAttribute('aria-pressed'))), ['true', 'false', 'false'])
  assert.equal(await fillButton('Shaded').isDisabled(), false, 'the default p orbital offers Shaded')

  stage = 'place a p orbital'
  const pPoint = await centrePoint(0)
  const p = await placeOrbital(pPoint, { op: 'add_orbital', orbital: 'p', position: pPoint, fill: 'open' },
    { orbital: 'p', position: pPoint, size: 20, angle_deg: 0, fill: 'open', color: null }, { ink: 2, solid: 0 })
  stage = 'undo and redo the placed p orbital'
  await undoAndRedo(p, 2)

  stage = 'Shaded is offered only for s, oval, lobe and p; a switch from Shaded falls back to Filled'
  for (const kind of KINDS) {
    await kindButton('p orbital').click()
    await fillButton('Shaded').click()
    await kindButton(kind.name).click()
    assert.equal(await fillButton('Shaded').isDisabled(), !kind.shadingOffered, `${kind.name}: Shaded offered is ${kind.shadingOffered}`)
    assert.equal(await fillButton(kind.fillFromShaded).getAttribute('aria-pressed'), 'true', `${kind.name}: the fill is ${kind.fillFromShaded}`)
  }

  stage = 'place a dxy orbital'
  const dPoint = await centrePoint(40)
  const d = await placeOrbital(dPoint, { op: 'add_orbital', orbital: 'dxy', position: dPoint, fill: 'filled', angle_deg: 45 },
    { orbital: 'dxy', position: dPoint, size: 20, angle_deg: 45, fill: 'filled', color: null }, { ink: 4, solid: 2 })

  stage = 'a drag places nothing; the next click places one dxy orbital'
  const writesBeforeDrag = writes.length
  const dragFrom = await screenPoint(await centrePoint(-60))
  await page.mouse.move(dragFrom.x, dragFrom.y)
  await page.mouse.down()
  await page.mouse.move(dragFrom.x + 40, dragFrom.y, { steps: 4 })
  await page.mouse.up()
  const ePoint = await centrePoint(-100)
  const e = await placeOrbital(ePoint, { op: 'add_orbital', orbital: 'dxy', position: ePoint, fill: 'filled', angle_deg: 45 },
    { orbital: 'dxy', position: ePoint, size: 20, angle_deg: 45, fill: 'filled', color: null }, { ink: 4, solid: 2 })
  assert.equal(writes.length, writesBeforeDrag + 1, 'the drag sent no transaction and the click sent one')

  stage = 'the Orbital form shows for exactly one selected orbital'
  await sceneToggle(p.id).click()
  await formFor(p.id).waitFor()
  assert.match(await formFor(p.id).textContent(), /Kind: p orbital\./)
  assert.equal(await formFor(p.id).getByLabel('Kind', { exact: true }).count(), 0, 'the kind is not a choice')
  await sceneToggle(p.id).click()
  await formFor(p.id).waitFor({ state: 'detached' })
  assert.equal(await page.getByRole('form', { name: /^Orbital at / }).count(), 0, 'no selection shows no orbital form')
  await sceneToggle(p.id).click()
  await sceneToggle(d.id).click()
  await formFor(p.id).waitFor({ state: 'detached' })
  assert.equal(await page.getByRole('form', { name: /^Orbital at / }).count(), 0, 'two selected orbitals show no orbital form')
  await sceneToggle(d.id).click()
  await formFor(p.id).waitFor()

  stage = 'a size outside 4 to 200 pt or blank is invalid and sends nothing'
  const sentBeforeSizes = writes.length
  for (const invalid of ['3.99', '', '200.01']) {
    await fieldFor(p.id, 'Size').fill(invalid)
    assert.equal(await fieldFor(p.id, 'Size').getAttribute('aria-invalid'), 'true', `"${invalid}" is not a size`)
    assert.equal((await alertFor(p.id).textContent()).trim(), 'Enter a size from 4 to 200 pt.')
    assert.equal(await formButton(p.id, 'Apply').isDisabled(), true, `"${invalid}" keeps Apply disabled`)
  }
  await fieldFor(p.id, 'Size').fill('40')
  assert.equal(await fieldFor(p.id, 'Size').getAttribute('aria-invalid'), 'false')
  await sends(formButton(p.id, 'Apply'), [{ op: 'update_orbital', object: p.id, size: 40, angle_deg: 0, fill: 'open', color: null }])
  assert.equal(writes.length, sentBeforeSizes + 1, 'the invalid sizes sent nothing')
  await fieldShows(p.id, 'Size', '40')

  stage = 'undo rebuilds the form from the restored orbital and drops the draft'
  await fieldFor(p.id, 'Size').fill('60')
  await history('Undo')
  assert.equal((await storedObject(p.id)).size, 20, 'undo restores the size before the update')
  await fieldShows(p.id, 'Size', '20')
  await history('Redo')
  assert.equal((await storedObject(p.id)).size, 40, 'redo restores the size after the update')
  await fieldShows(p.id, 'Size', '40')

  stage = 'an angle that normalises to the stored angle keeps Apply disabled'
  await fieldFor(p.id, 'Angle').fill('360')
  assert.equal(await fieldFor(p.id, 'Angle').getAttribute('aria-invalid'), 'false')
  assert.equal(await formButton(p.id, 'Apply').isDisabled(), true, '360 normalises to the stored angle 0, so Apply stays disabled')
  const sentBeforeQuarterTurns = writes.length

  stage = '+90 and -90 turn the stored orbital and do not send the typed size'
  await fieldFor(p.id, 'Size').fill('50')
  await sends(formButton(p.id, '+90'), [{ op: 'update_orbital', object: p.id, size: 40, angle_deg: 90, fill: 'open', color: null }])
  assert.equal(writes.length, sentBeforeQuarterTurns + 1, 'only the +90 sent a transaction')
  await fieldShows(p.id, 'Size', '40')
  await fieldShows(p.id, 'Angle', '90')
  await sends(formButton(p.id, '-90'), [{ op: 'update_orbital', object: p.id, size: 40, angle_deg: 0, fill: 'open', color: null }])
  await fieldShows(p.id, 'Angle', '0')

  stage = 'the Fill choices follow the kind and Apply sends the chosen fill'
  await sceneToggle(p.id).click()
  await sceneToggle(d.id).click()
  await formFor(d.id).waitFor()
  assert.deepEqual(await openFillChoices(d.id), ['Open', 'Filled'], 'a dxy orbital offers no Shaded')
  await page.keyboard.press('Escape')
  await page.getByRole('listbox').waitFor({ state: 'detached' })
  assert.match(await fillSelect(d.id).textContent(), /^Filled/, 'Escape keeps the dxy fill')
  await sceneToggle(d.id).click()
  await formFor(d.id).waitFor({ state: 'detached' })
  await sceneToggle(p.id).click()
  await formFor(p.id).waitFor()
  assert.deepEqual(await openFillChoices(p.id), ['Open', 'Filled', 'Shaded'], 'a p orbital offers Shaded')
  await page.getByRole('option', { name: 'Filled', exact: true }).click()
  await page.getByRole('listbox').waitFor({ state: 'detached' })
  assert.match(await fillSelect(p.id).textContent(), /^Filled/, 'the Fill select shows the chosen fill')
  await sends(formButton(p.id, 'Apply'), [{ op: 'update_orbital', object: p.id, size: 40, angle_deg: 0, fill: 'filled', color: null }])
  await painted(p.id, INK, 2)
  await painted(p.id, SOLID, 1)

  stage = 'the colour is strict; an uppercase colour is sent and painted'
  const sentBeforeColour = writes.length
  await fieldFor(p.id, 'Color').fill('#ff0000')
  assert.equal(await fieldFor(p.id, 'Color').getAttribute('aria-invalid'), 'true')
  assert.equal((await alertFor(p.id).textContent()).trim(), 'Enter #RRGGBB with uppercase hex digits, or leave the colour blank.')
  assert.equal(await formButton(p.id, 'Apply').isDisabled(), true, 'a lowercase colour is not sent')
  await fieldFor(p.id, 'Color').fill('#FF0000')
  assert.equal(await fieldFor(p.id, 'Color').getAttribute('aria-invalid'), 'false')
  await sends(formButton(p.id, 'Apply'), [{ op: 'update_orbital', object: p.id, size: 40, angle_deg: 0, fill: 'filled', color: '#FF0000' }])
  assert.equal(writes.length, sentBeforeColour + 1, 'the lowercase colour sent nothing')
  await painted(p.id, `${INK}[stroke="#FF0000"]`, 2)
  await painted(p.id, `${INK}[fill="#FF0000"]`, 1)

  stage = 'use default sends the model defaults, and undo restores the appearance'
  const edited = await storedObject(p.id)
  await sends(formButton(p.id, 'Use default'), [{ op: 'update_orbital', object: p.id, size: 20, angle_deg: 0, fill: 'open', color: null }])
  await fieldShows(p.id, 'Size', '20')
  assert.equal(await formButton(p.id, 'Use default').isDisabled(), true, 'the default orbital has nothing to reset')
  await history('Undo')
  await fieldShows(p.id, 'Size', '40')
  assert.match(await fillSelect(p.id).textContent(), /^Filled/, 'undo restores the Filled fill in the form')
  assert.equal(await fieldFor(p.id, 'Color').inputValue(), '#FF0000')
  assert.deepEqual(await storedObject(p.id), edited, 'undo restores the stored orbital')

  stage = 'the canvas paints every orbital'
  await painted(p.id, INK, 2)
  await painted(d.id, INK, 4)
  await painted(e.id, INK, 4)
  assert.deepEqual(errors, [])
  passed = true
  console.log('Orbital tool pickers, placement, shading fallback, drag, form, size, angle, fill, colour, default and undo passed.')
} finally {
  await browser?.close()
  await server?.close()
  if (api?.pid && api.exitCode === null && api.signalCode === null) { const exited = once(api, 'exit'); api.kill('SIGTERM'); const force = setTimeout(() => api.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Orbital browser failed at ${stage}; artifacts: ${work}\n${log}`)
}
