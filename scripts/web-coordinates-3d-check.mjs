// Stored 3D coordinates in the web app (P37 S1c): the status line of the first placement, and the one-atom form that edits an
// atom's x, y and z through set_atom_coordinates_3d. Each change is followed through the stored document, the status line and
// the form. The form sends nothing when unchanged, invalid, composing (IME), or when the selection is not exactly one atom.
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

/** A two-atom V2000 molfile whose line 2 carries the 3D dimension code (bytes 21-22): carbon and oxygen, x y z in angstrom. */
const MOL_3D = ['Coordinates 3D', ' '.repeat(20) + '3D', '', '  2  1  0  0  0  0  0  0  0  0999 V2000', '    0.5000    1.2500   -0.7500 C   0  0  0  0  0  0  0  0  0  0  0  0', '    1.7000    1.2500    0.4000 O   0  0  0  0  0  0  0  0  0  0  0  0', '  1  2  1  0  0  0  0', 'M  END', ''].join('\n')
const AXES = ['X', 'Y', 'Z']
const ALL = '3D coordinates: all 2 atoms'
const ONE_OF_TWO = '3D coordinates: 1 of 2 atoms'
const RANGE_MESSAGE = 'Enter numbers between -10000 and 10000 angstrom.'

const work = mkdtempSync(join(tmpdir(), 'chemifree-coordinates-3d-'))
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers: { 'content-type': 'application/json', [token.header]: token.token, origin: base }, body: JSON.stringify({ request_id: 'coordinates-3d-browser-create', title: 'Coordinates 3D' }) })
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
  page.setDefaultTimeout(10_000)
  const errors = []
  const writes = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('request', (request) => { if (request.method() === 'POST' && request.url().endsWith('/transactions')) writes.push(request.postDataJSON()) })

  const button = (name) => page.getByRole('button', { name, exact: true })
  const canvas = page.locator('svg[data-structure-canvas]')
  const inspector = page.locator('aside[aria-label="Selection"]')
  const status = page.getByTestId('coordinates-3d-status')
  const toolButton = (label) => page.getByRole('group', { name: 'Tool', exact: true }).getByRole('button', { name: label, exact: true })
  const heading = (name) => inspector.getByRole('heading', { level: 3, name, exact: true })
  const form = (atomId) => page.getByRole('form', { name: `3D coordinates of ${atomId}`, exact: true })
  const field = (atomId, axis) => form(atomId).getByRole('textbox', { name: axis, exact: true })
  const formButton = (atomId, name) => form(atomId).getByRole('button', { name, exact: true })
  const stored = async () => (await (await fetch(`${base}/api/v1/documents/${id}`)).json()).document
  const atomOf = (document, atomId) => document.atoms.find((atom) => atom.id === atomId)
  const submits = () => page.evaluate(() => window.coordinatesSubmits)

  /** Waits up to 5 s for the field to show `text`, then asserts it: the form is rebuilt from the stored coordinates after each change. */
  async function fieldShows(atomId, axis, text) {
    await page.waitForFunction(({ atomId, axis, text }) => [...document.querySelectorAll(`form[aria-label="3D coordinates of ${atomId}"] input`)].find((input) => input.labels?.[0]?.textContent === axis)?.value === text,
      { atomId, axis, text }, { timeout: 5000 }).catch(() => {})
    assert.equal(await field(atomId, axis).inputValue(), text, `${axis} of ${atomId} shows "${text}"`)
  }
  /** Waits for the X, Y and Z fields to show `texts` in order. */
  async function fieldsShow(atomId, texts) {
    for (const [index, axis] of AXES.entries()) await fieldShows(atomId, axis, texts[index])
  }
  /** Waits up to 5 s for the form's button to reach `disabled`, then asserts it. */
  async function buttonIs(atomId, name, disabled) {
    await page.waitForFunction(({ atomId, name, disabled }) => [...document.querySelectorAll(`form[aria-label="3D coordinates of ${atomId}"] button`)].find((item) => item.textContent === name)?.disabled === disabled,
      { atomId, name, disabled }, { timeout: 5000 }).catch(() => {})
    assert.equal(await formButton(atomId, name).isDisabled(), disabled, `${name} of ${atomId} is ${disabled ? 'disabled' : 'enabled'}`)
  }
  /** Waits up to 5 s for the status line to read `text`, then asserts what it reads. */
  async function statusReads(text) {
    await page.waitForFunction((text) => document.querySelector('[data-testid="coordinates-3d-status"]')?.textContent === text, text, { timeout: 5000 }).catch(() => {})
    const shown = (await status.count()) === 1 ? await status.textContent() : null
    assert.equal(shown, text, 'the 3D status line')
  }

  async function screenPoint(point) {
    await canvas.scrollIntoViewIfNeeded()
    return canvas.evaluate((svg, point) => { const at = new DOMPoint(point.x, point.y).matrixTransform(svg.getScreenCTM()); return { x: at.x, y: at.y } }, point)
  }
  /** Clicks a page point on the canvas with the select tool; Shift adds the target to the selection instead of replacing it. */
  async function clickPoint(point, additive = false) {
    const at = await screenPoint(point)
    if (additive) await page.keyboard.down('Shift')
    await page.mouse.click(at.x, at.y)
    if (additive) await page.keyboard.up('Shift')
  }
  /** A screen point on empty canvas: the grid point that hit-tests to the canvas itself (not a drawn item or a panel over it), farthest from every atom. */
  async function emptyPoint(atoms) {
    await canvas.scrollIntoViewIfNeeded()
    return canvas.evaluate((svg, atoms) => {
      const box = svg.getBoundingClientRect()
      let best = null
      for (let column = 1; column < 10; column += 1) {
        for (let row = 1; row < 6; row += 1) {
          const x = box.left + (box.width * column) / 10
          const y = box.top + (box.height * row) / 6
          const hit = document.elementFromPoint(x, y)
          if (hit === null || hit.closest('svg[data-structure-canvas]') !== svg || !['svg', 'rect', 'g'].includes(hit.tagName)) continue
          const at = new DOMPoint(x, y).matrixTransform(svg.getScreenCTM().inverse())
          const gap = Math.min(...atoms.map((atom) => Math.hypot(atom.position.x - at.x, atom.position.y - at.y)))
          if (best === null || gap > best.gap) best = { x, y, gap }
        }
      }
      if (best === null) throw new Error('no empty canvas point is free of drawn items and panels')
      return { x: best.x, y: best.y }
    }, atoms)
  }
  /** Clicks empty canvas, which clears the selection, and waits until the inspector shows nothing selected. */
  async function clearSelection(atoms) {
    const empty = await emptyPoint(atoms)
    await page.mouse.click(empty.x, empty.y)
    await heading('Selection').waitFor()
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
  /** Clicks the toolbar's Undo or Redo and waits for the history request it sends. */
  async function history(name) {
    const [reply] = await Promise.all([
      page.waitForResponse((candidate) => candidate.request().method() === 'POST' && candidate.url().endsWith(`/${name.toLowerCase()}`)),
      button(name).click(),
    ])
    assert.equal(reply.status(), 200, await reply.text())
  }

  stage = 'an empty drawing shows no 3D status line'
  await page.goto('http://127.0.0.1:5173/')
  await page.getByText('No document open').waitFor()
  await page.locator(`li[data-document-id="${id}"]`).getByRole('button', { name: 'Open', exact: true }).click()
  await canvas.waitFor()
  await heading('Selection').waitFor()
  assert.equal(await status.count(), 0, 'a drawing without atoms has no 3D status line')
  // Counts the submit events of the page's forms, so a press that submits is visible as soon as the press returns.
  await page.evaluate(() => {
    window.coordinatesSubmits = 0
    document.addEventListener('submit', () => { window.coordinatesSubmits += 1 }, true)
  })

  stage = 'a 3D molfile import shows all atoms and stores each atom x, y, z'
  const card = page.getByRole('region', { name: 'Import', exact: true })
  await card.getByLabel('Text to import', { exact: true }).fill(MOL_3D)
  await card.getByRole('button', { name: 'Preview MOL text', exact: true }).click()
  await card.getByRole('button', { name: 'Import MOL text', exact: true }).click()
  await statusReads(ALL)
  const imported = await stored()
  const [carbon, oxygen] = ['C', 'O'].map((element) => imported.atoms.find((atom) => atom.element === element))
  assert.equal(imported.atoms.length, 2, 'the molfile has two atoms')
  assert.equal(imported.bonds.length, 1, 'the molfile bond is imported')
  assert.deepEqual(carbon?.xyz, { x: 0.5, y: 1.25, z: -0.75 }, 'the carbon keeps its 3D position')
  assert.deepEqual(oxygen?.xyz, { x: 1.7, y: 1.25, z: 0.4 }, 'the oxygen keeps its 3D position')
  const instance = imported.scene.instances[0].id
  assert.deepEqual(imported.scene.instances[0].positions.find((item) => item.atom === carbon?.id)?.xyz, { x: 0.5, y: 1.25, z: -0.75 }, 'the first placement keeps the carbon xyz')
  assert.deepEqual(imported.scene.instances[0].positions.find((item) => item.atom === oxygen?.id)?.xyz, { x: 1.7, y: 1.25, z: 0.4 }, 'the first placement keeps the oxygen xyz')
  // The molfile's y is inverted onto the page, so the imported atoms lie above the page origin, outside the opening view: Fit drawing brings them into view.
  await page.getByRole('toolbar', { name: 'Canvas view', exact: true }).getByRole('button', { name: 'Fit drawing', exact: true }).click()

  stage = 'one selected atom shows its stored coordinates; unchanged values send nothing'
  await toolButton('Select and move').click()
  await clickPoint(carbon.position)
  await heading(`Atom ${carbon.id}`).waitFor()
  await form(carbon.id).waitFor()
  await fieldsShow(carbon.id, ['0.5', '1.25', '-0.75'])
  await buttonIs(carbon.id, 'Apply', true)
  await buttonIs(carbon.id, 'Clear', false)
  const unchanged = { writes: writes.length, submits: await submits() }
  await field(carbon.id, 'X').press('Enter')
  assert.equal(await submits(), unchanged.submits, 'Enter submits nothing when the values are unchanged')
  assert.equal(writes.length, unchanged.writes, 'unchanged values send no transaction')

  stage = 'invalid coordinates disable Apply, show the range message and send nothing'
  for (const invalid of ['10000.0001', '0x10', '']) {
    await field(carbon.id, 'Z').fill(invalid)
    await buttonIs(carbon.id, 'Apply', true)
    assert.equal(await field(carbon.id, 'Z').getAttribute('aria-invalid'), 'true', `"${invalid}" is not a coordinate`)
    assert.equal(await form(carbon.id).getByRole('alert').textContent(), RANGE_MESSAGE, `"${invalid}" shows the range message`)
    const before = { writes: writes.length, submits: await submits() }
    await field(carbon.id, 'Z').press('Enter')
    assert.equal(await submits(), before.submits, `Enter with "${invalid}" submits nothing`)
    assert.equal(writes.length, before.writes, `Enter with "${invalid}" sends no transaction`)
  }

  stage = 'IME composition disables Apply and sends nothing until composition ends'
  await field(carbon.id, 'Z').fill('3')
  await buttonIs(carbon.id, 'Apply', false)
  await field(carbon.id, 'Z').dispatchEvent('compositionstart')
  await buttonIs(carbon.id, 'Apply', true)
  const composing = { writes: writes.length, submits: await submits() }
  await field(carbon.id, 'Z').press('Enter')
  assert.equal(await submits(), composing.submits, 'Enter submits nothing while composing')
  assert.equal(writes.length, composing.writes, 'Enter sends no transaction while composing')
  await field(carbon.id, 'Z').dispatchEvent('compositionend')
  await buttonIs(carbon.id, 'Apply', false)

  stage = 'Apply sends one set_atom_coordinates_3d and the stored coordinates follow'
  for (const [axis, text] of [['X', '10000'], ['Y', '-10000'], ['Z', '3']]) await field(carbon.id, axis).fill(text)
  await buttonIs(carbon.id, 'Apply', false)
  const beforeApply = await stored()
  const writesBeforeApply = writes.length
  const applied = await sends(formButton(carbon.id, 'Apply'), [{ op: 'set_atom_coordinates_3d', instance, atoms: [{ atom: carbon.id, xyz: { x: 10000, y: -10000, z: 3 } }] }])
  assert.equal(writes.length, writesBeforeApply + 1, 'one click sends one transaction')
  assert.equal(applied.revision, beforeApply.revision + 1, 'the reply is the next revision')
  assert.deepEqual(atomOf(await stored(), carbon.id).xyz, { x: 10000, y: -10000, z: 3 }, 'the stored carbon has the applied xyz')
  await statusReads(ALL)
  await fieldsShow(carbon.id, ['10000', '-10000', '3'])

  stage = 'Undo restores the imported coordinates in the document and the form'
  await history('Undo')
  assert.deepEqual(atomOf(await stored(), carbon.id).xyz, { x: 0.5, y: 1.25, z: -0.75 }, 'undo restores the stored carbon xyz')
  await fieldsShow(carbon.id, ['0.5', '1.25', '-0.75'])

  stage = 'Clear sends xyz null; the atom loses its coordinates and the status counts 1 of 2'
  await sends(formButton(carbon.id, 'Clear'), [{ op: 'set_atom_coordinates_3d', instance, atoms: [{ atom: carbon.id, xyz: null }] }])
  assert.equal(Object.hasOwn(atomOf(await stored(), carbon.id), 'xyz'), false, 'the cleared carbon has no xyz key')
  await statusReads(ONE_OF_TWO)
  await fieldsShow(carbon.id, ['', '', ''])
  await buttonIs(carbon.id, 'Clear', true)
  await buttonIs(carbon.id, 'Apply', true)

  stage = 'coordinates can be set on an atom that has none'
  for (const [axis, text] of [['X', '1'], ['Y', '2'], ['Z', '3']]) await field(carbon.id, axis).fill(text)
  await buttonIs(carbon.id, 'Apply', false)
  await sends(formButton(carbon.id, 'Apply'), [{ op: 'set_atom_coordinates_3d', instance, atoms: [{ atom: carbon.id, xyz: { x: 1, y: 2, z: 3 } }] }])
  assert.deepEqual(atomOf(await stored(), carbon.id).xyz, { x: 1, y: 2, z: 3 }, 'the carbon has the coordinates it was set to')
  await statusReads(ALL)

  stage = 'the form shows only for exactly one selected atom; the status line stays'
  const current = await stored()
  const bond = current.bonds[0]
  const [begin, end] = [atomOf(current, bond.begin), atomOf(current, bond.end)]
  const middle = { x: (begin.position.x + end.position.x) / 2, y: (begin.position.y + end.position.y) / 2 }
  await clearSelection(current.atoms)
  assert.equal(await form(carbon.id).count(), 0, 'no selection shows no form')
  await statusReads(ALL)
  // An atom with a bond: the bond line starts at the atom centre, so the atom is clicked while no bond is selected.
  await clickPoint(carbon.position)
  await heading(`Atom ${carbon.id}`).waitFor()
  await form(carbon.id).waitFor()
  await clickPoint(middle, true)
  await heading('2 selected').waitFor()
  assert.equal(await form(carbon.id).count(), 0, 'an atom with a bond selected shows no form')
  await statusReads(ALL)
  await clearSelection(current.atoms)
  await clickPoint(middle)
  await heading(`Bond ${bond.id}`).waitFor()
  assert.equal(await form(carbon.id).count(), 0, 'a selected bond shows no form')
  await statusReads(ALL)
  await clearSelection(current.atoms)
  await clickPoint(carbon.position)
  await heading(`Atom ${carbon.id}`).waitFor()
  await form(carbon.id).waitFor()
  await clickPoint(oxygen.position, true)
  await heading('2 selected').waitFor()
  assert.equal(await form(carbon.id).count(), 0, 'two selected atoms show no form')
  await statusReads(ALL)

  stage = 'a valid Enter submits once: the control for the Enter checks above'
  await clearSelection(current.atoms)
  await clickPoint(oxygen.position)
  await heading(`Atom ${oxygen.id}`).waitFor()
  await form(oxygen.id).waitFor()
  await fieldsShow(oxygen.id, ['1.7', '1.25', '0.4'])
  await field(oxygen.id, 'Z').fill('0.5')
  await buttonIs(oxygen.id, 'Apply', false)
  const control = { writes: writes.length, submits: await submits() }
  const [reply] = await Promise.all([
    transactionReply([{ op: 'set_atom_coordinates_3d', instance, atoms: [{ atom: oxygen.id, xyz: { x: 1.7, y: 1.25, z: 0.5 } }] }]),
    field(oxygen.id, 'Z').press('Enter'),
  ])
  assert.equal(reply.status(), 200, await reply.text())
  assert.equal(await submits(), control.submits + 1, 'a valid Enter submits once')
  assert.equal(writes.length, control.writes + 1, 'a valid Enter sends one transaction')

  stage = 'no page errors'
  assert.deepEqual(errors, [])
  passed = true
  console.log('Stored 3D coordinates: status line, one-atom form, guards, Apply, Undo, Clear, set-from-none and the single-atom rule passed.')
} finally {
  await browser?.close()
  await server?.close()
  if (api?.pid && api.exitCode === null && api.signalCode === null) { const exited = once(api, 'exit'); api.kill('SIGTERM'); const force = setTimeout(() => api.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Coordinates 3D browser check failed at ${stage}; artifacts: ${work}\n${log}`)
}
