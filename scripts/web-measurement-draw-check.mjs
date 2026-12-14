// Measurements on the canvas (P37 S3b): one transaction stores 3D coordinates and adds five measurements over atoms and a
// geometry point, then a second transaction clears the coordinates of a1 to a4. The canvas paints each measurement from
// render.scene in scene order: a dashed connector through its 2D basis points, and its label text at the anchor, in the
// document label size and in the measurement's paint. Every value is compared with an oracle written from the atom positions
// and the label rules. A measurement without a 2D point paints an empty group. Selection, hit targets and forms are S3c, so
// no group has a pointer target.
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

/** The canvas writes each point rounded to the hundredth of a pt, so a coordinate may differ from the oracle by that much. */
const TOLERANCE_PT = 0.005
/** The document's label size in pt. The label baseline sits 0.3 em below its anchor. */
const LABEL_SIZE_PT = 16
const BASELINE_PT = 0.3 * LABEL_SIZE_PT
const CONNECTOR_STROKE_WIDTH = '0.8'
const CONNECTOR_DASH = '3 2'
const ANGSTROM = 'Å'
const DEGREE = '°'
const BLUE = '#0000FF'

/**
 * The measurements in creation order. `points` is the connector in pt, through the basis points in basis order. `x` and `y`
 * are the label's text position: the anchor, moved by the label offset, with the baseline BASELINE_PT below it. `colour` is
 * the measurement's colour, null for the theme. A measurement with no 2D point has no connector and no label.
 */
const ORACLE = [
  // The 2D distance is 30 pt at the default bond length of 30 pt per 1.523 angstrom. The label offset moves the anchor up 10 pt.
  { name: 'distance a1 a2 with a label offset', colour: null, points: [[100, 100], [130, 100]], text: `1.52 ${ANGSTROM} (2D)`, x: 115, y: 90 + BASELINE_PT },
  // The bisector of the vertex a2 towards a1 (left) and a3 (down, y grows downwards) points down and left, so the anchor is
  // 12 pt from a2 at (121.51, 108.49).
  { name: 'angle a1 a2 a3 in blue', colour: BLUE, points: [[100, 100], [130, 100], [130, 130]], text: `90.0${DEGREE} (2D)`, x: 121.51, y: 108.49 + BASELINE_PT },
  // With its coordinates cleared the dihedral has no value; its anchor is the midpoint of a2 and a3.
  { name: 'dihedral a1 a2 a3 a4 without coordinates', colour: null, points: [[100, 100], [130, 100], [130, 130], [160, 130]], text: 'n/a', x: 130, y: 115 + BASELINE_PT },
  // The stored 3D distance is 1.54 angstrom, and the anchor is the midpoint of a5 and a6.
  { name: 'distance a5 a6 in 3D', colour: null, points: [[300, 100], [330, 100]], text: `1.54 ${ANGSTROM}`, x: 315, y: 100 + BASELINE_PT },
  // a7 and a8 coincide, so the point at distance has no direction and no 2D point: nothing is drawn.
  { name: 'distance from a1 to a point at distance on coincident a7 and a8', colour: null, points: null, text: null, x: null, y: null },
]

/** A painted coordinate is a plain decimal. A missing or malformed value fails the check rather than reading as 0. */
function coordinate(text) {
  assert.match(text ?? '', /^-?\d+(\.\d+)?$/, `a painted coordinate is a plain decimal, not ${text}`)
  return Number(text)
}

/** The points of a painted connector in pt, in order. */
function pointsOf(text) {
  return (text ?? '').trim().split(/\s+/).map((pair) => {
    const parts = pair.split(',')
    assert.equal(parts.length, 2, `a painted connector point is x,y, not ${pair}`)
    return parts.map((part) => coordinate(part))
  })
}

/** Whether the painted points run through the expected points in order, each within TOLERANCE_PT. */
function runsThrough(actual, expected) {
  return actual.length === expected.length
    && expected.every(([x, y], index) => Math.abs(actual[index][0] - x) <= TOLERANCE_PT && Math.abs(actual[index][1] - y) <= TOLERANCE_PT)
}

/** Whether a painted number is within TOLERANCE_PT of the expected one. */
function near(actual, expected) {
  return Math.abs(actual - expected) <= TOLERANCE_PT
}

