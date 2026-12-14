// Geometry editing in the browser (P37 S2b): the Geometry card adds geometry from the selection in selection order, a geometry
// mark is a canvas target that selects its object, the inspector shows its kind, bases and live 2D and 3D values and states,
// Apply sends one update_geometry that names only the colour, Delete removes the object through the existing path, the scene
// list names it, a plane over atoms without 3D coordinates is refused and leaves the drawing unchanged, and the fit box holds
// the marks. The stored document and the service's replies are the reference for every expected value.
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
import { openSavedDocument } from './lib/open-document-smoke.mjs'

/** The atoms in pt. a1 to a3 get 3D coordinates below; a4 to a6 keep none, so a plane over them is refused. */
const ATOM_POINT = {
  a1: { x: 100, y: 100 },
  a2: { x: 140, y: 100 },
  a3: { x: 120, y: 130 },
  a4: { x: 300, y: 300 },
  a5: { x: 340, y: 300 },
  a6: { x: 320, y: 330 },
}

/** The stored 3D coordinates of a1 to a3 in angstrom. */
const ATOM_XYZ = {
  a1: { x: 0, y: 0, z: 0 },
  a2: { x: 1.5, y: 0, z: 0 },
  a3: { x: 0, y: 1.5, z: 0 },
}

/**
 * The centroid of a2 and a1 is the point (120, 100) in pt, and its vertical stroke runs from y 96 to y 104. The point 3 pt
 * above that centre lies on the stroke, 9 pt above the top edge (y 106) of the plane outline of a1, a2 and a3, and 20 pt from
 * every atom, so the stroke is the only mark under it.
 */
const CENTROID_MARK_POINT = { x: 120, y: 97 }

/**
 * The point 20 of the way from a1 (100, 100) to a2 (140, 100) is (900, 100). Its 8 pt asterisk has strokes at 90, 30 and 150
 * degrees, each ending 4 pt from the centre, so the 30 and 150 degree strokes reach 4 * cos 30 degrees either side of x 900.
 */
const FRACTION_POINT = { x: 900, y: 100 }
const ASTERISK_REACH_PT = 4 * Math.cos(Math.PI / 6)

/**
 * Whether each add button is enabled with two atoms selected: a centroid, a line and a point_at take two points, a plane takes
 * three, and a normal takes one point and one plane.
 */
const TWO_ATOMS_ENABLED = [
  { label: 'Add centroid', enabled: true },
  { label: 'Add line', enabled: true },
  { label: 'Add plane', enabled: false },
  { label: 'Add point at distance', enabled: true },
  { label: 'Add point at fraction', enabled: true },
  { label: 'Add normal', enabled: false },
]

