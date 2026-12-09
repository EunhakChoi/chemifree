// Client check for image orientation (T3 R4a): the snapshot and render.scene readers, imagePaint,
// translatedImageLayout, and parity with the Rust eight-orientation golden in crates/application/tests/fixtures/svg.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { register } from 'node:module'
import { test } from 'node:test'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'
import { pngFixture } from './lib/web-png-fixture.mjs'
register('./lib/web-alias-hooks.mjs', import.meta.url)
const { SCENE_MODEL, isDocumentResponse, readRenderScene } = await import('../apps/web/src/lib/document-contract.ts')
const { imagePaint, translatedImageLayout } = await import('../apps/web/src/editor/scene-layout.ts')

const PNG = pngFixture()
const DOCUMENT_ID = 'orientation-fixture'

/** The eight orientations: the identity, the three quarter turns, then the same four after a left-right mirror. */
const ORIENTATIONS = [
  { quarter_turns: 0, reflected: false },
  { quarter_turns: 1, reflected: false },
  { quarter_turns: 2, reflected: false },
  { quarter_turns: 3, reflected: false },
  { quarter_turns: 0, reflected: true },
  { quarter_turns: 1, reflected: true },
  { quarter_turns: 2, reflected: true },
  { quarter_turns: 3, reflected: true },
]
const label = ({ quarter_turns, reflected }) => `quarter_turns ${quarter_turns}, reflected ${reflected}`
const keyOf = ({ quarter_turns, reflected }) => `${quarter_turns}:${reflected}`

/** An edit that sets the `orientation` of an object to a copy of `value`; `null` sets null. */
const withOrientation = (value) => (object) => {
  object.orientation = structuredClone(value)
}

/** Orientation values that the readers must refuse. Each edit changes the `orientation` of an image object. */
const MALFORMED = [
  { name: 'deleted', edit: (object) => { delete object.orientation } },
  { name: 'null', edit: withOrientation(null) },
  { name: 'quarter_turns 4', edit: withOrientation({ quarter_turns: 4, reflected: false }) },
  { name: 'quarter_turns -1', edit: withOrientation({ quarter_turns: -1, reflected: false }) },
  { name: 'quarter_turns 1.5', edit: withOrientation({ quarter_turns: 1.5, reflected: false }) },
  { name: "quarter_turns '1'", edit: withOrientation({ quarter_turns: '1', reflected: false }) },
  { name: "reflected 'false'", edit: withOrientation({ quarter_turns: 1, reflected: 'false' }) },
  { name: 'reflected missing', edit: withOrientation({ quarter_turns: 1 }) },
]

/** The image fixture of scripts/web-image-client-check.mjs: object s6 as a 20 x 30 pt PNG at (40, 50), changed by `edit`. */
function imageSnapshot(edit) {
  const source = sceneCutSource()
  const image = source.document.scene.objects.find((object) => object.id === 's6')
  assert.ok(image, 'the scene cut has the s6 object')
  delete image.shape
  delete image.points
  Object.assign(image, {
    kind: 'image',
    mime_type: 'image/png',
    data_base64: PNG.toString('base64'),
    origin: { x: 40, y: 50 },
    size_pt: { x: 20, y: 30 },
    orientation: { quarter_turns: 0, reflected: false },
    crop: null,
    pixel_width: PNG.readUInt32BE(16),
    pixel_height: PNG.readUInt32BE(20),
  })
  edit(image)
  return source
}

for (const orientation of ORIENTATIONS) {
  test(`snapshot accepts an image orientation: ${label(orientation)}`, () => {
    const source = imageSnapshot(withOrientation(orientation))
    assert.equal(isDocumentResponse(source), true)
  })
}

for (const { name, edit } of MALFORMED) {
  test(`snapshot refuses malformed orientation: ${name}`, () => {
    const changed = imageSnapshot(edit)
    assert.equal(isDocumentResponse(changed), false)
  })
}

/** A `render.scene` reply for DOCUMENT_ID whose paint list is `objects`, shaped as the service sends it. */
function sceneReply(objects) {
  return {
    envelope: 'operation_result', contract: 1, request_id: 'r1', operation: 'render.scene', profile: 'preserve-semantics',
    document_revision: 3, model_id: 'chemifree-scene-10', outcome: 'ok', diagnostics: [], loss_report: [],
    result: {
      model: 'chemifree-scene-10', font_table: 'font-table', view_box: { x: 0, y: 0, width: 100, height: 80 },
      snapshot: { document_id: DOCUMENT_ID, revision: 3 }, layout: { table: 'table', instances: [], objects },
      not_laid_out: [], pages: null,
    },
  }
}

