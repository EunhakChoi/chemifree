// Client check for measurement objects drawn from render.scene (P37 S3b): the chemifree-scene-12 reader of measurement entries
// against the Rust goldens in crates/application/tests/fixtures/svg (measurement-marks-3d-layout.json, measurement-marks-2d-layout.json
// and measurement-marks-3d.svg), its refusals, the layout predicate that asks render.scene for a measurement-only drawing, the
// runner's layout index by id, the connector points, and the constants that the golden SVG writes.
// Expected values are written out here or read from the Rust golden, not computed by the code under test. The checks read no
// clock, random source or network; they read only the golden files of the SVG fixtures.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { MEASUREMENT_BASELINE_EM, MEASUREMENT_DASH, MEASUREMENT_STROKE_PT, SCENE_MODEL, readRenderScene } = await import('../apps/web/src/lib/document-contract/render-scene.ts')
const { SceneLayoutRunner, layoutPartsOf, measurementConnectorPoints, wantsSceneLayout } = await import('../apps/web/src/editor/scene-layout.ts')

const DOCUMENT_ID = 'measurement-fixture'
const REVISION = 3

/** The measurement kinds and label codes of the model, written out here (the wire names of MeasurementKindDto and MeasurementShown). */
const KIND_NAMES = ['distance', 'angle', 'dihedral']
const SHOWN_CODES = ['3d', '2d', 'none']

/** The golden layouts of the measurement fixtures, and the golden SVG that draws the 3D layout. */
const GOLDEN_LAYOUTS = ['measurement-marks-3d-layout.json', 'measurement-marks-2d-layout.json']
const GOLDEN_3D_LAYOUT = 'measurement-marks-3d-layout.json'
const GOLDEN_3D_SVG = 'measurement-marks-3d.svg'

/** The tolerance of a golden offset, in pt: the golden SVG writes each coordinate at the hundredth, so two written values differ by at most this. */
const OFFSET_TOLERANCE = 0.005

/** The text of a Rust golden in the SVG fixtures. A missing golden fails the check; it is never skipped. */
function goldenText(name) {
  try {
    return readFileSync(new URL(`../crates/application/tests/fixtures/svg/${name}`, import.meta.url), 'utf8')
  } catch (error) {
    throw new Error(`the measurement golden ${name} is missing from the SVG fixtures`, { cause: error })
  }
}

/** The measurement entries of a golden layout: a chemifree-scene-12 layout that lists them under `measurement`. */
function goldenEntries(name) {
  const layout = JSON.parse(goldenText(name))
  assert.equal(layout.model, 'chemifree-scene-12', `the golden ${name} is a chemifree-scene-12 layout`)
  assert.ok(Array.isArray(layout.measurements) && layout.measurements.length > 0, `the golden ${name} lists its measurement entries under "measurements"`)
  return layout.measurements
}

/** A render.scene reply for DOCUMENT_ID at REVISION whose paint list is `objects`, in the model `model`. */
function sceneReply(objects, model = SCENE_MODEL) {
  return {
    envelope: 'operation_result', contract: 1, request_id: 'r1', operation: 'render.scene', profile: 'preserve-semantics',
    document_revision: REVISION, model_id: model, outcome: 'ok', diagnostics: [], loss_report: [],
    result: {
      model, font_table: 'font-table', view_box: { x: 0, y: 0, width: 100, height: 120 },
      snapshot: { document_id: DOCUMENT_ID, revision: REVISION }, layout: { table: 'table', instances: [], objects },
      not_laid_out: [], pages: null,
    },
  }
}

/** A well-formed measurement entry: a distance whose 3D value is shown in the theme colour, with one connector mark. `edit` changes it first. */
function measurementEntry(edit = () => {}) {
  const entry = {
    kind: 'measurement', id: 'm1', measurement: 'distance', shown: '3d', text: '1.54 Å',
    anchor: { x: 20, y: 20 }, box: { x: 10, y: 15, width: 20, height: 10 },
    marks: [{ shape: 'line', x1: 10, y1: 20, x2: 30, y2: 20 }], color: null,
  }
  edit(entry)
  return entry
}

/** A chain of line marks, each starting where the one before ends: `joints` are the points in order, so n + 1 joints make n marks. */
function chainOf(joints) {
  return joints.slice(1).map((end, index) => ({ shape: 'line', x1: joints[index].x, y1: joints[index].y, x2: end.x, y2: end.y }))
}