const work = mkdtempSync(join(tmpdir(), 'chemifree-geometry-edit-'))
let apiServer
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
  apiServer = spawn(resolve(metadata.target_directory, 'debug', `chemifree-api${process.platform === 'win32' ? '.exe' : ''}`), ['--port', '0'], { env, stdio: ['ignore', 'ignore', 'pipe'] })
  const base = await new Promise((ready, reject) => {
    const timer = setTimeout(() => reject(new Error(`API startup timed out: ${log}`)), 15_000)
    apiServer.once('error', (error) => { clearTimeout(timer); reject(error) })
    apiServer.once('exit', (code) => { clearTimeout(timer); reject(new Error(`API exited (${code}): ${log}`)) })
    apiServer.stderr.on('data', (data) => {
      log += data.toString()
      const match = log.match(/listening on (http:\/\/127\.0\.0\.1:\d+)/)
      if (match) { clearTimeout(timer); ready(match[1]) }
    })
  })
  const token = await (await fetch(`${base}/api/v1/session`)).json()
  const headers = { 'content-type': 'application/json', [token.header]: token.token, origin: base }
  const apiJson = async (path) => (await fetch(`${base}${path}`)).json()

  stage = 'create the drawing'
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'geometry-edit-browser-create', title: 'Geometry editing' }) })
  assert.equal(create.status, 201)
  const created = (await create.json()).document
  const id = created.id
  const stored = async () => (await apiJson(`/api/v1/documents/${id}`)).document
  /** Sends one transaction at `revision` and returns the document it leaves; the server must accept it. */
  async function transact(revision, commands) {
    const response = await fetch(`${base}/api/v1/documents/${id}/transactions`, { method: 'POST', headers, body: JSON.stringify({ request_id: crypto.randomUUID(), expected_revision: revision, commands }) })
    assert.equal(response.status, 200, await response.clone().text())
    return (await response.json()).document
  }

  stage = 'create the atoms and give three of them 3D coordinates'
  const withAtoms = await transact(created.revision, Object.keys(ATOM_POINT).map((atom) => ({ op: 'add_atom', element: 'C', position: ATOM_POINT[atom] })))
  assert.deepEqual(withAtoms.atoms.map((atom) => atom.id), Object.keys(ATOM_POINT))
  const instance = withAtoms.scene.instances[0].id
  await transact(withAtoms.revision, [{ op: 'set_atom_coordinates_3d', instance, atoms: Object.keys(ATOM_XYZ).map((atom) => ({ atom, xyz: ATOM_XYZ[atom] })) }])

  stage = 'start the web app'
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

  const canvas = page.locator('svg[data-structure-canvas]')
  const inspector = page.getByRole('complementary', { name: 'Selection', exact: true })
  const card = page.getByRole('region', { name: 'Geometry', exact: true })
  const cardButton = (name) => card.getByRole('button', { name, exact: true })
  const heading = (name) => page.getByRole('heading', { name, exact: true })
  const sceneToggle = (target) => page.getByRole('button', { name: `Select scene object ${target}`, exact: true })
  const formFor = (target) => page.getByRole('form', { name: `Geometry ${target}`, exact: true })
  const toolButton = (label) => page.getByRole('group', { name: 'Tool', exact: true }).getByRole('button', { name: label, exact: true })
  const storedObject = async (target) => (await stored()).scene.objects.find((object) => object.id === target)

  async function screenPoint(point) {
    await canvas.scrollIntoViewIfNeeded()
    return canvas.evaluate((svg, point) => { const at = new DOMPoint(point.x, point.y).matrixTransform(svg.getScreenCTM()); return { x: at.x, y: at.y } }, point)
  }
  /** Clicks a page point with the select tool; Shift toggles the target in the selection instead of replacing it. */
  async function clickPoint(point, additive = false) {
    const at = await screenPoint(point)
    if (additive) await page.keyboard.down('Shift')
    await page.mouse.click(at.x, at.y)
    if (additive) await page.keyboard.up('Shift')
  }
  /** The reply to the one transaction that carries exactly `commands`; any other transaction does not match. */
  function transactionReply(commands) {
    return page.waitForResponse((candidate) => candidate.request().method() === 'POST' && candidate.url().endsWith('/transactions') && isDeepStrictEqual(candidate.request().postDataJSON().commands, commands))
  }
  /** Presses `action` and returns the reply to the one transaction it sends, which must carry exactly `commands`. */
  async function pressFor(action, commands) {
    const [reply] = await Promise.all([transactionReply(commands), action.click()])
    return reply
  }
  /** Presses `action`, requires the server to accept the one transaction it sends, and returns the document it leaves. */
  async function sends(action, commands) {
    const reply = await pressFor(action, commands)
    assert.equal(reply.status(), 200, await reply.text())
    return (await reply.json()).document
  }
  /** The scene objects of `after` that `before` does not hold. */
  function addedObjects(before, after) {
    return after.scene.objects.filter((object) => !before.scene.objects.some((old) => old.id === object.id))
  }
  /** Waits until the ink group of `target` paints `count` lines; the assertion reports the count it finds. */
  async function paintedLines(target, count) {
    await page.waitForFunction(({ target, count }) => document.querySelectorAll(`[data-scene-object="${target}"] > line`).length === count, { target, count }, { timeout: 5000 }).catch(() => {})
    assert.equal(await page.locator(`[data-scene-object="${target}"] > line`).count(), count, `${target} paints ${count} lines`)
  }
  /** Waits until the element with `testId` shows `text`; the assertion reports the text it shows. */
  async function showsText(testId, text) {
    await page.waitForFunction(({ testId, text }) => document.querySelector(`[data-testid="${testId}"]`)?.textContent === text, { testId, text }, { timeout: 5000 }).catch(() => {})
    assert.equal(await page.getByTestId(testId).textContent(), text, `${testId} shows the state and value`)
  }
  /** The left and right edges of the canvas view box in pt. */
  async function viewBoxEdges() {
    const [left, , width] = ((await canvas.getAttribute('viewBox')) ?? '').trim().split(/[\s,]+/).map(Number)
    return { left, right: left + width }
  }

  stage = 'open the drawing'
  await page.goto('http://127.0.0.1:5173/')
  await openSavedDocument(page, apiJson, id)
  await canvas.waitFor()
  await toolButton('Select and move').click()

  stage = 'the card follows the selection'
  await clickPoint(ATOM_POINT.a2)
  await clickPoint(ATOM_POINT.a1, true)
  await heading('2 selected').waitFor()
  await card.waitFor()
  for (const { label, enabled } of TWO_ATOMS_ENABLED) {
    assert.equal(await cardButton(label).isEnabled(), enabled, `${label} with two atoms selected`)
  }
  assert.deepEqual(await page.getByRole('list', { name: 'Unavailable geometry actions', exact: true }).getByRole('listitem').allTextContents(), [
    'Add plane: Needs 3 to 64 points.',
    'Add normal: Needs one point and one plane.',
  ])
  assert.match(await card.textContent(), /Bases follow the selection order\./)

  stage = 'add a centroid in selection order'
  const beforeCentroid = await stored()
  const withCentroid = await sends(cardButton('Add centroid'), [{ op: 'add_geometry', geometry: 'centroid', basis: [{ instance, atom: 'a2' }, { instance, atom: 'a1' }] }])
  assert.equal(writes.at(-1).expected_revision, beforeCentroid.revision, 'the transaction names the revision the press was planned from')
  const addedCentroid = addedObjects(beforeCentroid, withCentroid)
  assert.equal(addedCentroid.length, 1, 'one centroid is added')
  const [centroid] = addedCentroid
  assert.deepEqual(centroid, { id: centroid.id, kind: 'geometry', parent: null, geometry: 'centroid', basis: [{ instance, atom: 'a2' }, { instance, atom: 'a1' }], value: null, color: null })
  await heading('2 selected').waitFor()

  stage = 'click the centroid mark to select it'
  await paintedLines(centroid.id, 3)
  const markAt = await screenPoint(CENTROID_MARK_POINT)
  const hit = await page.evaluate(({ x, y }) => document.elementFromPoint(x, y)?.closest('[data-geometry-hit]')?.getAttribute('data-geometry-hit') ?? null, markAt)
  assert.equal(hit, centroid.id, 'the centroid mark is the canvas target at (120, 97)')
  await page.mouse.click(markAt.x, markAt.y)
  await heading(`Geometry ${centroid.id}`).waitFor()
  assert.equal(await page.locator(`[data-geometry-hit="${centroid.id}"] line.stroke-primary\\/40`).count(), 3, 'the selected centroid has a 3-stroke underlay')
  assert.equal(await page.locator(`[data-scene-object="${centroid.id}"]`).getAttribute('pointer-events'), 'none', 'the ink group has no pointer target')
  assert.deepEqual(await page.locator(`[data-scene-object="${centroid.id}"] > line`).evaluateAll((lines) => lines.map((line) => line.getAttribute('pointer-events'))), ['none', 'none', 'none'], 'each ink stroke has no pointer target')

  stage = 'the inspector shows the kind, bases and live values'
  const form = formFor(centroid.id)
  await form.waitFor()
  await form.getByText('Kind: Centroid.', { exact: true }).waitFor()
  await form.getByText(`Bases: a2 in ${instance}, a1 in ${instance}.`, { exact: true }).waitFor()
  // The 2D centroid is the mean of (140, 100) and (100, 100); the 3D one is the mean of (1.5, 0, 0) and the origin.
  await showsText('geometry-d2', 'OK: (120.00, 100.00) pt')
  await showsText('geometry-d3', 'OK: (0.75, 0.00, 0.00) angstrom')
  assert.equal(await form.getByRole('textbox', { name: 'Distance', exact: true }).count(), 0, 'a centroid takes no distance')
  assert.equal(await form.getByRole('textbox', { name: 'Fraction', exact: true }).count(), 0, 'a centroid takes no fraction')

  stage = 'the scene list names the object by its kind'
  assert.equal(await sceneToggle(centroid.id).textContent(), `Centroid ${centroid.id}`)

  stage = 'Apply sends only the changed colour'
  const apply = form.getByRole('button', { name: 'Apply', exact: true })
  const colour = form.getByRole('textbox', { name: 'Color', exact: true })
  assert.equal(await apply.isDisabled(), true, 'Apply is disabled while nothing has changed')
  const writesBeforeInvalid = writes.length
  await colour.fill('#ff0000')
  assert.equal(await colour.getAttribute('aria-invalid'), 'true', 'a lowercase colour is invalid')
  assert.equal(await form.getByRole('alert').textContent(), 'Enter #RRGGBB with uppercase hex digits, or leave the colour blank.')
  assert.equal(await apply.isDisabled(), true, 'an invalid colour cannot be applied')
  await colour.press('Enter')
  await colour.fill('#FF0000')
  assert.equal(await colour.getAttribute('aria-invalid'), 'false', 'an uppercase colour is valid')
  const recoloured = await sends(apply, [{ op: 'update_geometry', object: centroid.id, color: '#FF0000' }])
  assert.equal(writes.length, writesBeforeInvalid + 1, 'the invalid colour sent no transaction')
  assert.deepEqual(recoloured.scene.objects.find((object) => object.id === centroid.id), { ...centroid, color: '#FF0000' }, 'only the colour changed')
  assert.deepEqual(await storedObject(centroid.id), { ...centroid, color: '#FF0000' }, 'the stored object keeps its basis and value')
  await page.waitForFunction((target) => [...document.querySelectorAll(`[data-scene-object="${target}"] > line`)].every((line) => line.getAttribute('stroke') === '#FF0000'), centroid.id, { timeout: 5000 }).catch(() => {})
  assert.deepEqual(await page.locator(`[data-scene-object="${centroid.id}"] > line`).evaluateAll((lines) => lines.map((line) => line.getAttribute('stroke'))), ['#FF0000', '#FF0000', '#FF0000'], 'the canvas paints the new colour')

  stage = 'Shift toggles the mark in the selection'
  await clickPoint(CENTROID_MARK_POINT, true)
  await heading('Selection').waitFor()
  await clickPoint(CENTROID_MARK_POINT)
  await heading(`Geometry ${centroid.id}`).waitFor()

  stage = 'Delete uses the existing delete path'
  await sends(inspector.getByRole('button', { name: 'Delete', exact: true }), [{ op: 'delete_objects', objects: [centroid.id], mode: 'subtree' }])
  await sceneToggle(centroid.id).waitFor({ state: 'detached', timeout: 5000 }).catch(() => {})
  assert.equal(await sceneToggle(centroid.id).count(), 0, 'the deleted object leaves the scene list')
  assert.equal(await storedObject(centroid.id), undefined, 'the deleted object leaves the document')

  stage = 'add a point at fraction'
  await clickPoint(ATOM_POINT.a1)
  await clickPoint(ATOM_POINT.a2, true)
  await card.getByRole('textbox', { name: 'Fraction', exact: true }).fill('20')
  const beforeFraction = await stored()
  const withFraction = await sends(cardButton('Add point at fraction'), [{ op: 'add_geometry', geometry: 'point_at_fraction', basis: ['a1', 'a2'].map((atom) => ({ instance, atom })), value: 20 }])
  const addedFraction = addedObjects(beforeFraction, withFraction)
  assert.equal(addedFraction.length, 1, 'one point at fraction is added')
  const [fraction] = addedFraction
  await paintedLines(fraction.id, 3)

  // The plane is added only after the centroid mark is clicked: its outline lies 9 pt from that mark, and at the opening zoom both
  // hit bands reach the point, so the plane (painted later) would win the click.
  stage = 'add a plane over three atoms'
  // The selection still holds a1 and a2 in selection order, so Shift-clicking a3 completes the three points. A plain click on
  // a selected atom keeps the selection, so this step does not start over from a1.
  await heading('2 selected').waitFor()
  await clickPoint(ATOM_POINT.a3, true)
  await heading('3 selected').waitFor()
  assert.equal(await cardButton('Add plane').isEnabled(), true, 'a plane takes three selected atoms')
  const planeBasis = ['a1', 'a2', 'a3'].map((atom) => ({ instance, atom }))
  const beforePlane = await stored()
  const withPlane = await sends(cardButton('Add plane'), [{ op: 'add_geometry', geometry: 'plane', basis: planeBasis }])
  const addedPlane = addedObjects(beforePlane, withPlane)
  assert.equal(addedPlane.length, 1, 'one plane is added')
  const [plane] = addedPlane
  assert.deepEqual(plane, { id: plane.id, kind: 'geometry', parent: null, geometry: 'plane', basis: planeBasis, value: null, color: null })
  await page.locator(`[data-scene-object="${plane.id}"] > polygon`).waitFor()

  stage = 'the form shows the state labels of a plane'
  // The middle of the plane's top edge, (121.5, 106) in pt: the only geometry mark within reach of that point.
  await clickPoint({ x: 121.5, y: 106 })
  const planeForm = formFor(plane.id)
  await planeForm.waitFor()
  await planeForm.getByText('Kind: Plane.', { exact: true }).waitFor()
  await planeForm.getByText(`Bases: a1 in ${instance}, a2 in ${instance}, a3 in ${instance}.`, { exact: true }).waitFor()
  // A plane has no 2D value. Its 3D centroid is the mean of (0, 0, 0), (1.5, 0, 0) and (0, 1.5, 0), and its normal follows
  // (a2 - a1) x (a3 - a1) = (0, 0, 2.25), so it is the unit z axis.
  await showsText('geometry-d2', 'Not applicable')
  await showsText('geometry-d3', 'OK: origin (0.50, 0.50, 0.00) angstrom, normal (0.00, 0.00, 1.00)')

  stage = 'a plane over atoms without 3D coordinates is refused'
  await clickPoint(ATOM_POINT.a4)
  await clickPoint(ATOM_POINT.a5, true)
  await clickPoint(ATOM_POINT.a6, true)
  const beforeRefusal = await stored()
  const refusal = await pressFor(cardButton('Add plane'), [{ op: 'add_geometry', geometry: 'plane', basis: ['a4', 'a5', 'a6'].map((atom) => ({ instance, atom })) }])
  // docs/CONTRACT.md's status table maps invalid_command to 422.
  assert.equal(refusal.status(), 422, 'the service refuses the plane as invalid_command')
  const problem = await refusal.json()
  assert.equal(problem.code, 'invalid_command')
  assert.equal(problem.reason, 'geometry_needs_3d')
  const alert = page.getByRole('alert').filter({ hasText: 'Edit rejected' })
  await alert.waitFor()
  assert.ok((await alert.textContent()).includes(problem.message), 'the alert shows the service message')
  assert.equal(await page.getByTestId('state-reason').textContent(), 'Reason: geometry_needs_3d')
  const afterRefusal = await stored()
  assert.equal(afterRefusal.revision, beforeRefusal.revision, 'the refused plane leaves the revision')
  assert.deepEqual(afterRefusal.scene.objects, beforeRefusal.scene.objects, 'the refused plane leaves the scene')

  stage = 'the fit box includes the geometry marks'
  await page.getByRole('button', { name: 'Fit drawing', exact: true }).click()
  const left = FRACTION_POINT.x - ASTERISK_REACH_PT
  const right = FRACTION_POINT.x + ASTERISK_REACH_PT
  await page.waitForFunction(({ left, right }) => {
    const [x, , width] = (document.querySelector('svg[data-structure-canvas]')?.getAttribute('viewBox') ?? '').trim().split(/[\s,]+/).map(Number)
    return x <= left && x + width >= right
  }, { left, right }, { timeout: 5000 }).catch(() => {})
  const edges = await viewBoxEdges()
  assert.ok(edges.left <= left && edges.right >= right, `the view box ${edges.left} to ${edges.right} holds the asterisk from ${left} to ${right}`)

  assert.deepEqual(errors, [])
  passed = true
  console.log('Geometry editing in the browser: the card adds geometry in selection order, a mark selects its object, the inspector shows live values and states, Apply sends only the colour, Delete uses the existing path, a refused plane leaves the drawing unchanged, and the fit box holds the marks.')
} finally {
  await browser?.close()
  await server?.close()
  if (apiServer?.pid && apiServer.exitCode === null && apiServer.signalCode === null) { const exited = once(apiServer, 'exit'); apiServer.kill('SIGTERM'); const force = setTimeout(() => apiServer.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Geometry editing browser check failed at ${stage}; artifacts: ${work}\n${log}`)
}
