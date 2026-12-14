// Place orbital card in the browser (P37 S4b): the Inspector card places one orbital from the selection in its order, the first
// item as the position and an optional second as the direction, with the kind, fill and offset that the card shows. A disabled
// Place lists its reason. One press sends exactly one transaction, planned from the revision on screen and carrying the planned
// place_orbital. The new orbital is an ordinary record at the angle of the placement rule, with the service defaults, and it is
// not selected. The card's kind starts from the Orbital tool's choice. The stored document is the reference for every value.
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
import { openSavedDocument } from './lib/open-document-smoke.mjs'

/**
 * The atoms in pt. a1 is the position and a2 the direction of the first placement: a2 lies 60 pt right and 60 pt down of a1. a3
 * completes the plane, so that a selection of three items is a selection the card refuses. The atoms are 60 pt apart so that
 * no atom lies within reach of the plane's pointer targets, which are drawn at the centroid of the three.
 */
const ATOM_POINT = {
  a1: { x: 100, y: 100 },
  a2: { x: 160, y: 160 },
  a3: { x: 100, y: 160 },
}

/** The 3D coordinates of a1 to a3 in angstrom, stored as the geometry fixture stores them before it adds a plane. */
const ATOM_XYZ = {
  a1: { x: 0, y: 0, z: 0 },
  a2: { x: 1.5, y: 1.5, z: 0 },
  a3: { x: 0, y: 1.5, z: 0 },
}

/** The Kind select's labels in contract order (P36 S4b). */
const KIND_LABELS = ['s orbital', 'Oval', 'Lobe', 'p orbital', 'Hybrid plus', 'Hybrid minus', 'dz2 plus', 'dz2 minus', 'dxy orbital']

/** The reasons the card lists for the two refused selections, as its list writes them. */
const PLANE_REASON = 'Place: A plane cannot place an orbital.'
const THREE_ITEMS_REASON = 'Place: Select one or two items: the position, then an optional direction.'

/** The tolerance of a stored angle, in degrees. */
const TOLERANCE_DEG = 1e-9

/**
 * The angle that the placement rule stores for an orbital at `from` with its direction toward `to` and `offset` degrees: clockwise
 * from up, with y growing downwards, normalised to [0, 360) (CONTRACT.md "Orbital placement (P37 S4a)").
 */
function placedAngle(from, to, offset) {
  const degrees = (Math.atan2(to.x - from.x, -(to.y - from.y)) * 180) / Math.PI
  return (((degrees + offset) % 360) + 360) % 360
}

/** Whether a stored angle is within TOLERANCE_DEG of the expected one. */
function nearAngle(actual, expected) {
  return Math.abs(actual - expected) <= TOLERANCE_DEG
}

/** The stored 2D position of one atom of the placement, in pt. */
function storedPoint(document, atom) {
  const position = document.scene.instances[0].positions.find((item) => item.atom === atom)
  assert.ok(position, `${atom} has a stored position`)
  return { x: position.x, y: position.y }
}

/** The scene objects of `after` that `before` does not hold. */
function addedObjects(before, after) {
  return after.scene.objects.filter((object) => !before.scene.objects.some((old) => old.id === object.id))
}

/**
 * The one orbital that `after` adds to `before`, as an ordinary record: the kind, position and fill that the press names, the
 * service defaults for size (20 pt) and colour (none), no parent, and the angle that the placement rule stores.
 */
function expectAddedOrbital(before, after, { orbital, position, fill, angle }) {
  const added = addedObjects(before, after)
  assert.equal(added.length, 1, `one ${orbital} orbital is added`)
  const [object] = added
  const { angle_deg: storedAngle, ...record } = object
  assert.deepEqual(record, { id: object.id, kind: 'orbital', parent: null, orbital, position, size: 20, fill, color: null }, `the ${orbital} orbital is stored with the service defaults`)
  assert.ok(nearAngle(storedAngle, angle), `the ${orbital} orbital points ${angle} degrees, stored ${storedAngle}`)
  return object
}