/** The objects that the reader keeps from a reply of one measurement entry, or null when the reader refuses the reply. */
function readOne(entry, model = SCENE_MODEL) {
  const scene = readRenderScene(sceneReply([entry], model), DOCUMENT_ID)
  return scene === null ? null : scene.objects
}

/** The objects that the reader keeps from a reply of a well-formed entry `m0` followed by `entry`, or null when the whole reply is refused. */
function readBeside(entry) {
  const scene = readRenderScene(sceneReply([measurementEntry((other) => { other.id = 'm0' }), entry]), DOCUMENT_ID)
  return scene === null ? null : scene.objects
}

/** Reads the well-formed entry after `edit` changes it, and asserts that the reader keeps every field of it unchanged. */
function assertKept(edit) {
  const entry = measurementEntry(edit)
  assert.deepStrictEqual(readOne(entry), [entry])
}

/** The fields of a measurement entry that the reader must keep. */
function entryFields({ kind, id, measurement, shown, text, anchor, box, marks, color }) {
  return { kind, id, measurement, shown, text, anchor, box, marks, color }
}

/** Each row sends one measurement entry that the reader must refuse, alone and beside a well-formed entry. */
const REFUSED_MEASUREMENTS = [
  ["shown '3D'", (entry) => { entry.shown = '3D' }],
  ["shown 'three_d'", (entry) => { entry.shown = 'three_d' }],
  ['shown missing', (entry) => { delete entry.shown }],
  ['anchor missing', (entry) => { delete entry.anchor }],
  ["anchor {x: 'a'}", (entry) => { entry.anchor = { x: 'a' } }],
  ['box missing', (entry) => { delete entry.box }],
  ['box width -1', (entry) => { entry.box = { x: 10, y: 15, width: -1, height: 10 } }],
  ['text 5', (entry) => { entry.text = 5 }],
  ["text ''", (entry) => { entry.text = '' }],
  ['colour absent', (entry) => { delete entry.color }],
  ["colour 'blue'", (entry) => { entry.color = 'blue' }],
  ["measurement 'torsion'", (entry) => { entry.measurement = 'torsion' }],
  ['marks []', (entry) => { entry.marks = [] }],
  ['a polygon mark', (entry) => { entry.marks = [{ shape: 'polygon', points: [{ x: 0, y: 0 }, { x: 12, y: 0 }, { x: 6, y: 8 }] }] }],
  ['four line marks', (entry) => { entry.marks = chainOf([{ x: 10, y: 20 }, { x: 30, y: 20 }, { x: 30, y: 30 }, { x: 10, y: 30 }, { x: 10, y: 40 }]) }],
  ["non-contiguous marks (mark 2 does not start at mark 1's end)", (entry) => {
    entry.marks = [{ shape: 'line', x1: 10, y1: 20, x2: 30, y2: 20 }, { shape: 'line', x1: 12, y1: 20, x2: 20, y2: 30 }]
  }],
]

for (const [name, edit] of REFUSED_MEASUREMENTS) {
  test(`reader refuses a measurement reply with ${name}`, () => {
    assert.equal(readOne(measurementEntry(edit)), null)
  })
}

for (const [name, edit] of REFUSED_MEASUREMENTS) {
  test(`reader refuses the whole reply, beside a well-formed entry, with ${name}`, () => {
    assert.equal(readBeside(measurementEntry(edit)), null)
  })
}

test('names the chemifree-scene-12 model', () => {
  assert.equal(SCENE_MODEL, 'chemifree-scene-12')
})

test("a measurement reply in the model 'chemifree-scene-11' is refused", () => {
  assert.equal(readOne(measurementEntry(), 'chemifree-scene-11'), null)
})

for (const name of GOLDEN_LAYOUTS) {
  test(`reads the Rust golden ${name} entry for entry`, () => {
    const entries = goldenEntries(name)
    const scene = readRenderScene(sceneReply(entries), DOCUMENT_ID)
    assert.notEqual(scene, null, 'the golden entries read as chemifree-scene-12 layout entries')
    assert.deepStrictEqual(scene.objects.map(entryFields), entries.map(entryFields), 'each entry keeps its kind, id, measurement, shown, text, anchor, box, marks and colour')
  })
}

test('reader keeps the well-formed measurement entry that the refusal rows break', () => {
  assertKept(() => {})
})