/** An image entry of the paint list: a 20 x 30 pt box at (40, 50) with a copy of `orientation`. */
function imageEntry(id, orientation) {
  return { kind: 'image', id, x: 40, y: 50, width: 20, height: 30, orientation: structuredClone(orientation), crop: null }
}

test('render.scene reads a well-formed orientation as its own copy and drops the extra fields', () => {
  const reply = sceneReply([imageEntry('s3', { quarter_turns: 3, reflected: true, extra: 1 })])
  const scene = readRenderScene(reply, DOCUMENT_ID)
  assert.notEqual(scene, null)
  assert.deepEqual(scene.objects, [
    { kind: 'image', id: 's3', x: 40, y: 50, width: 20, height: 30, orientation: { quarter_turns: 3, reflected: true }, crop: null },
  ])
  reply.result.layout.objects[0].orientation.quarter_turns = 0
  assert.deepEqual(scene.objects[0].orientation, { quarter_turns: 3, reflected: true })
})

test('render.scene reads a reply whose image orientations are all well-formed', () => {
  const objects = ORIENTATIONS.map((orientation, index) => imageEntry(`s${index + 1}`, orientation))
  const scene = readRenderScene(sceneReply(objects), DOCUMENT_ID)
  assert.notEqual(scene, null)
  assert.deepEqual(scene.objects.map((object) => object.orientation), ORIENTATIONS)
})

for (const { name, edit } of MALFORMED) {
  test(`render.scene refuses the whole reply for malformed orientation: ${name}`, () => {
    const malformed = imageEntry('s3', ORIENTATIONS[1])
    edit(malformed)
    const reply = sceneReply([imageEntry('s2', ORIENTATIONS[2]), malformed])
    assert.equal(readRenderScene(reply, DOCUMENT_ID), null)
  })
}

/** Edits that name the previous layout model in a reply whose image orientations are all well-formed. */
const SCENE_3_EDITS = [
  { name: 'model_id', edit: (reply) => { reply.model_id = 'chemifree-scene-3' } },
  { name: 'result.model', edit: (reply) => { reply.result.model = 'chemifree-scene-3' } },
]

for (const { name, edit } of SCENE_3_EDITS) {
  test(`render.scene refuses the chemifree-scene-3 model in ${name}`, () => {
    const reply = sceneReply([imageEntry('s3', ORIENTATIONS[1])])
    edit(reply)
    assert.equal(readRenderScene(reply, DOCUMENT_ID), null)
  })
}

test('SCENE_MODEL names the chemifree-scene-10 layout', () => {
  assert.equal(SCENE_MODEL, 'chemifree-scene-10')
})

/** The corners of the displayed box, x 10 to 40 and y 20 to 60 (30 x 40 pt), in the y-down page frame. */
const BOX_CORNERS = { TL: { x: 10, y: 20 }, TR: { x: 40, y: 20 }, BR: { x: 40, y: 60 }, BL: { x: 10, y: 60 } }

/**
 * Per orientation: the corner that the stored PNG's origin (its top-left) lands on, the corner of its top-right, and the
 * PNG's own width and height. The PNG is mirrored first and then turned clockwise, so the width and height of the PNG
 * swap against the 30 x 40 box on an odd quarter turn.
 */
const PAINT_CASES = [
  { quarter_turns: 0, reflected: false, origin: 'TL', topRight: 'TR', paintWidth: 30, paintHeight: 40 },
  { quarter_turns: 1, reflected: false, origin: 'TR', topRight: 'BR', paintWidth: 40, paintHeight: 30 },
  { quarter_turns: 2, reflected: false, origin: 'BR', topRight: 'BL', paintWidth: 30, paintHeight: 40 },
  { quarter_turns: 3, reflected: false, origin: 'BL', topRight: 'TL', paintWidth: 40, paintHeight: 30 },
  { quarter_turns: 0, reflected: true, origin: 'TR', topRight: 'TL', paintWidth: 30, paintHeight: 40 },
  { quarter_turns: 1, reflected: true, origin: 'BR', topRight: 'TR', paintWidth: 40, paintHeight: 30 },
  { quarter_turns: 2, reflected: true, origin: 'BL', topRight: 'BR', paintWidth: 30, paintHeight: 40 },
  { quarter_turns: 3, reflected: true, origin: 'TL', topRight: 'BL', paintWidth: 40, paintHeight: 30 },
]

