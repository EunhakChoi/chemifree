// Geometry objects on the canvas (P37 S2a2): one transaction creates the five geometry kinds over atoms with stored 3D
// coordinates, and the canvas paints each object's marks from render.scene in scene order. Every mark is compared with an
// oracle written from the atom positions (D1): stroked at 0.8 pt and never filled, in the theme foreground when the colour is
// null and in the object's colour otherwise, with no pointer target (selection is S2b). The centroid of coincident atoms has
// no 2D value, so its group paints nothing.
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

/** The canvas writes each mark rounded to the hundredth of a pt, so a coordinate may differ from the oracle by that much. */
const TOLERANCE_PT = 0.005
const STROKE_WIDTH = '0.8'
const THEME_PAINT = { classes: ['stroke-foreground'], stroke: null }

/** One painted line, from its two end points. */
function line(x1, y1, x2, y2) {
  return { tag: 'line', points: [[x1, y1], [x2, y2]] }
}

/** One painted outline, from its vertices in any order. */
function polygon(...points) {
  return { tag: 'polygon', points }
}

/**
 * The geometry objects in creation order, with their marks in pt. The atoms are a1 (100, 100), a2 (140, 100) and
 * a3 (120, 130), and a4 and a5 at (300, 300), where they coincide. The marks follow D1:
 * - centroid of a1, a2, a3: the mean (120, 110), with three strokes of half length 4 pt at 90, 30 and 150 degrees.
 * - line through a1, a2: the segment on y = 100 from 10% of the 40 pt span before a1 to 10% after a2, so x from 96 to 144.
 * - plane through a1, a2, a3: a parallelogram 12 pt wide and 8 pt tall with a 3 pt shear, centred on their mean (120, 110).
 * - normal at a1 to that plane: a 10 pt base centred on a1 and a 10 pt stroke rising from the midpoint of the base.
 * - centroid of a4 and a5: the atoms coincide, so the object has no 2D value and no mark.
 */
const ORACLE = [
  {
    name: 'centroid of a1, a2, a3',
    paint: THEME_PAINT,
    marks: [line(120, 106, 120, 114), line(116.54, 108, 123.46, 112), line(123.46, 108, 116.54, 112)],
  },
  {
    name: 'line through a1, a2',
    paint: { classes: [], stroke: '#FF0000' },
    marks: [line(96, 100, 144, 100)],
  },
  {
    name: 'plane through a1, a2, a3',
    paint: THEME_PAINT,
    marks: [polygon([115.5, 106], [127.5, 106], [124.5, 114], [112.5, 114])],
  },
  {
    name: 'normal at a1 to the plane',
    paint: THEME_PAINT,
    marks: [line(95, 100, 105, 100), line(100, 100, 100, 90)],
  },
  {
    name: 'centroid of coincident a4 and a5',
    paint: THEME_PAINT,
    marks: [],
  },
]

/** The points of a painted mark in pt. A missing or malformed coordinate fails the check rather than reading as 0. */
function pointsOf(mark) {
  if (mark.tag === 'line') {
    return [[coordinate(mark.x1), coordinate(mark.y1)], [coordinate(mark.x2), coordinate(mark.y2)]]
  }
  assert.equal(mark.tag, 'polygon', `the canvas paints a line or a polygon, not ${mark.tag}`)
  return mark.points.trim().split(/\s+/).map((pair) => pair.split(',').map(coordinate))
}

function coordinate(text) {
  assert.match(text ?? '', /^-?\d+(\.\d+)?$/, `a painted coordinate is a plain decimal, not ${text}`)
  return Number(text)
}

/** Whether two point lists hold the same points, each within TOLERANCE_PT of a distinct point of the other, in any order. */
function samePoints(actual, expected) {
  if (actual.length !== expected.length) return false
  const unmatched = [...actual]
  for (const [x, y] of expected) {
    const index = unmatched.findIndex(([actualX, actualY]) => Math.abs(actualX - x) <= TOLERANCE_PT && Math.abs(actualY - y) <= TOLERANCE_PT)
    if (index === -1) return false
    unmatched.splice(index, 1)
  }
  return true
}

/** The expected marks that no painted mark matches, and the painted marks that no expected mark matches. */
function mismatches(painted, expected) {
  const extra = [...painted]
  const missing = []
  for (const mark of expected) {
    const index = extra.findIndex((candidate) => candidate.tag === mark.tag && samePoints(candidate.points, mark.points))
    if (index === -1) {
      missing.push(mark)
    } else {
      extra.splice(index, 1)
    }
  }
  return { missing, extra }
}

/** One geometry group as the canvas paints it: the group's pointer events and each child's element and attributes. */
function paintedGroup(page, id) {
  return page.locator(`[data-scene-object="${id}"]`).evaluate((group) => ({
    pointerEvents: group.getAttribute('pointer-events'),
    marks: [...group.children].map((element) => ({
      tag: element.tagName,
      classes: [...element.classList],
      fill: element.getAttribute('fill'),
      stroke: element.getAttribute('stroke'),
      strokeWidth: element.getAttribute('stroke-width'),
      pointerEvents: element.getAttribute('pointer-events'),
      x1: element.getAttribute('x1'),
      y1: element.getAttribute('y1'),
      x2: element.getAttribute('x2'),
      y2: element.getAttribute('y2'),
      points: element.getAttribute('points'),
    })),
  }))
}