for (const measurement of KIND_NAMES) {
  test(`reader keeps a measurement entry of the ${measurement} kind`, () => {
    assertKept((entry) => { entry.measurement = measurement })
  })
}

for (const shown of SHOWN_CODES) {
  test(`reader keeps a measurement entry shown ${shown}`, () => {
    assertKept((entry) => { entry.shown = shown })
  })
}

/** Well-formed variations that the reader keeps: a stored colour, a three-mark connector, a 2D label and an n/a label. */
const KEPT_EDITS = [
  ['a stored colour', (entry) => { entry.color = '#1A2B3C' }],
  ['a three-mark connector', (entry) => { entry.marks = chainOf([{ x: 10, y: 20 }, { x: 30, y: 20 }, { x: 30, y: 30 }, { x: 10, y: 30 }]) }],
  ['a 2D label', (entry) => { entry.shown = '2d'; entry.text = '1.52 Å (2D)' }],
  ['an n/a label', (entry) => { entry.shown = 'none'; entry.text = 'n/a' }],
]

for (const [name, edit] of KEPT_EDITS) {
  test(`reader keeps a measurement entry with ${name}`, () => {
    assertKept(edit)
  })
}

/** A drawing on screen whose only scene object is the measurement m1 with no page setup, so nothing else asks for a layout. */
function measurementOnlyDrawing() {
  return { id: DOCUMENT_ID, revision: REVISION, scene: { objects: [{ kind: 'measurement', id: 'm1' }] } }
}

test('a measurement-only drawing asks render.scene for its layout', () => {
  assert.deepStrictEqual(layoutPartsOf(measurementOnlyDrawing()), { graphics: true, pages: false })
  assert.equal(wantsSceneLayout(measurementOnlyDrawing()), true)
})

test('a drawing of instances, captions and groups alone asks render.scene for no layout', () => {
  const drawing = { id: DOCUMENT_ID, revision: REVISION, scene: { objects: [{ kind: 'instance', id: 'i1' }, { kind: 'caption', id: 'c1' }, { kind: 'group', id: 'G1' }] } }
  assert.deepStrictEqual(layoutPartsOf(drawing), { graphics: false, pages: false })
  assert.equal(wantsSceneLayout(drawing), false)
})

const flush = () => new Promise((resolve) => setImmediate(resolve))

test("the runner's layout indexes the golden measurement entries by id", async () => {
  const entries = goldenEntries(GOLDEN_3D_LAYOUT)
  const scene = readRenderScene(sceneReply(entries), DOCUMENT_ID)
  assert.notEqual(scene, null, 'the golden entries read as chemifree-scene-12 layout entries')
  const drawing = { id: DOCUMENT_ID, revision: REVISION, scene: { objects: entries.map((entry) => ({ kind: 'measurement', id: entry.id })) } }
  const asked = []
  const runner = new SceneLayoutRunner({
    document: drawing,
    generation: 1,
    render: async (documentId) => {
      asked.push(documentId)
      return scene
    },
  })
  runner.attach()
  await flush()
  assert.deepStrictEqual(asked, [DOCUMENT_ID])
  const { layout } = runner.getState()
  assert.notEqual(layout, null)
  assert.deepStrictEqual([...layout.measurements.keys()], entries.map((entry) => entry.id))
  assert.deepStrictEqual([...layout.measurements.values()].map(entryFields), entries.map(entryFields))
})

/** The connector points of a golden entry, written out from its marks: the start of the first mark, then the end of every mark. */
function connectorOf(entry) {
  const [first] = entry.marks
  return [{ x: first.x1, y: first.y1 }, ...entry.marks.map((mark) => ({ x: mark.x2, y: mark.y2 }))]
}

test('measurementConnectorPoints gives no point for no mark', () => {
  assert.deepStrictEqual(measurementConnectorPoints([]), [])
})

test('measurementConnectorPoints gives the start and the end of one mark, in order', () => {
  assert.deepStrictEqual(measurementConnectorPoints([{ shape: 'line', x1: 10, y1: 20, x2: 30, y2: 20 }]), [{ x: 10, y: 20 }, { x: 30, y: 20 }])
})