const work = mkdtempSync(join(tmpdir(), 'chemifree-orbital-place-'))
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'orbital-place-browser-create', title: 'Orbital placement' }) })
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

  stage = 'create the atoms, their 3D coordinates and a plane over them'
  const withAtoms = await transact(created.revision, Object.keys(ATOM_POINT).map((atom) => ({ op: 'add_atom', element: 'C', position: ATOM_POINT[atom] })))
  assert.deepEqual(withAtoms.atoms.map((atom) => atom.id), Object.keys(ATOM_POINT))
  const instance = withAtoms.scene.instances[0].id
  const at = (atom) => ({ instance, atom })
  const withPlane = await transact(withAtoms.revision, [
    { op: 'set_atom_coordinates_3d', instance, atoms: Object.keys(ATOM_XYZ).map((atom) => ({ atom, xyz: ATOM_XYZ[atom] })) },
    { op: 'add_geometry', geometry: 'plane', basis: [at('a1'), at('a2'), at('a3')], color: null },
  ])
  const plane = withPlane.scene.objects.find((object) => object.kind === 'geometry' && object.geometry === 'plane')
  assert.ok(plane, 'the plane over a1, a2 and a3 is stored')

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
  const card = page.getByRole('region', { name: 'Place orbital', exact: true })
  const kind = card.getByRole('combobox', { name: 'Kind', exact: true })
  const offset = card.getByRole('textbox', { name: 'Offset', exact: true })
  const plusNinety = card.getByRole('button', { name: '+90', exact: true })
  const place = card.getByRole('button', { name: 'Place', exact: true })
  const unavailable = card.getByRole('list', { name: 'Unavailable orbital placement actions', exact: true })
  const kindGroup = page.getByRole('group', { name: 'Orbital kind', exact: true })
  const heading = (name) => page.getByRole('heading', { name, exact: true })
  const sceneToggle = (target) => page.getByRole('button', { name: `Select scene object ${target}`, exact: true })
  const formFor = (target) => page.getByRole('form', { name: `Orbital at ${target}`, exact: true })
  const toolButton = (label) => page.getByRole('group', { name: 'Tool', exact: true }).getByRole('button', { name: label, exact: true })
  const isTransaction = (candidate) => candidate.request().method() === 'POST' && candidate.url().endsWith('/transactions')

  async function screenPoint(point) {
    await canvas.scrollIntoViewIfNeeded()
    return canvas.evaluate((svg, point) => { const mapped = new DOMPoint(point.x, point.y).matrixTransform(svg.getScreenCTM()); return { x: mapped.x, y: mapped.y } }, point)
  }
  /** Clicks a page point with the select tool; Shift toggles the target in the selection instead of replacing it. */
  async function clickPoint(point, additive = false) {
    const screen = await screenPoint(point)
    if (additive) await page.keyboard.down('Shift')
    await page.mouse.click(screen.x, screen.y)
    if (additive) await page.keyboard.up('Shift')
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
  /** Chooses one kind by its label in the open Kind select. */
  const chooseKind = (label) => page.getByRole('listbox').getByRole('option', { name: label, exact: true }).click()
  /** Waits briefly for the Kind select to show `text`; the assertion below reports what it shows. */
  async function kindShows(text) {
    const value = kind.locator('[data-slot="select-value"]')
    // The wait only spares a slow repaint; the assertion below decides.
    await value.filter({ hasText: text }).waitFor({ timeout: 5000 }).catch(() => {})
    assert.equal(await value.textContent(), text, `the Kind select shows ${text}`)
  }
  /**
   * Presses `action`, which must send exactly one transaction: it is planned from `revision`, carries `commands`, and the server
   * accepts it. The commands are compared before the status, so a wrong command is reported as the wrong command.
   */
  async function sends(action, revision, commands) {
    const sent = writes.length
    const [reply] = await Promise.all([page.waitForResponse(isTransaction), action.click()])
    assert.equal(writes.length - sent, 1, 'the press sends exactly one transaction')
    assert.equal(writes.at(-1).expected_revision, revision, 'the transaction names the revision the press was planned from')
    assert.deepEqual(writes.at(-1).commands, commands, 'the transaction carries exactly the planned command')
    assert.equal(reply.status(), 200, await reply.text())
  }

  stage = 'open the drawing'
  await page.goto('http://127.0.0.1:5173/')
  await openSavedDocument(page, apiJson, id)
  await canvas.waitFor()
  await toolButton('Select and move').click()

  stage = 'two atoms in order: Place sends one place_orbital with the chosen kind, offset 90 and the direction'
  await clickPoint(ATOM_POINT.a1)
  await clickPoint(ATOM_POINT.a2, true)
  await heading('2 selected').waitFor()
  await card.waitFor()
  assert.equal(await place.isEnabled(), true, 'Place is enabled for two atoms in order')
  assert.equal(await unavailable.count(), 0, 'an available placement lists no reason')
  await kind.click()
  // The open Select's listbox holds the kinds; the native format selects of other panels are not in it.
  const kindChoices = page.getByRole('listbox').getByRole('option')
  await kindChoices.getByText('p orbital', { exact: true }).waitFor()
  assert.deepEqual(await kindChoices.allTextContents(), KIND_LABELS, 'the Kind select offers the nine kinds with their labels')
  await chooseKind('p orbital')
  await kindShows('p orbital')
  await plusNinety.click()
  assert.equal(await offset.inputValue(), '90', 'a quarter turn sets the offset to 90')
  const beforePlace = await stored()
  await sends(place, beforePlace.revision, [{ op: 'place_orbital', orbital: 'p', at: at('a1'), direction: at('a2'), offset_deg: 90, fill: 'open' }])

  stage = 'the placed orbital sits on a1 at the angle of the placement rule, with the service defaults'
  const afterPlace = await stored()
  const a1 = storedPoint(beforePlace, 'a1')
  const a2 = storedPoint(beforePlace, 'a2')
  // a2 is 60 pt right and 60 pt down of a1: atan2(60, -60) is 135 degrees clockwise from up, and the 90 degree offset gives 225.
  assert.ok(nearAngle(placedAngle(a1, a2, 90), 225), 'the placement rule gives 225 degrees for this fixture')
  const placedOrbital = expectAddedOrbital(beforePlace, afterPlace, { orbital: 'p', position: a1, fill: 'open', angle: placedAngle(a1, a2, 90) })

  stage = 'the new orbital is not selected'
  await heading('2 selected').waitFor()
  assert.equal(await page.getByRole('form', { name: /^Orbital at / }).count(), 0, 'creation does not select the orbital')

  stage = 'Delete removes the placed orbital through the existing path'
  // The orbital is removed before the canvas stages: its pointer target is drawn at a1 and may take the clicks meant for the atom.
  await selectOnly(placedOrbital.id)
  await formFor(placedOrbital.id).waitFor()
  await sends(inspector.getByRole('button', { name: 'Delete', exact: true }), afterPlace.revision, [{ op: 'delete_objects', objects: [placedOrbital.id], mode: 'subtree' }])
  assert.deepEqual((await stored()).scene.objects, beforePlace.scene.objects, 'Delete leaves the scene as it was before the placement')

  stage = 'a plane-only selection disables Place and lists the reason'
  const writesBeforeRefusals = writes.length
  await selectOnly(plane.id)
  await card.waitFor()
  assert.equal(await place.isDisabled(), true, 'Place is disabled for a plane')
  assert.deepEqual(await unavailable.getByRole('listitem').allTextContents(), [PLANE_REASON], 'the card lists why a plane cannot place an orbital')

  stage = 'three items disable Place with the selection rule, and the refused selections send nothing'
  await clickPoint(ATOM_POINT.a1)
  await clickPoint(ATOM_POINT.a2, true)
  await clickPoint(ATOM_POINT.a3, true)
  await heading('3 selected').waitFor()
  assert.equal(await sceneToggle(plane.id).getAttribute('aria-pressed'), 'false', 'the three items are the atoms, not the plane')
  assert.equal(await place.isDisabled(), true, 'Place is disabled for three items')
  assert.deepEqual(await unavailable.getByRole('listitem').allTextContents(), [THREE_ITEMS_REASON], 'the card lists the selection rule for three items')
  assert.equal(writes.length, writesBeforeRefusals, 'the refused selections sent no transaction')

  stage = 'the card starts from the Orbital tool kind, and the kind it shows is the kind it sends'
  await clearSelection()
  assert.equal(await card.count(), 0, 'the card leaves the Inspector without a selection')
  await toolButton('Orbital').click()
  await kindGroup.getByRole('button', { name: 'dxy orbital', exact: true }).click()
  assert.equal(await kindGroup.getByRole('button', { name: 'dxy orbital', exact: true }).getAttribute('aria-pressed'), 'true', 'the Orbital tool offers dxy')
  await toolButton('Select and move').click()
  await clickPoint(ATOM_POINT.a1)
  await card.waitFor()
  await kindShows('dxy orbital')
  await kind.click()
  await chooseKind('Lobe')
  await kindShows('Lobe')
  const beforeLobe = await stored()
  await sends(place, beforeLobe.revision, [{ op: 'place_orbital', orbital: 'lobe', at: at('a1'), offset_deg: 0, fill: 'open' }])
  const afterLobe = await stored()
  // Without a direction the angle is the normalised offset, here 0 degrees.
  expectAddedOrbital(beforeLobe, afterLobe, { orbital: 'lobe', position: storedPoint(beforeLobe, 'a1'), fill: 'open', angle: 0 })

  assert.deepEqual(errors, [])
  passed = true
  console.log('The Place orbital card places one orbital from the selection in its order, with the chosen kind and offset, lists the reasons that a plane and three items are refused, starts from the Orbital tool kind, and leaves the placed orbital unselected.')
} finally {
  await browser?.close()
  await server?.close()
  if (apiServer?.pid && apiServer.exitCode === null && apiServer.signalCode === null) { const exited = once(apiServer, 'exit'); apiServer.kill('SIGTERM'); const force = setTimeout(() => apiServer.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Orbital placement browser check failed at ${stage}; artifacts: ${work}\n${log}`)
}
