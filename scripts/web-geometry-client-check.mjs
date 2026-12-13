// Client check for geometry objects drawn from render.scene (P37 S2a2): the chemifree-scene-11 reader of geometry entries
// against the Rust golden in crates/application/tests/fixtures/svg (geometry-marks-layout.json and geometry-marks.svg), its
// refusals, the layout predicate that asks render.scene for a geometry-only drawing, and the runner's layout index by id.
// Expected values are written out here or read from the Rust golden, not computed by the code under test. The checks read no
// clock, random source or network; they read only the two golden files of the SVG fixtures.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { GEOMETRY_STROKE_PT, SCENE_MODEL, readRenderScene } = await import('../apps/web/src/lib/document-contract/render-scene.ts')
const { SceneLayoutRunner, layoutPartsOf, wantsSceneLayout } = await import('../apps/web/src/editor/scene-layout.ts')

const DOCUMENT_ID = 'geometry-fixture'

/** The geometry kinds and state codes of the model, written out here (the wire names of GeometryKindDto and GeometryState::code). */
const KIND_NAMES = ['centroid', 'point_at_distance', 'point_at_fraction', 'line', 'plane', 'normal']
const STATE_CODES = ['ok', 'coincident_points', 'collinear_points', 'needs_3d', 'mixed_instances', 'not_applicable', 'basis_degenerate']

/** The text of a Rust golden in the SVG fixtures. A missing golden fails the check; it is never skipped. */
function goldenText(name) {
  try {
    return readFileSync(new URL(`../crates/application/tests/fixtures/svg/${name}`, import.meta.url), 'utf8')
  } catch (error) {
    throw new Error(`the geometry golden ${name} is missing from the SVG fixtures`, { cause: error })
  }
}

/** A number rounded to the hundredth, the precision that the drawing writes (`number` in svg/writer.rs); negative zero is zero. */
function toHundredth(value) {
  const rounded = Math.round(value * 100) / 100
  return rounded === 0 ? 0 : rounded
}

/** A render.scene reply for DOCUMENT_ID at revision 3 whose paint list is `objects`, in the model `model`. */
function sceneReply(objects, model = SCENE_MODEL) {
  return {
    envelope: 'operation_result', contract: 1, request_id: 'r1', operation: 'render.scene', profile: 'preserve-semantics',
    document_revision: 3, model_id: model, outcome: 'ok', diagnostics: [], loss_report: [],
    result: {
      model, font_table: 'font-table', view_box: { x: 0, y: 0, width: 100, height: 80 },
      snapshot: { document_id: DOCUMENT_ID, revision: 3 }, layout: { table: 'table', instances: [], objects },
      not_laid_out: [], pages: null,
    },
  }
}

/** A well-formed geometry entry: a line in the theme colour whose 2D state is ok, as render.scene lays it out. `edit` changes it first. */
function geometryEntry(edit = () => {}) {
  const entry = {
    kind: 'geometry', id: 'g1', geometry: 'line', state: 'ok',
    marks: [{ shape: 'line', x1: 10, y1: 20, x2: 30, y2: 20 }], color: null,
  }
  edit(entry)
  return entry
}

/** The objects that the reader keeps from a reply of one geometry entry, or null when the reader refuses the reply. */
function readOne(entry, model = SCENE_MODEL) {
  const scene = readRenderScene(sceneReply([entry], model), DOCUMENT_ID)
  return scene === null ? null : scene.objects
}

/** Reads the well-formed entry after `edit` changes it, and asserts that the reader keeps every field of it unchanged. */
function assertKept(edit) {
  const entry = geometryEntry(edit)
  assert.deepStrictEqual(readOne(entry), [entry])
}

/** The fields of a geometry entry that the reader must keep. */
function entryFields({ kind, id, geometry, state, marks, color }) {
  return { kind, id, geometry, state, marks, color }
}

