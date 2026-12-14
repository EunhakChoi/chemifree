// Measurement editing in the browser (P37 S3c): the Measurement card adds a distance, an angle and a dihedral from the selection in
// selection order and shows what the service refuses; the inspector shows one measurement's kind, bases and live 2D and 3D values
// and states, and Apply sends only the changed label offset or colour; a measurement's connector and label select it (Shift toggles
// it) and show an underlay when selected, its ink group is not a target, the scene list names it, a drag never moves it, Fit drawing
// holds its connector and label, and Delete removes it through the existing path while the delete of a basis atom is refused. The
// stored document and the service's replies are the reference for every expected value.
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

/** The atoms in pt. a1 to a4 get 3D coordinates below; a5 keeps none, so a dihedral over it is refused by the service. */
const ATOM_POINT = {
  a1: { x: 100, y: 100 },
  a2: { x: 130, y: 100 },
  a3: { x: 130, y: 130 },
  a4: { x: 160, y: 130 },
  a5: { x: 300, y: 100 },
}

/** The stored 3D coordinates of a1 to a4 in angstrom: right angles at a2 and a3, so the dihedral of a1 to a4 is 90 degrees. */
const ATOM_XYZ = {
  a1: { x: 0, y: 0, z: 0 },
  a2: { x: 1.5, y: 0, z: 0 },
  a3: { x: 1.5, y: 1.5, z: 0 },
  a4: { x: 1.5, y: 1.5, z: 1.5 },
}

/**
 * The three measurements in creation order: the card button that adds each, its basis atoms, and the text its form shows. A 2D
 * distance of 30 pt at the default bond length of 30 pt is 1.523 angstrom, which the form shows as 1.52 angstrom.
 */
const MEASUREMENTS = [
  { kind: 'distance', label: 'Distance', button: 'Add distance', atoms: ['a1', 'a2'], d3: '1.50 Å', d2: '1.52 Å' },
  { kind: 'angle', label: 'Angle', button: 'Add angle', atoms: ['a1', 'a2', 'a3'], d3: '90.0°', d2: '90.0°' },
  { kind: 'dihedral', label: 'Dihedral', button: 'Add dihedral', atoms: ['a1', 'a2', 'a3', 'a4'], d3: '90.0°', d2: 'Not applicable' },
]

/** The reason the card gives for each kind that the selection does not fit, as its list writes it. */
const REASON = {
  distance: 'Needs 2 points, or a point and a line or plane.',
  angle: 'Needs 3 points (the second is the vertex), or 2 lines or planes.',
  dihedral: 'Needs exactly 4 points.',
}

/** The connector points of each measurement in pt: its basis points in order, with one segment between each two of them. */
const CONNECTOR_POINTS = {
  distance: [[100, 100], [130, 100]],
  angle: [[100, 100], [130, 100], [130, 130]],
  dihedral: [[100, 100], [130, 100], [130, 130], [160, 130]],
}

/** The midpoint of the distance's connector, where its label sits until the form moves the label up. */
const DISTANCE_MIDPOINT = { x: 115, y: 100 }
/** The distance's label anchor after its label offset dy is -20 pt; no other measurement covers this point. */
const DISTANCE_LABEL = { x: 115, y: 80 }
/** A point of the dihedral's connector between a3 and a4 that no other measurement covers, outside its label box. */
const DIHEDRAL_SEGMENT = { x: 145, y: 130 }