/** The displayed box of the paint tests: x 10, y 20, 30 x 40 pt. */
const boxImage = (orientation) => ({
  kind: 'image', id: 's3', x: 10, y: 20, width: 30, height: 40, orientation: structuredClone(orientation), crop: null,
})
const cornerKey = ({ x, y }) => `${x},${y}`

test('imagePaint paints the identity as the displayed box, with no matrix', () => {
  assert.deepEqual(imagePaint(boxImage(ORIENTATIONS[0])), { x: 10, y: 20, width: 30, height: 40, matrix: null })
})

for (const row of PAINT_CASES) {
  test(`imagePaint maps the stored PNG onto the displayed box: ${label(row)}`, () => {
    const paint = imagePaint(boxImage(row))
    assert.equal(paint.width, row.paintWidth)
    assert.equal(paint.height, row.paintHeight)
    // The identity paints its box at (x, y); that is the translation which the other orientations keep in their matrix.
    const [a, b, c, d, e, f] = paint.matrix ?? [1, 0, 0, 1, paint.x, paint.y]
    const at = (px, py) => ({ x: a * px + c * py + e, y: b * px + d * py + f })
    assert.deepEqual(at(0, 0), BOX_CORNERS[row.origin])
    assert.deepEqual(at(paint.width, 0), BOX_CORNERS[row.topRight])
    const corners = [at(0, 0), at(paint.width, 0), at(0, paint.height), at(paint.width, paint.height)]
    assert.deepEqual(corners.map(cornerKey).sort(), Object.values(BOX_CORNERS).map(cornerKey).sort())
  })
}

test('translatedImageLayout keeps the orientation and moves the paint by the delta', () => {
  const image = { kind: 'image', id: 's3', x: 40, y: 50, width: 20, height: 30, orientation: { quarter_turns: 1, reflected: true }, crop: null }
  const before = structuredClone(image)
  const moved = translatedImageLayout(image, { x: 12, y: -5 })
  assert.deepEqual(moved, {
    kind: 'image', id: 's3', x: 52, y: 45, width: 20, height: 30, orientation: { quarter_turns: 1, reflected: true }, crop: null,
  })
  assert.deepEqual(image, before)
  assert.deepEqual(imagePaint(image).matrix, [0, -1, -1, 0, 60, 80])
  assert.deepEqual(imagePaint(moved).matrix, [0, -1, -1, 0, 72, 75])
})

/** The text of a Rust golden in the SVG fixtures directory; the T1 golden test writes these files. */
function goldenText(name) {
  try {
    return readFileSync(new URL(`../crates/application/tests/fixtures/svg/${name}`, import.meta.url), 'utf8')
  } catch (error) {
    throw new Error(`the eight-orientation golden ${name} is missing from the SVG fixtures`, { cause: error })
  }
}

/** The six numbers of an SVG transform such as `matrix(0 1 -1 0 40 20)`. */
function matrixNumbers(transform) {
  const match = /^matrix\((.*)\)$/.exec(transform)
  assert.notEqual(match, null, `${transform} is not an SVG matrix`)
  return match[1].trim().split(/\s+/).map(Number)
}

/** The paint of one golden `<image>` element, in the shape that `imagePaint` returns. */
function svgPaint(element) {
  const attributes = Object.fromEntries([...element.matchAll(/([\w:-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]))
  return {
    x: Number(attributes.x),
    y: Number(attributes.y),
    width: Number(attributes.width),
    height: Number(attributes.height),
    matrix: attributes.transform === undefined ? null : matrixNumbers(attributes.transform),
  }
}

test('imagePaint of each layout image equals its golden SVG <image> for all eight orientations', () => {
  const entries = JSON.parse(goldenText('image-orientations-layout.json'))
  assert.ok(Array.isArray(entries), 'the golden layout is a list of paint-list entries')
  const scene = readRenderScene(sceneReply(entries), DOCUMENT_ID)
  assert.notEqual(scene, null, 'the golden entries read as chemifree-scene-10 layout entries')
  const images = scene.objects.filter((object) => object.kind === 'image')
  assert.deepEqual(images.map((image) => keyOf(image.orientation)).sort(), ORIENTATIONS.map(keyOf).sort())
  const elements = goldenText('image-orientations.svg').match(/<image\b[^>]*>/g)
  assert.equal(elements?.length, images.length)
  for (const [index, image] of images.entries()) {
    assert.deepEqual(svgPaint(elements[index]), imagePaint(image), `golden image ${image.id}`)
  }
})