/** One measurement group as the canvas paints it: its pointer events and each child's tag, classes and attributes. */
function paintedMeasurement(page, id) {
  return page.locator(`[data-scene-object="${id}"]`).evaluate((group) => ({
    pointerEvents: group.getAttribute('pointer-events'),
    children: [...group.children].map((element) => ({
      tag: element.tagName,
      classes: [...element.classList],
      fill: element.getAttribute('fill'),
      stroke: element.getAttribute('stroke'),
      strokeWidth: element.getAttribute('stroke-width'),
      strokeDasharray: element.getAttribute('stroke-dasharray'),
      strokeLinecap: element.getAttribute('stroke-linecap'),
      points: element.getAttribute('points'),
      x: element.getAttribute('x'),
      y: element.getAttribute('y'),
      textAnchor: element.getAttribute('text-anchor'),
      fontSize: element.getAttribute('font-size'),
      text: element.textContent,
    })),
  }))
}

const work = mkdtempSync(join(tmpdir(), 'chemifree-measurement-draw-'))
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'measurement-draw-browser-create', title: 'Measurement drawing' }) })
  assert.equal(create.status, 201)
  const created = (await create.json()).document
  const id = created.id
  /** Sends one transaction at `revision` and returns the document it leaves; the server must accept it. */
  async function transact(revision, commands) {
    const response = await fetch(`${base}/api/v1/documents/${id}/transactions`, { method: 'POST', headers, body: JSON.stringify({ request_id: crypto.randomUUID(), expected_revision: revision, commands }) })
    assert.equal(response.status, 200, await response.clone().text())
    return (await response.json()).document
  }

  stage = 'create the atoms and the label size'
  const withAtoms = await transact(created.revision, [
    { op: 'add_atom', element: 'C', position: { x: 100, y: 100 } },
    { op: 'add_atom', element: 'C', position: { x: 130, y: 100 } },
    { op: 'add_atom', element: 'C', position: { x: 130, y: 130 } },
    { op: 'add_atom', element: 'C', position: { x: 160, y: 130 } },
    { op: 'add_atom', element: 'C', position: { x: 300, y: 100 } },
    { op: 'add_atom', element: 'C', position: { x: 330, y: 100 } },
    { op: 'add_atom', element: 'C', position: { x: 200, y: 200 } },
    { op: 'add_atom', element: 'C', position: { x: 200, y: 200 } },
    { op: 'update_settings', label_size_pt: LABEL_SIZE_PT },
  ])
  assert.deepEqual(withAtoms.atoms.map((atom) => atom.id), ['a1', 'a2', 'a3', 'a4', 'a5', 'a6', 'a7', 'a8'])

  stage = 'create the measurements'
  const instance = withAtoms.scene.instances[0].id
  const at = (atom) => ({ instance, atom })
  // `$N` counts every command of the transaction from 0, so `$5` is the point at distance, the sixth command.
  const measured = await transact(withAtoms.revision, [
    { op: 'set_atom_coordinates_3d', instance, atoms: [
      { atom: 'a1', xyz: { x: 0, y: 0, z: 0 } },
      { atom: 'a2', xyz: { x: 1.5, y: 0, z: 0 } },
      { atom: 'a3', xyz: { x: 1.5, y: 1.5, z: 0 } },
      { atom: 'a4', xyz: { x: 1.5, y: 1.5, z: 1.5 } },
      { atom: 'a5', xyz: { x: 0, y: 0, z: 0 } },
      { atom: 'a6', xyz: { x: 1.54, y: 0, z: 0 } },
    ] },
    { op: 'add_measurement', measurement: 'distance', basis: [at('a1'), at('a2')], label_offset: { dx: 0, dy: -10 } },
    { op: 'add_measurement', measurement: 'angle', basis: [at('a1'), at('a2'), at('a3')], color: BLUE },
    { op: 'add_measurement', measurement: 'dihedral', basis: [at('a1'), at('a2'), at('a3'), at('a4')] },
    { op: 'add_measurement', measurement: 'distance', basis: [at('a5'), at('a6')] },
    { op: 'add_geometry', geometry: 'point_at_distance', basis: [at('a7'), at('a8')], value: 1.523, color: null },
    { op: 'add_measurement', measurement: 'distance', basis: [at('a1'), { object: '$5' }] },
  ])

  stage = 'clear the coordinates of a1 to a4'
  const cleared = await transact(measured.revision, [
    { op: 'set_atom_coordinates_3d', instance, atoms: ['a1', 'a2', 'a3', 'a4'].map((atom) => ({ atom, xyz: null })) },
  ])
  const measurementIds = cleared.scene.objects.filter((object) => object.kind === 'measurement').map((object) => object.id)
  assert.equal(measurementIds.length, ORACLE.length, 'the transactions leave the five measurements')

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
  page.on('pageerror', (error) => errors.push(error.message))

  stage = 'open the drawing'
  await page.goto('http://127.0.0.1:5173/')
  await openSavedDocument(page, apiJson, id)
  await page.locator('svg[data-structure-canvas]').waitFor()

  stage = 'paint the measurements'
  // A measurement without a 2D point has a group only, so its child count is a minimum of zero here.
  const expectedChildren = ORACLE.map((object, index) => [measurementIds[index], object.points === null ? 0 : 2])
  await page.waitForFunction((expected) => expected.every(([objectId, count]) => document.querySelector(`[data-scene-object="${objectId}"]`) !== null
    && document.querySelectorAll(`[data-scene-object="${objectId}"] > polyline[data-measurement-connector], [data-scene-object="${objectId}"] > text[data-measurement-text]`).length >= count), expectedChildren, { timeout: 5000 })

  stage = 'the measurements match the oracle'
  for (const [index, object] of ORACLE.entries()) {
    const group = await paintedMeasurement(page, measurementIds[index])
    assert.equal(group.pointerEvents, 'none', `${object.name} group has no pointer target`)
    if (object.points === null) {
      assert.deepEqual(group.children, [], `${object.name} paints nothing`)
      continue
    }
    assert.deepEqual(group.children.map((child) => child.tag), ['polyline', 'text'], `${object.name} paints one connector and one label`)
    const [connector, label] = group.children
    assert.ok(runsThrough(pointsOf(connector.points), object.points), `${object.name} connector runs through ${JSON.stringify(object.points)} in pt, painted ${connector.points}`)
    assert.equal(connector.fill, 'none', `${object.name} connector is not filled`)
    assert.equal(connector.strokeWidth, CONNECTOR_STROKE_WIDTH, `${object.name} connector is ${CONNECTOR_STROKE_WIDTH} pt wide`)
    assert.equal(connector.strokeDasharray, CONNECTOR_DASH, `${object.name} connector is dashed ${CONNECTOR_DASH}`)
    assert.equal(connector.strokeLinecap, 'butt', `${object.name} connector has butt caps`)
    assert.deepEqual(connector.classes, object.colour === null ? ['stroke-foreground'] : [], `${object.name} connector takes the theme class only when its colour is null`)
    assert.equal(connector.stroke, object.colour, `${object.name} connector is stroked in its colour, or by the theme class`)
    assert.equal(label.text, object.text, `${object.name} label reads ${object.text}`)
    assert.equal(label.textAnchor, 'middle', `${object.name} label is centred on its anchor`)
    assert.equal(label.fontSize, String(LABEL_SIZE_PT), `${object.name} label takes the document label size ${LABEL_SIZE_PT} pt`)
    assert.ok(near(coordinate(label.x), object.x), `${object.name} label sits at x ${object.x}, painted ${label.x}`)
    assert.ok(near(coordinate(label.y), object.y), `${object.name} label baseline sits at y ${object.y}, painted ${label.y}`)
    assert.equal(label.classes.includes('fill-foreground'), object.colour === null, `${object.name} label takes the theme fill class only when its colour is null`)
    assert.equal(label.fill, object.colour, `${object.name} label is filled in its colour, or by the theme class`)
  }

  stage = 'the groups follow the scene order'
  const painted = await page.locator('[data-scene-object]').evaluateAll((groups) => groups.map((group) => group.getAttribute('data-scene-object')))
  assert.deepEqual(painted.filter((objectId) => measurementIds.includes(objectId)), measurementIds, 'the measurement groups are painted in scene order')

  assert.deepEqual(errors, [])
  passed = true
  console.log('Measurements paint their dashed connectors and label text on the canvas in scene order, with label size and paint.')
} finally {
  await browser?.close()
  await server?.close()
  if (apiServer?.pid && apiServer.exitCode === null && apiServer.signalCode === null) { const exited = once(apiServer, 'exit'); apiServer.kill('SIGTERM'); const force = setTimeout(() => apiServer.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Measurement draw browser check failed at ${stage}; artifacts: ${work}\n${log}`)
}