const work = mkdtempSync(join(tmpdir(), 'chemifree-measurement-edit-'))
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'measurement-edit-browser-create', title: 'Measurement editing' }) })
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

  stage = 'create the atoms and give four of them 3D coordinates'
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
  const card = page.getByRole('region', { name: 'Measurement', exact: true })
  const cardButton = (name) => card.getByRole('button', { name, exact: true })
  const heading = (name) => page.getByRole('heading', { name, exact: true })
  const sceneToggle = (target) => page.getByRole('button', { name: `Select scene object ${target}`, exact: true })
  const formFor = (target) => page.getByRole('form', { name: `Measurement ${target}`, exact: true })
  const toolButton = (label) => page.getByRole('group', { name: 'Tool', exact: true }).getByRole('button', { name: label, exact: true })
  const isTransaction = (candidate) => candidate.request().method() === 'POST' && candidate.url().endsWith('/transactions')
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
  /** The measurement whose canvas target lies under a page point, and whether that target is its label box. */
  async function hitTarget(point) {
    const at = await screenPoint(point)
    return page.evaluate(({ x, y }) => {
      const element = document.elementFromPoint(x, y)
      return { id: element?.closest('[data-measurement-hit]')?.getAttribute('data-measurement-hit') ?? null, label: element?.hasAttribute('data-measurement-label-hit') ?? false }
    }, at)
  }
  /** The reply to the one transaction that carries exactly `commands`; any other transaction does not match. */
  function transactionReply(commands) {
    return page.waitForResponse((candidate) => isTransaction(candidate) && isDeepStrictEqual(candidate.request().postDataJSON().commands, commands))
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
  /** The one measurement that `after` adds to `before`: the basis as the press named it, the default label offset and no colour. */
  function expectAddedMeasurement(before, after, measurement, atoms) {
    const added = addedObjects(before, after)
    assert.equal(added.length, 1, `one ${measurement} is added`)
    const [object] = added
    assert.deepEqual(object, { id: object.id, kind: 'measurement', parent: null, measurement, basis: atoms.map((atom) => ({ instance, atom })), label_offset: { dx: 0, dy: 0 }, color: null })
    return object
  }
  /** Waits until the element with `testId` shows `text`; the assertion reports the text it shows. */
  async function showsText(testId, text) {
    // The wait only spares a slow repaint; the assertion below decides.
    await page.waitForFunction(({ testId, text }) => document.querySelector(`[data-testid="${testId}"]`)?.textContent === text, { testId, text }, { timeout: 5000 }).catch(() => {})
    assert.equal(await page.getByTestId(testId).textContent(), text, `${testId} shows ${text}`)
  }
  /** The points of one measurement's connector as the canvas draws them, in pt. */
  function connectorPoints(id) {
    return page.evaluate((target) => (document.querySelector(`[data-measurement-connector="${target}"]`)?.getAttribute('points') ?? '').trim().split(/\s+/).map((pair) => pair.split(',').map(Number)), id)
  }
  /** The primary underlay strokes of one measurement's canvas target: its connector and its label box, while it is selected. */
  function underlayCount(id) {
    return page.locator(`[data-measurement-hit="${id}"] .stroke-primary\\/40`).count()
  }
  /** The card's buttons against the kinds the selection fits, and the list of the others with their reasons. */
  async function expectCard(enabled, unavailable) {
    for (const { kind, button } of MEASUREMENTS) {
      assert.equal(await cardButton(button).isEnabled(), enabled[kind], `${button} is ${enabled[kind] ? 'enabled' : 'disabled'} for this selection`)
    }
    assert.deepEqual(await page.getByRole('list', { name: 'Unavailable measurement actions', exact: true }).getByRole('listitem').allTextContents(), unavailable)
  }
  /** The alert names the service message and the state line names the reason of a refused edit. */
  async function expectShownRefusal(problem) {
    const alert = page.getByRole('alert').filter({ hasText: 'Edit rejected' })
    await alert.waitFor()
    assert.ok((await alert.textContent()).includes(problem.message), 'the alert shows the service message')
    assert.equal(await page.getByTestId('state-reason').textContent(), `Reason: ${problem.reason}`, 'the state line names the reason')
  }
  /** Clears the selection with a click on the bottom-left corner of the view box, where no object is drawn. */
  async function clearSelection() {
    await clickPoint(await page.evaluate(() => {
      const [x, y, , height] = (document.querySelector('svg[data-structure-canvas]')?.getAttribute('viewBox') ?? '').trim().split(/[\s,]+/).map(Number)
      return { x: x + 6, y: y + height - 6 }
    }))
    await heading('Selection').waitFor()
  }
  /** Selects one scene object alone: a click on blank canvas clears the selection, then its scene list toggle selects it. */
  async function selectOnly(target) {
    await clearSelection()
    await sceneToggle(target).click()
  }
  /** The connector points and label boxes of `ids` that the view box does not contain; empty once it holds them all. */
  function unfittedGeometry(ids) {
    const [x, y, width, height] = (document.querySelector('svg[data-structure-canvas]')?.getAttribute('viewBox') ?? '').trim().split(/[\s,]+/).map(Number)
    const inside = (px, py) => px >= x && px <= x + width && py >= y && py <= y + height
    const gaps = []
    for (const id of ids) {
      for (const pair of (document.querySelector(`[data-measurement-connector="${id}"]`)?.getAttribute('points') ?? '').trim().split(/\s+/)) {
        const [px, py] = pair.split(',').map(Number)
        if (!inside(px, py)) gaps.push(`${id} connector point ${pair}`)
      }
      const label = document.querySelector(`[data-measurement-label-hit="${id}"]`)
      const left = Number(label?.getAttribute('x'))
      const top = Number(label?.getAttribute('y'))
      if (!inside(left, top) || !inside(left + Number(label?.getAttribute('width')), top + Number(label?.getAttribute('height')))) gaps.push(`${id} label box`)
    }
    return gaps
  }

  stage = 'open the drawing'
  await page.goto('http://127.0.0.1:5173/')
  await openSavedDocument(page, apiJson, id)
  await canvas.waitFor()
  await toolButton('Select and move').click()

  stage = 'the card follows the selection'
  await clickPoint(ATOM_POINT.a1)
  await clickPoint(ATOM_POINT.a2, true)
  await heading('2 selected').waitFor()
  await card.waitFor()
  await expectCard({ distance: true, angle: false, dihedral: false }, [`Add angle: ${REASON.angle}`, `Add dihedral: ${REASON.dihedral}`])
  assert.match(await card.textContent(), /Bases follow the selection order;/)

  stage = 'add a distance in selection order'
  const beforeDistance = await stored()
  const withDistance = await sends(cardButton('Add distance'), [{ op: 'add_measurement', measurement: 'distance', basis: ['a1', 'a2'].map((atom) => ({ instance, atom })) }])
  assert.equal(writes.at(-1).expected_revision, beforeDistance.revision, 'the transaction names the revision the press was planned from')
  const distance = expectAddedMeasurement(beforeDistance, withDistance, 'distance', ['a1', 'a2'])
  await heading('2 selected').waitFor()

  // The distance is the only measurement over a1 and a2 until the angle is added, so these checks use the point where it alone lies.
  stage = 'the distance connector is a canvas target, and Shift toggles it with its underlay'
  assert.deepEqual(await connectorPoints(distance.id), CONNECTOR_POINTS.distance, 'the distance connector joins a1 and a2')
  assert.equal((await hitTarget(DISTANCE_MIDPOINT)).id, distance.id, 'the distance is the canvas target at its midpoint')
  await clickPoint(DISTANCE_MIDPOINT, true)
  await heading('3 selected').waitFor()
  assert.equal(await underlayCount(distance.id), 2, 'a selected measurement has an underlay for its connector and its label box')
  await clickPoint(DISTANCE_MIDPOINT, true)
  await heading('2 selected').waitFor()
  assert.equal(await underlayCount(distance.id), 0, 'a deselected measurement has no underlay')

  stage = 'add an angle with the second atom as the vertex'
  await clickPoint(ATOM_POINT.a3, true)
  await heading('3 selected').waitFor()
  await expectCard({ distance: false, angle: true, dihedral: false }, [`Add distance: ${REASON.distance}`, `Add dihedral: ${REASON.dihedral}`])
  const beforeAngle = await stored()
  const withAngle = await sends(cardButton('Add angle'), [{ op: 'add_measurement', measurement: 'angle', basis: ['a1', 'a2', 'a3'].map((atom) => ({ instance, atom })) }])
  const angle = expectAddedMeasurement(beforeAngle, withAngle, 'angle', ['a1', 'a2', 'a3'])
  await heading('3 selected').waitFor()

  stage = 'a dihedral over an atom without 3D coordinates is refused and leaves the drawing unchanged'
  await clickPoint(ATOM_POINT.a5, true)
  await heading('4 selected').waitFor()
  await expectCard({ distance: false, angle: false, dihedral: true }, [`Add distance: ${REASON.distance}`, `Add angle: ${REASON.angle}`])
  const beforeRefusal = await stored()
  const refusal = await pressFor(cardButton('Add dihedral'), [{ op: 'add_measurement', measurement: 'dihedral', basis: ['a1', 'a2', 'a3', 'a5'].map((atom) => ({ instance, atom })) }])
  // docs/CONTRACT.md's status table maps invalid_command to 422.
  assert.equal(refusal.status(), 422, 'the service refuses the dihedral as invalid_command')
  const problem = await refusal.json()
  assert.equal(problem.code, 'invalid_command')
  assert.equal(problem.reason, 'geometry_needs_3d')
  await expectShownRefusal(problem)
  const afterRefusal = await stored()
  assert.equal(afterRefusal.revision, beforeRefusal.revision, 'the refused dihedral leaves the revision')
  assert.deepEqual(afterRefusal.scene.objects, beforeRefusal.scene.objects, 'the refused dihedral leaves the scene')
  await heading('4 selected').waitFor()

  stage = 'add a dihedral from four atoms in selection order'
  await clickPoint(ATOM_POINT.a5, true)
  await heading('3 selected').waitFor()
  await clickPoint(ATOM_POINT.a4, true)
  await heading('4 selected').waitFor()
  await expectCard({ distance: false, angle: false, dihedral: true }, [`Add distance: ${REASON.distance}`, `Add angle: ${REASON.angle}`])
  const beforeDihedral = await stored()
  const withDihedral = await sends(cardButton('Add dihedral'), [{ op: 'add_measurement', measurement: 'dihedral', basis: ['a1', 'a2', 'a3', 'a4'].map((atom) => ({ instance, atom })) }])
  const dihedral = expectAddedMeasurement(beforeDihedral, withDihedral, 'dihedral', ['a1', 'a2', 'a3', 'a4'])
  await heading('4 selected').waitFor()
  const objects = { distance, angle, dihedral }

  stage = 'deleting a basis atom is refused as reference_in_use and shown'
  const beforeAtomDelete = await stored()
  const atomDelete = page.waitForResponse(isTransaction)
  await inspector.getByRole('button', { name: 'Delete', exact: true }).click()
  const atomRefusal = await atomDelete
  assert.equal(atomRefusal.status(), 422, 'the service refuses the atom delete')
  const atomProblem = await atomRefusal.json()
  assert.equal(atomProblem.code, 'invalid_command')
  assert.equal(atomProblem.reason, 'reference_in_use')
  await expectShownRefusal(atomProblem)
  const afterAtomDelete = await stored()
  assert.equal(afterAtomDelete.revision, beforeAtomDelete.revision, 'the refused atom delete leaves the revision')
  assert.deepEqual(afterAtomDelete.atoms, beforeAtomDelete.atoms, 'the refused atom delete leaves the atoms')
  assert.deepEqual(afterAtomDelete.scene, beforeAtomDelete.scene, 'the refused atom delete leaves the scene')

  stage = 'the scene list names each measurement by its kind, and each connector joins its basis points'
  for (const measurement of MEASUREMENTS) {
    const object = objects[measurement.kind]
    assert.equal(await sceneToggle(object.id).textContent(), `${measurement.label} ${object.id}`, `the scene list names the ${measurement.kind}`)
    assert.deepEqual(await connectorPoints(object.id), CONNECTOR_POINTS[measurement.kind], `the ${measurement.kind} connector joins its basis points`)
  }

  stage = 'the inspector shows the kind, bases and live values of each measurement alone'
  for (const measurement of MEASUREMENTS) {
    const object = objects[measurement.kind]
    await selectOnly(object.id)
    await heading(`Measurement ${object.id}`).waitFor()
    assert.equal(await card.count(), 0, 'the Measurement card is hidden for a measurement-only selection')
    const shown = formFor(object.id)
    await shown.waitFor()
    await shown.getByText(`Kind: ${measurement.label}.`, { exact: true }).waitFor()
    await shown.getByText(`Bases: ${measurement.atoms.map((atom) => `${atom} in ${instance}`).join(', ')}.`, { exact: true }).waitFor()
    await showsText('measurement-d3', measurement.d3)
    await showsText('measurement-d2', measurement.d2)
    assert.equal(await shown.getByRole('button', { name: 'Apply', exact: true }).isDisabled(), true, 'Apply is disabled while nothing has changed')
  }

  stage = 'the label offset and colour are edited through Apply, and invalid edits send nothing'
  await selectOnly(distance.id)
  const form = formFor(distance.id)
  const apply = form.getByRole('button', { name: 'Apply', exact: true })
  const offsetX = form.getByRole('textbox', { name: 'Label offset dx', exact: true })
  const offsetY = form.getByRole('textbox', { name: 'Label offset dy', exact: true })
  const colour = form.getByRole('textbox', { name: 'Color', exact: true })
  await offsetY.fill('-20')
  await sends(apply, [{ op: 'update_measurement', object: distance.id, label_offset: { dx: 0, dy: -20 } }])
  assert.deepEqual(await storedObject(distance.id), { ...distance, label_offset: { dx: 0, dy: -20 } }, 'only the label offset changed')
  await colour.fill('#1F77B4')
  await sends(apply, [{ op: 'update_measurement', object: distance.id, color: '#1F77B4' }])
  assert.deepEqual(await storedObject(distance.id), { ...distance, label_offset: { dx: 0, dy: -20 }, color: '#1F77B4' }, 'only the colour changed')
  const writesBeforeInvalid = writes.length
  await colour.fill('#1f77b4')
  assert.equal(await colour.getAttribute('aria-invalid'), 'true', 'a lowercase colour is invalid')
  assert.equal(await form.getByRole('alert').textContent(), 'Enter #RRGGBB with uppercase hex digits, or leave the colour blank.')
  assert.equal(await apply.isDisabled(), true, 'an invalid colour cannot be applied')
  await colour.fill('#1F77B4')
  assert.equal(await colour.getAttribute('aria-invalid'), 'false', 'the stored colour is valid')
  assert.equal(await apply.isDisabled(), true, 'an unchanged colour has nothing to apply')
  await offsetX.fill('1000.5')
  assert.equal(await offsetX.getAttribute('aria-invalid'), 'true', 'an offset above 1000 pt is invalid')
  assert.equal(await form.getByRole('alert').textContent(), 'Enter an offset from -1000 to 1000 pt.')
  assert.equal(await apply.isDisabled(), true, 'an out-of-range offset cannot be applied')
  await offsetX.fill('')
  assert.equal(await offsetX.getAttribute('aria-invalid'), 'true', 'a blank offset is invalid, not 0')
  assert.equal(await apply.isDisabled(), true, 'a blank offset cannot be applied')
  assert.equal(writes.length, writesBeforeInvalid, 'the invalid edits sent no transaction')

  stage = 'the label of the distance selects it, Shift toggles it, and the ink group is not a target'
  assert.deepEqual(await hitTarget(DISTANCE_LABEL), { id: distance.id, label: true }, 'the label box is the canvas target at the moved label anchor')
  await clearSelection()
  await clickPoint(DISTANCE_LABEL)
  await heading(`Measurement ${distance.id}`).waitFor()
  assert.equal(await underlayCount(distance.id), 2, 'the selected distance has an underlay for its connector and its label box')
  assert.equal(await page.locator(`[data-scene-object="${distance.id}"]`).evaluate((group) => getComputedStyle(group).pointerEvents), 'none', 'the ink group has no pointer target')
  await clickPoint(DISTANCE_LABEL, true)
  await heading('Selection').waitFor()

  stage = 'the connector of the dihedral selects it'
  assert.deepEqual(await hitTarget(DIHEDRAL_SEGMENT), { id: dihedral.id, label: false }, 'the dihedral connector is the canvas target between a3 and a4')
  await clickPoint(DIHEDRAL_SEGMENT)
  await heading(`Measurement ${dihedral.id}`).waitFor()

  stage = 'a drag moves the atoms of the selection and never the measurement'
  await clickPoint(DISTANCE_LABEL)
  await heading(`Measurement ${distance.id}`).waitFor()
  await clickPoint(ATOM_POINT.a5, true)
  await heading('2 selected').waitFor()
  const beforeDrag = await stored()
  const writesBeforeDrag = writes.length
  const dragged = page.waitForResponse(isTransaction)
  const from = await screenPoint(ATOM_POINT.a5)
  const to = await screenPoint({ x: ATOM_POINT.a5.x + 10, y: ATOM_POINT.a5.y })
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(to.x, to.y, { steps: 8 })
  await page.mouse.up()
  assert.equal((await dragged).status(), 200, 'the drag is accepted')
  const moves = writes.slice(writesBeforeDrag)
  assert.equal(moves.length, 1, 'one transaction is sent for the drag')
  assert.deepEqual(moves[0].commands.map((command) => command.op), ['move_selection'], 'the drag sends one move_selection')
  assert.ok(Math.abs(moves[0].commands[0].delta.x - 10) < 1e-6 && Math.abs(moves[0].commands[0].delta.y) < 1e-6, `the move is 10 pt along x, not ${JSON.stringify(moves[0].commands[0].delta)}`)
  const afterDrag = await stored()
  assert.deepEqual(await storedObject(distance.id), beforeDrag.scene.objects.find((object) => object.id === distance.id), 'the drag leaves the measurement record unchanged')
  const movedAtom = afterDrag.scene.instances[0].positions.find((position) => position.atom === 'a5')
  assert.ok(Math.abs(movedAtom.x - 310) < 1e-6 && Math.abs(movedAtom.y - 100) < 1e-6, `a5 moves by 10 pt to (310, 100), not ${movedAtom.x}, ${movedAtom.y}`)

  stage = 'the label moves far enough that Fit drawing must include it'
  await selectOnly(distance.id)
  await offsetY.fill('-160')
  await sends(apply, [{ op: 'update_measurement', object: distance.id, label_offset: { dx: 0, dy: -160 } }])

  stage = 'Fit drawing holds the connector and label of every measurement'
  await page.getByRole('button', { name: 'Fit drawing', exact: true }).click()
  // The wait only spares a slow repaint; the assertion below decides.
  await page.waitForFunction((target) => {
    const [x, y] = (document.querySelector('svg[data-structure-canvas]')?.getAttribute('viewBox') ?? '').trim().split(/[\s,]+/).map(Number)
    const label = document.querySelector(`[data-measurement-label-hit="${target}"]`)
    return label !== null && Number(label.getAttribute('x')) >= x && Number(label.getAttribute('y')) >= y
  }, distance.id, { timeout: 5000 }).catch(() => {})
  assert.deepEqual(await page.evaluate(unfittedGeometry, [distance.id, angle.id, dihedral.id]), [], 'the view box holds every connector point and label box')

  stage = 'Delete removes the measurement through the existing delete path'
  await selectOnly(distance.id)
  await sends(inspector.getByRole('button', { name: 'Delete', exact: true }), [{ op: 'delete_objects', objects: [distance.id], mode: 'subtree' }])
  // The wait only spares a slow repaint; the assertions below decide.
  await sceneToggle(distance.id).waitFor({ state: 'detached', timeout: 5000 }).catch(() => {})
  assert.equal(await sceneToggle(distance.id).count(), 0, 'the deleted measurement leaves the scene list')
  assert.equal(await storedObject(distance.id), undefined, 'the deleted measurement leaves the document')
  assert.deepEqual(await storedObject(angle.id), angle, 'the angle is left as it was')
  assert.deepEqual(await storedObject(dihedral.id), dihedral, 'the dihedral is left as it was')

  assert.deepEqual(errors, [])
  passed = true
  console.log('Measurement editing in the browser: the card adds a distance, an angle and a dihedral in selection order and shows the service refusals, the inspector shows the kind, bases and live values and sends only the changed label offset or colour, the connector and label select the measurement, a drag never moves it, Fit drawing holds it, and Delete removes it while a basis atom delete is refused.')
} finally {
  await browser?.close()
  await server?.close()
  if (apiServer?.pid && apiServer.exitCode === null && apiServer.signalCode === null) { const exited = once(apiServer, 'exit'); apiServer.kill('SIGTERM'); const force = setTimeout(() => apiServer.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Measurement editing browser check failed at ${stage}; artifacts: ${work}\n${log}`)
}