const work = mkdtempSync(join(tmpdir(), 'chemifree-geometry-draw-'))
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
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'geometry-draw-browser-create', title: 'Geometry drawing' }) })
  assert.equal(create.status, 201)
  const created = (await create.json()).document
  const id = created.id
  /** Sends one transaction at `revision` and returns the document it leaves; the server must accept it. */
  async function transact(revision, commands) {
    const response = await fetch(`${base}/api/v1/documents/${id}/transactions`, { method: 'POST', headers, body: JSON.stringify({ request_id: crypto.randomUUID(), expected_revision: revision, commands }) })
    assert.equal(response.status, 200, await response.clone().text())
    return (await response.json()).document
  }

  stage = 'create the atoms'
  const withAtoms = await transact(created.revision, [
    { op: 'add_atom', element: 'C', position: { x: 100, y: 100 } },
    { op: 'add_atom', element: 'C', position: { x: 140, y: 100 } },
    { op: 'add_atom', element: 'C', position: { x: 120, y: 130 } },
    { op: 'add_atom', element: 'C', position: { x: 300, y: 300 } },
    { op: 'add_atom', element: 'C', position: { x: 300, y: 300 } },
  ])
  assert.deepEqual(withAtoms.atoms.map((atom) => atom.id), ['a1', 'a2', 'a3', 'a4', 'a5'])

  stage = 'create the geometry objects'
  const instance = withAtoms.scene.instances[0].id
  const at = (atom) => ({ instance, atom })
  // Command 3 is the plane, which the normal names as its second basis entry.
  const drawn = await transact(withAtoms.revision, [
    { op: 'set_atom_coordinates_3d', instance, atoms: [
      { atom: 'a1', xyz: { x: 0, y: 0, z: 0 } },
      { atom: 'a2', xyz: { x: 1.5, y: 0, z: 0 } },
      { atom: 'a3', xyz: { x: 0, y: 1.5, z: 0 } },
    ] },
    { op: 'add_geometry', geometry: 'centroid', basis: [at('a1'), at('a2'), at('a3')], color: null },
    { op: 'add_geometry', geometry: 'line', basis: [at('a1'), at('a2')], color: '#FF0000' },
    { op: 'add_geometry', geometry: 'plane', basis: [at('a1'), at('a2'), at('a3')], color: null },
    { op: 'add_geometry', geometry: 'normal', basis: [at('a1'), { object: '$3' }], color: null },
    { op: 'add_geometry', geometry: 'centroid', basis: [at('a4'), at('a5')], color: null },
  ])
  const ids = drawn.scene.objects.filter((object) => object.kind === 'geometry').map((object) => object.id)
  assert.equal(ids.length, ORACLE.length, 'the transaction creates the five geometry objects')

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

  stage = 'paint the marks'
  const expectedCounts = ids.map((objectId, index) => [objectId, ORACLE[index].marks.length])
  await page.waitForFunction((expected) => expected.every(([objectId, count]) => document.querySelector(`[data-scene-object="${objectId}"]`) !== null
    && document.querySelectorAll(`[data-scene-object="${objectId}"] > line, [data-scene-object="${objectId}"] > polygon`).length === count), expectedCounts, { timeout: 5000 })

  stage = 'the marks match the oracle'
  for (const [index, object] of ORACLE.entries()) {
    const group = await paintedGroup(page, ids[index])
    const { missing, extra } = mismatches(group.marks.map((mark) => ({ tag: mark.tag, points: pointsOf(mark) })), object.marks)
    assert.deepEqual({ missing, extra }, { missing: [], extra: [] }, `${object.name} paints the oracle marks`)
    for (const mark of group.marks) {
      assert.equal(mark.strokeWidth, STROKE_WIDTH, `${object.name} strokes ${STROKE_WIDTH} pt`)
      assert.equal(mark.fill, 'none', `${object.name} is not filled`)
      assert.deepEqual(mark.classes, object.paint.classes, `${object.name} paints with the expected class`)
      assert.equal(mark.stroke, object.paint.stroke, `${object.name} paints with the expected stroke`)
      assert.equal(mark.pointerEvents, 'none', `${object.name} mark has no pointer target`)
    }
    assert.equal(group.pointerEvents, 'none', `${object.name} group has no pointer target`)
  }

  stage = 'the groups follow the scene order'
  const painted = await page.locator('[data-scene-object]').evaluateAll((groups) => groups.map((group) => group.getAttribute('data-scene-object')))
  assert.deepEqual(painted.filter((objectId) => ids.includes(objectId)), ids, 'the geometry groups are painted in scene order')

  assert.deepEqual(errors, [])
  passed = true
  console.log('Geometry objects paint their oracle marks on the canvas in scene order, with stroke, paint and no pointer target.')
} finally {
  await browser?.close()
  await server?.close()
  if (apiServer?.pid && apiServer.exitCode === null && apiServer.signalCode === null) { const exited = once(apiServer, 'exit'); apiServer.kill('SIGTERM'); const force = setTimeout(() => apiServer.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Geometry draw browser check failed at ${stage}; artifacts: ${work}\n${log}`)
}