/** A golden layout mark in the form that the golden SVG writes it: numbers at the hundredth, and polygon points as [x, y]. */
function svgFormOf(mark) {
  if (mark.shape === 'line') {
    return { shape: 'line', x1: toHundredth(mark.x1), y1: toHundredth(mark.y1), x2: toHundredth(mark.x2), y2: toHundredth(mark.y2) }
  }
  return { shape: 'polygon', points: mark.points.map((point) => [toHundredth(point.x), toHundredth(point.y)]) }
}

/** The attributes of an SVG tag's text, by name. */
function attributesOf(text) {
  return Object.fromEntries([...text.matchAll(/([\w:-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]))
}

/** The mark that a line or polygon element draws, in the form of `svgFormOf`. */
function svgMarkOf(name, attributes) {
  if (name === 'line') {
    return { shape: 'line', x1: Number(attributes.x1), y1: Number(attributes.y1), x2: Number(attributes.x2), y2: Number(attributes.y2) }
  }
  return { shape: 'polygon', points: attributes.points.split(' ').map((pair) => pair.split(',').map(Number)) }
}

/**
 * The groups of an SVG that hold marks of their own, in document order. A group's marks are its direct line and polygon children,
 * read in order, and its stroke width is its own attribute. A wrapper group holds no marks of its own, so it is not listed.
 */
function markedGroupsOf(svg) {
  const open = []
  const groups = []
  for (const [, closing, name, attributeText, selfClosing] of svg.matchAll(/<(\/?)([A-Za-z][\w:-]*)((?:\s[^<>]*?)?)(\/?)>/g)) {
    if (closing) {
      open.pop()
      continue
    }
    const attributes = attributesOf(attributeText)
    const parent = open.at(-1)
    if ((name === 'line' || name === 'polygon') && parent?.name === 'g') parent.marks.push(svgMarkOf(name, attributes))
    if (selfClosing) continue
    const element = { name, strokeWidth: Number(attributes['stroke-width']), marks: [] }
    open.push(element)
    if (name === 'g') groups.push(element)
  }
  return groups.filter((group) => group.marks.length > 0)
}

test('names the chemifree-scene-11 model', () => {
  assert.equal(SCENE_MODEL, 'chemifree-scene-11')
})

test('reads the Rust geometry golden layout entry for entry', () => {
  const entries = JSON.parse(goldenText('geometry-marks-layout.json')).geometry
  assert.ok(Array.isArray(entries) && entries.length > 0, 'the golden layout is a non-empty list of paint-list entries')
  const scene = readRenderScene(sceneReply(entries), DOCUMENT_ID)
  assert.notEqual(scene, null, 'the golden entries read as chemifree-scene-11 layout entries')
  assert.deepStrictEqual(scene.objects.map(entryFields), entries.map(entryFields), 'each entry keeps its kind, id, geometry, state, marks and color')
})

test('the golden SVG draws the golden layout marks at GEOMETRY_STROKE_PT', () => {
  const entries = JSON.parse(goldenText('geometry-marks-layout.json')).geometry
  assert.ok(entries.length > 0, 'the golden layout holds geometry entries')
  const groups = markedGroupsOf(goldenText('geometry-marks.svg'))
  assert.deepStrictEqual(
    groups.map((group) => group.strokeWidth),
    entries.map(() => GEOMETRY_STROKE_PT),
    'one marked group per geometry entry, each stroked at GEOMETRY_STROKE_PT',
  )
  assert.deepStrictEqual(groups.map((group) => group.marks), entries.map((entry) => entry.marks.map(svgFormOf)), 'each group draws the marks of its entry, in order')
})

/** Each row sends one reply that the reader must refuse: a broken geometry entry, or the entry in another model. */
const REFUSED_REPLIES = [
  ["an unlisted geometry kind 'circle'", () => readOne(geometryEntry((entry) => { entry.geometry = 'circle' }))],
  ["an unlisted state 'hidden'", () => readOne(geometryEntry((entry) => { entry.state = 'hidden' }))],
  ['an ellipse mark', () => readOne(geometryEntry((entry) => { entry.marks = [{ shape: 'ellipse', cx: 20, cy: 20, rx: 5, ry: 3 }] }))],
  ['a head mark', () => readOne(geometryEntry((entry) => { entry.marks = [{ shape: 'head', points: [{ x: 30, y: 20 }, { x: 26, y: 18 }, { x: 26, y: 22 }] }] }))],
  ['no marks', () => readOne(geometryEntry((entry) => { entry.marks = [] }))],
  ['no colour key', () => readOne(geometryEntry((entry) => { delete entry.color }))],
  ["a colour 'red'", () => readOne(geometryEntry((entry) => { entry.color = 'red' }))],
  ["the model 'chemifree-scene-10'", () => readOne(geometryEntry(), 'chemifree-scene-10')],
]

for (const [name, read] of REFUSED_REPLIES) {
  test(`reader refuses a geometry reply with ${name}`, () => {
    assert.equal(read(), null)
  })
}

test('reader keeps the well-formed geometry entry that the refusal rows break', () => {
  assertKept(() => {})
})

for (const geometry of KIND_NAMES) {
  test(`reader keeps a geometry entry of the ${geometry} kind`, () => {
    assertKept((entry) => { entry.geometry = geometry })
  })
}

for (const state of STATE_CODES) {
  test(`reader keeps a geometry entry in the ${state} state`, () => {
    assertKept((entry) => { entry.state = state })
  })
}

/** Well-formed variations that the reader keeps: a stored colour, a plane outline, and two marks in one entry. */
const KEPT_EDITS = [
  ['a stored colour', (entry) => { entry.color = '#1A2B3C' }],
  ['a polygon outline', (entry) => { entry.marks = [{ shape: 'polygon', points: [{ x: 0, y: 0 }, { x: 12, y: 0 }, { x: 6, y: 8 }] }] }],
  ['two marks', (entry) => { entry.marks = [{ shape: 'line', x1: 0, y1: 0, x2: 5, y2: 5 }, { shape: 'line', x1: 5, y1: 5, x2: 9, y2: 1 }] }],
]

for (const [name, edit] of KEPT_EDITS) {
  test(`reader keeps a geometry entry with ${name}`, () => {
    assertKept(edit)
  })
}

/** A drawing on screen whose only scene object is the geometry object g1, so nothing else asks for a layout. */
function geometryOnlyDrawing() {
  return { id: 'd', revision: 1, scene: { objects: [{ kind: 'geometry', id: 'g1' }] } }
}

test('a geometry-only drawing asks render.scene for its layout', () => {
  assert.deepStrictEqual(layoutPartsOf(geometryOnlyDrawing()), { graphics: true, pages: false })
  assert.equal(wantsSceneLayout(geometryOnlyDrawing()), true)
})

test('a drawing of instances, captions and groups alone asks render.scene for no layout', () => {
  const drawing = { id: 'd', revision: 1, scene: { objects: [{ kind: 'instance', id: 'i1' }, { kind: 'caption', id: 'c1' }, { kind: 'group', id: 'G1' }] } }
  assert.deepStrictEqual(layoutPartsOf(drawing), { graphics: false, pages: false })
  assert.equal(wantsSceneLayout(drawing), false)
})

const flush = () => new Promise((resolve) => setImmediate(resolve))

/** A render.scene answer for the drawing 'd' at revision 1, whose paint list holds the geometry entry g1. */
function geometryAnswer() {
  return {
    model: SCENE_MODEL, fontTable: 'fonts', viewBox: { x: 0, y: 0, width: 100, height: 50 },
    snapshot: { documentId: 'd', revision: 1 }, objects: [geometryEntry()], notLaidOut: [], pages: null,
  }
}

test("the runner's layout indexes geometry entries by id", async () => {
  const asked = []
  const runner = new SceneLayoutRunner({
    document: geometryOnlyDrawing(),
    generation: 1,
    render: async (documentId) => {
      asked.push(documentId)
      return geometryAnswer()
    },
  })
  runner.attach()
  await flush()
  assert.deepStrictEqual(asked, ['d'])
  const { layout } = runner.getState()
  assert.notEqual(layout, null)
  assert.deepStrictEqual([...layout.geometries.keys()], ['g1'])
  assert.deepStrictEqual(layout.geometries.get('g1'), geometryEntry())
})