test('measurementConnectorPoints gives the golden dihedral points A, B, C and D in order', () => {
  const dihedral = goldenEntries(GOLDEN_3D_LAYOUT).find((entry) => entry.measurement === 'dihedral')
  assert.ok(dihedral, 'the 3D golden holds a dihedral entry')
  assert.equal(dihedral.marks.length, 3, 'a dihedral connector is three marks')
  const [first, second, third] = dihedral.marks
  assert.deepStrictEqual(measurementConnectorPoints(dihedral.marks), [
    { x: first.x1, y: first.y1 },
    { x: first.x2, y: first.y2 },
    { x: second.x2, y: second.y2 },
    { x: third.x2, y: third.y2 },
  ])
})

test('measurementConnectorPoints gives the connector points of every golden entry, in order', () => {
  const entries = goldenEntries(GOLDEN_3D_LAYOUT)
  assert.deepStrictEqual(entries.map((entry) => measurementConnectorPoints(entry.marks)), entries.map(connectorOf))
})

/** The attributes of an SVG tag's text, by name. */
function attributesOf(text) {
  return Object.fromEntries([...text.matchAll(/([\w:-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]))
}

/** The polylines of an SVG in document order, by their attributes. */
function polylinesOf(svg) {
  return [...svg.matchAll(/<polyline\b([^>]*?)\/>/g)].map(([, attributeText]) => attributesOf(attributeText))
}

/** The text elements of an SVG in document order, by their attributes and their text. */
function labelsOf(svg) {
  return [...svg.matchAll(/<text\b([^>]*)>([^<]*)<\/text>/g)].map(([, attributeText, text]) => ({ attributes: attributesOf(attributeText), text }))
}

/** The points of a polyline's `points` attribute, in order. */
function pointsOf(points) {
  return points.split(' ').map((pair) => {
    const [x, y] = pair.split(',').map(Number)
    return { x, y }
  })
}

/** A number rounded to the hundredth, the precision that the golden SVG writes; negative zero is zero. */
function toHundredth(value) {
  const rounded = Math.round(value * 100) / 100
  return rounded === 0 ? 0 : rounded
}

test('the golden SVG draws each connector at MEASUREMENT_STROKE_PT with MEASUREMENT_DASH', () => {
  const entries = goldenEntries(GOLDEN_3D_LAYOUT)
  const polylines = polylinesOf(goldenText(GOLDEN_3D_SVG))
  assert.equal(polylines.length, entries.length, 'one connector polyline per measurement entry')
  assert.deepStrictEqual(polylines.map((line) => line['stroke-width']), entries.map(() => String(MEASUREMENT_STROKE_PT)), 'each connector is MEASUREMENT_STROKE_PT wide')
  assert.deepStrictEqual(polylines.map((line) => line['stroke-dasharray']), entries.map(() => MEASUREMENT_DASH), 'each connector is dashed with MEASUREMENT_DASH')
})

test('the golden SVG runs each connector through the points of its golden entry, in order', () => {
  const entries = goldenEntries(GOLDEN_3D_LAYOUT)
  const polylines = polylinesOf(goldenText(GOLDEN_3D_SVG))
  assert.deepStrictEqual(
    polylines.map((line) => pointsOf(line.points).map(({ x, y }) => ({ x: toHundredth(x), y: toHundredth(y) }))),
    entries.map((entry) => connectorOf(entry).map(({ x, y }) => ({ x: toHundredth(x), y: toHundredth(y) }))),
  )
})

test('the golden SVG centres each label on its anchor, with its baseline MEASUREMENT_BASELINE_EM em below the anchor', () => {
  const entries = goldenEntries(GOLDEN_3D_LAYOUT)
  const labels = labelsOf(goldenText(GOLDEN_3D_SVG)).filter((label) => label.attributes['text-anchor'] === 'middle')
  assert.equal(labels.length, entries.length, 'one centred label per measurement entry')
  labels.forEach((label, index) => {
    const entry = entries[index]
    assert.equal(label.text, entry.text, 'the labels are written in the order of the golden entries')
    assert.ok(Math.abs(Number(label.attributes.x) - entry.anchor.x) <= OFFSET_TOLERANCE, `the label ${label.text} is centred on its anchor`)
    const size = Number(label.attributes['font-size'])
    const baselineOffset = Number(label.attributes.y) - entry.anchor.y
    assert.ok(Math.abs(baselineOffset - MEASUREMENT_BASELINE_EM * size) <= OFFSET_TOLERANCE, `the label ${label.text} has its baseline ${baselineOffset} pt below its anchor, not ${MEASUREMENT_BASELINE_EM * size} pt`)
  })
})
