// Client check for image crop (P36 S5a and the S5b crop form): the snapshot and render.scene readers, translatedImageLayout,
// imagePaint and imageCropPaint against the Rust crop golden in crates/application/tests/fixtures/svg, the restart rule of
// set_image_crop, and the crop form logic of editor/image-crop-edit.ts.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { register } from 'node:module'
import { test } from 'node:test'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'
import { pngFixture } from './lib/web-png-fixture.mjs'
register('./lib/web-alias-hooks.mjs', import.meta.url)
const { SCENE_MODEL, isDocumentResponse, readRenderScene } = await import('../apps/web/src/lib/document-contract.ts')
const { imageCropPaint, imagePaint, translatedImageLayout } = await import('../apps/web/src/editor/scene-layout.ts')
const { stillApplicable } = await import('../apps/web/src/editor/commands.ts')
const { RESTART_REFUSED_OPS } = await import('../apps/web/src/hooks/restart-refused-ops.ts')

/** The stored PNG of the snapshot and golden tests: the crop goldens are written from a 4 x 2 pixel PNG. */
const PNG_WIDTH = 4
const PNG_HEIGHT = 2
const PNG = pngFixture({ width: PNG_WIDTH, height: PNG_HEIGHT })
const DOCUMENT_ID = 'crop-fixture'
/** A rectangle of the 4 x 2 PNG that is neither the whole PNG nor flush with every edge. */
const CROP = { x: 1, y: 0, width: 2, height: 1 }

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
/** The distinct orientation keys of some images, sorted. */
const orientationKeys = (images) => [...new Set(images.map((image) => keyOf(image.orientation)))].sort()

/** An edit that sets the `crop` of an image object or of a paint-list entry to a copy of `value`; `null` sets null. */
const withCrop = (value) => (object) => {
  object.crop = structuredClone(value)
}

/** Crops that the snapshot reader accepts for the 4 x 2 PNG: null, then rectangles inside it that are not the whole PNG. */
const ACCEPTED_CROPS = [
  { name: 'null, the whole PNG', crop: null },
  { name: 'an inner rectangle', crop: CROP },
  { name: 'a rectangle touching the right and bottom edges', crop: { x: 2, y: 0, width: 2, height: 2 } },
  { name: 'a rectangle of the full height', crop: { x: 0, y: 0, width: 3, height: 2 } },
]

/** Edits that the snapshot reader refuses for the 4 x 2 PNG. */
const REFUSED_CROPS = [
  { name: 'the crop key absent', edit: (object) => { delete object.crop } },
  { name: 'x 1.5, not a whole number', edit: withCrop({ x: 1.5, y: 0, width: 2, height: 1 }) },
  { name: 'y -1, below zero', edit: withCrop({ x: 0, y: -1, width: 2, height: 1 }) },
  { name: 'width 0, empty', edit: withCrop({ x: 0, y: 0, width: 0, height: 1 }) },
  { name: 'height 0, empty', edit: withCrop({ x: 0, y: 0, width: 1, height: 0 }) },
  { name: 'x + width 5, past the 4-pixel width', edit: withCrop({ x: 3, y: 0, width: 2, height: 1 }) },
  { name: 'y + height 3, past the 2-pixel height', edit: withCrop({ x: 0, y: 1, width: 1, height: 2 }) },
  { name: 'the whole 4 x 2 PNG, which is stored as null', edit: withCrop({ x: 0, y: 0, width: 4, height: 2 }) },
  { name: 'a string', edit: withCrop('text') },
]

/**
 * The scene cut with object s6 as a 20 x 30 pt PNG at (40, 50), changed by `edit`. The PNG is `png`, 4 x 2 by default;
 * the snapshot reader measures the crop against the PNG's own pixel size.
 */
function imageSnapshot(edit, png = PNG) {
  const source = sceneCutSource()
  const image = source.document.scene.objects.find((object) => object.id === 's6')
  assert.ok(image, 'the scene cut has the s6 object')
  delete image.shape
  delete image.points
  Object.assign(image, {
    kind: 'image',
    mime_type: 'image/png',
    data_base64: png.toString('base64'),
    origin: { x: 40, y: 50 },
    size_pt: { x: 20, y: 30 },
    orientation: { quarter_turns: 0, reflected: false },
    crop: null,
    pixel_width: png.readUInt32BE(16),
    pixel_height: png.readUInt32BE(20),
  })
  edit(image)
  return source
}

for (const { name, crop } of ACCEPTED_CROPS) {
  test(`snapshot accepts a crop of the 4 x 2 PNG: ${name}`, () => {
    assert.equal(isDocumentResponse(imageSnapshot(withCrop(crop))), true)
  })
}

for (const { name, edit } of REFUSED_CROPS) {
  test(`snapshot refuses a crop of the 4 x 2 PNG: ${name}`, () => {
    assert.equal(isDocumentResponse(imageSnapshot(edit)), false)
  })
}

test('snapshot measures the whole-PNG rule against the PNG it reads: 4 x 2 is the whole of a 4 x 2 PNG only', () => {
  const wholeOfFourByTwo = withCrop({ x: 0, y: 0, width: 4, height: 2 })
  assert.equal(isDocumentResponse(imageSnapshot(wholeOfFourByTwo, pngFixture({ width: 5, height: 2 }))), true)
  assert.equal(isDocumentResponse(imageSnapshot(wholeOfFourByTwo)), false)
})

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

/** An image entry of the paint list: a 20 x 30 pt box at (40, 50) in the identity orientation, with `crop` as given. */
function imageEntry(id, crop) {
  return {
    kind: 'image', id, x: 40, y: 50, width: 20, height: 30, orientation: { quarter_turns: 0, reflected: false },
    crop: structuredClone(crop),
  }
}

test('render.scene copies a crop as its own rectangle and keeps only its four fields', () => {
  const reply = sceneReply([imageEntry('s3', { x: 1, y: 0, width: 2, height: 1, extra: 1 })])
  const scene = readRenderScene(reply, DOCUMENT_ID)
  assert.notEqual(scene, null)
  assert.deepEqual(scene.objects, [
    {
      kind: 'image', id: 's3', x: 40, y: 50, width: 20, height: 30, orientation: { quarter_turns: 0, reflected: false },
      crop: { x: 1, y: 0, width: 2, height: 1 },
    },
  ])
  reply.result.layout.objects[0].crop.x = 0
  assert.equal(scene.objects[0].crop.x, 1)
})

test('render.scene keeps a null crop as null, the whole PNG', () => {
  const scene = readRenderScene(sceneReply([imageEntry('s3', null)]), DOCUMENT_ID)
  assert.notEqual(scene, null)
  assert.equal(scene.objects[0].crop, null)
})

test('render.scene reads a reply with a cropped image and an uncropped image side by side', () => {
  const scene = readRenderScene(sceneReply([imageEntry('s2', CROP), imageEntry('s3', null)]), DOCUMENT_ID)
  assert.notEqual(scene, null)
  assert.deepEqual(scene.objects.map((object) => object.crop), [CROP, null])
})

/**
 * Edits that the render.scene reader refuses on an image entry. The reader does not know the PNG's size, so it checks the
 * shape of a crop, not whether it fits.
 */
const MALFORMED_RENDER_CROPS = [
  { name: 'the crop key absent', edit: (entry) => { delete entry.crop } },
  { name: 'width 0', edit: withCrop({ x: 0, y: 0, width: 0, height: 1 }) },
  { name: 'x -1', edit: withCrop({ x: -1, y: 0, width: 2, height: 1 }) },
  { name: 'x 1.5', edit: withCrop({ x: 1.5, y: 0, width: 2, height: 1 }) },
  { name: 'a string', edit: withCrop('text') },
]

for (const { name, edit } of MALFORMED_RENDER_CROPS) {
  test(`render.scene refuses the whole reply for a malformed crop: ${name}`, () => {
    const malformed = imageEntry('s3', null)
    edit(malformed)
    const reply = sceneReply([imageEntry('s2', CROP), malformed])
    assert.equal(readRenderScene(reply, DOCUMENT_ID), null)
  })
}

test('SCENE_MODEL names the chemifree-scene-10 layout', () => {
  assert.equal(SCENE_MODEL, 'chemifree-scene-10')
})

/** Edits that name the previous layout model, chemifree-scene-9, in a reply whose image crop is well-formed. */
const SCENE_9_EDITS = [
  { name: 'model_id', edit: (reply) => { reply.model_id = 'chemifree-scene-9' } },
  { name: 'result.model', edit: (reply) => { reply.result.model = 'chemifree-scene-9' } },
]

for (const { name, edit } of SCENE_9_EDITS) {
  test(`render.scene refuses the chemifree-scene-9 model in ${name}`, () => {
    const reply = sceneReply([imageEntry('s3', CROP)])
    edit(reply)
    assert.equal(readRenderScene(reply, DOCUMENT_ID), null)
  })
}

/** The images that a move keeps: one of the whole PNG and one of a rectangle of it. */
const MOVED_CROPS = [
  { name: 'the whole PNG', crop: null },
  { name: 'a rectangle of the PNG', crop: { x: 1, y: 0, width: 2, height: 1 } },
]

for (const { name, crop } of MOVED_CROPS) {
  test(`translatedImageLayout keeps the crop of ${name} unchanged and moves the box by the delta`, () => {
    const image = {
      kind: 'image', id: 's3', x: 40, y: 50, width: 20, height: 30, orientation: { quarter_turns: 1, reflected: true },
      crop: structuredClone(crop),
    }
    const before = structuredClone(image)
    const moved = translatedImageLayout(image, { x: 12, y: -5 })
    assert.deepEqual(moved, {
      kind: 'image', id: 's3', x: 52, y: 45, width: 20, height: 30, orientation: { quarter_turns: 1, reflected: true }, crop,
    })
    assert.deepEqual(image, before)
  })
}

test('imageCropPaint names a rectangle of the stored PNG in its pixels, and null for the whole PNG', () => {
  const cropped = {
    kind: 'image', id: 's3', x: 40, y: 50, width: 20, height: 30, orientation: { quarter_turns: 0, reflected: false },
    crop: { x: 1, y: 0, width: 2, height: 1 },
  }
  assert.deepEqual(imageCropPaint(cropped, PNG_WIDTH, PNG_HEIGHT), { viewBox: '1 0 2 1', pixelWidth: 4, pixelHeight: 2 })
  assert.equal(imageCropPaint({ ...cropped, crop: null }, PNG_WIDTH, PNG_HEIGHT), null)
})

for (const orientation of ORIENTATIONS) {
  test(`imagePaint paints the displayed box whether or not the image is cropped: ${label(orientation)}`, () => {
    const box = { kind: 'image', id: 's3', x: 10, y: 20, width: 30, height: 40, orientation: structuredClone(orientation), crop: null }
    assert.deepEqual(imagePaint({ ...box, crop: { x: 1, y: 0, width: 2, height: 1 } }), imagePaint(box))
  })
}

/** A number rounded to the hundredth, the precision of the numbers that the drawing writes (`number` in svg/writer.rs). */
function toHundredth(value) {
  const rounded = Math.round(value * 100) / 100
  return rounded === 0 ? 0 : rounded
}

/** A paint with each number rounded to the hundredth, so that it compares with the golden's numbers. */
function paintToHundredth(paint) {
  return {
    x: toHundredth(paint.x),
    y: toHundredth(paint.y),
    width: toHundredth(paint.width),
    height: toHundredth(paint.height),
    matrix: paint.matrix === null ? null : paint.matrix.map(toHundredth),
  }
}

/** The text of a Rust golden in the SVG fixtures directory, written by the crop golden test in crates/application. */
function goldenText(name) {
  try {
    return readFileSync(new URL(`../crates/application/tests/fixtures/svg/${name}`, import.meta.url), 'utf8')
  } catch (error) {
    throw new Error(`the crop golden ${name} is missing from the SVG fixtures`, { cause: error })
  }
}

/** The six numbers of an SVG transform such as `matrix(0 1 -1 0 40 20)`. */
function matrixNumbers(transform) {
  const match = /^matrix\((.*)\)$/.exec(transform)
  assert.notEqual(match, null, `${transform} is not an SVG matrix`)
  return match[1].trim().split(/\s+/).map(Number)
}

/** The attributes of one SVG start tag, by name. */
function attributesOf(text) {
  return Object.fromEntries([...text.matchAll(/([\w:-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]))
}

/** The rectangle and matrix of an SVG element, in the shape that `imagePaint` returns. */
function paintOf(attributes, transform) {
  return {
    x: Number(attributes.x),
    y: Number(attributes.y),
    width: Number(attributes.width),
    height: Number(attributes.height),
    matrix: transform === undefined ? null : matrixNumbers(transform),
  }
}

/**
 * One golden image, as the paint and the crop that `imagePaint` and `imageCropPaint` must return for it. A cropped image is an
 * `svg` viewport (its `viewBox` is the crop) holding the `image` at its pixel size, inside an optional `g` with the matrix.
 * Any other image is a single `image` element that carries its own transform.
 */
function goldenImage(attributes, ancestors) {
  const viewport = ancestors.at(-1)
  if (viewport?.name !== 'svg' || ancestors.length < 2) {
    return { paint: paintOf(attributes, attributes.transform), crop: null }
  }
  const wrapper = ancestors.at(-2)
  const matrix = wrapper?.name === 'g' ? wrapper.attributes.transform : undefined
  return {
    paint: paintOf(viewport.attributes, matrix),
    crop: { viewBox: viewport.attributes.viewBox, pixelWidth: Number(attributes.width), pixelHeight: Number(attributes.height) },
  }
}

/** The images of a golden SVG in document order, read from its start and end tags. */
function goldenImages(svg) {
  const ancestors = []
  const images = []
  for (const [, closing, name, attributeText, selfClosing] of svg.matchAll(/<(\/?)([A-Za-z][\w:-]*)((?:\s[^<>]*?)?)(\/?)>/g)) {
    if (closing) {
      ancestors.pop()
      continue
    }
    const attributes = attributesOf(attributeText)
    if (name === 'image') images.push(goldenImage(attributes, ancestors))
    if (!selfClosing) ancestors.push({ name, attributes })
  }
  return images
}

test('imagePaint and imageCropPaint reproduce each image of the Rust crop golden in every orientation', () => {
  const entries = JSON.parse(goldenText('image-crops-layout.json'))
  assert.ok(Array.isArray(entries), 'the golden layout is a list of paint-list entries')
  const scene = readRenderScene(sceneReply(entries), DOCUMENT_ID)
  assert.notEqual(scene, null, 'the golden entries read as chemifree-scene-10 layout entries')
  const images = scene.objects.filter((object) => object.kind === 'image')
  assert.deepEqual(orientationKeys(images), ORIENTATIONS.map(keyOf).sort())
  assert.ok(images.some((image) => image.crop !== null), 'the golden crops some of its images')
  const golden = goldenImages(goldenText('image-crops.svg'))
  assert.equal(golden.length, images.length, 'the golden SVG has one image per layout image')
  for (const [index, image] of images.entries()) {
    assert.deepEqual(
      { id: image.id, paint: paintToHundredth(imagePaint(image)) },
      { id: image.id, paint: golden[index].paint },
    )
    assert.deepEqual(
      { id: image.id, crop: imageCropPaint(image, PNG_WIDTH, PNG_HEIGHT) },
      { id: image.id, crop: golden[index].crop },
    )
  }
})

test('set_image_crop is a restart-refused in-place edit', () => {
  assert.equal(RESTART_REFUSED_OPS.has('set_image_crop'), true)
})

test('set_image_crop names its object, so the gesture lapses when that object is gone', () => {
  const document = sceneCutSource().document
  const onExisting = { op: 'set_image_crop', object: 's6', crop: CROP }
  assert.deepEqual(stillApplicable([onExisting], document), [onExisting])
  assert.equal(stillApplicable([{ op: 'set_image_crop', object: 'missing', crop: null }], document), null)
})

const { IMAGE_CROP_MESSAGE, cropFromInsets, imageCropCommands, imageCropUnchanged, insetsOf, parseCropInset } = await import('../apps/web/src/editor/image-crop-edit.ts')

test('crop form message is the exact text', () => {
  assert.equal(IMAGE_CROP_MESSAGE, 'Enter whole pixels; at least 1 px must remain in each direction.')
})

/** Text that the crop form reads as a whole number of pixels, with that number. */
const PARSED_INSETS = [
  { name: '0', text: '0', value: 0 },
  { name: '3', text: '3', value: 3 },
  { name: 'surrounding spaces', text: ' 2 ', value: 2 },
  { name: 'leading zeros', text: '007', value: 7 },
]

for (const { name, text, value } of PARSED_INSETS) {
  test(`parseCropInset reads ${name}`, () => {
    assert.equal(parseCropInset(text), value)
  })
}

/** Text that the crop form does not read as a whole number of pixels: each one is null, never 0. */
const REFUSED_INSETS = [
  { name: 'blank', text: '' },
  { name: 'spaces', text: '   ' },
  { name: '1.5', text: '1.5' },
  { name: '1.0', text: '1.0' },
  { name: '-1', text: '-1' },
  { name: '+1', text: '+1' },
  { name: '1e2', text: '1e2' },
  { name: '0x10', text: '0x10' },
  { name: 'abc', text: 'abc' },
  { name: '1 2', text: '1 2' },
]

for (const { name, text } of REFUSED_INSETS) {
  test(`parseCropInset refuses ${name}`, () => {
    assert.equal(parseCropInset(text), null)
  })
}

/** The object with `id` in a document; a missing object fails the test. */
function objectWithId(document, id) {
  const object = document.scene.objects.find((candidate) => candidate.id === id)
  assert.ok(object, `the document has the ${id} object`)
  return object
}

/** The document of the snapshot that `edit` makes, and its s6 image as the document holds it. */
function snapshotOf(edit) {
  const document = imageSnapshot(edit).document
  return { document, image: objectWithId(document, 's6') }
}

test('insetsOf: null crop gives four zeros', () => {
  assert.deepEqual(insetsOf(snapshotOf(withCrop(null)).image), { left: 0, top: 0, right: 0, bottom: 0 })
})

/** Stored crops of the 4 x 2 PNG, with the insets that they read as in original PNG pixels. */
const INSETS_OF_CROPS = [
  { name: 'an inner rectangle', crop: CROP, insets: { left: 1, top: 0, right: 1, bottom: 1 } },
  {
    name: 'a rectangle touching the right and bottom edges',
    crop: { x: 2, y: 0, width: 2, height: 2 },
    insets: { left: 2, top: 0, right: 0, bottom: 0 },
  },
]

for (const { name, crop, insets } of INSETS_OF_CROPS) {
  test(`insetsOf reads ${name}`, () => {
    assert.deepEqual(insetsOf(snapshotOf(withCrop(crop)).image), insets)
  })
}

for (const orientation of ORIENTATIONS) {
  test(`insets are original PNG edges whatever the orientation: ${label(orientation)}`, () => {
    const { image } = snapshotOf((object) => {
      withCrop(CROP)(object)
      object.orientation = structuredClone(orientation)
    })
    const insets = insetsOf(image)
    assert.deepEqual(insets, { left: 1, top: 0, right: 1, bottom: 1 })
    assert.deepEqual(cropFromInsets(image, insets), CROP)
  })
}

for (const { name, crop } of ACCEPTED_CROPS) {
  test(`cropFromInsets gives back the stored crop: ${name}`, () => {
    const { image } = snapshotOf(withCrop(crop))
    assert.deepEqual(cropFromInsets(image, insetsOf(image)), crop)
  })
}

/** Insets of the 4 x 2 PNG and the crop that keeps them; all zero keeps the whole PNG, which is stored as null. */
const CROPS_FROM_INSETS = [
  { name: 'all zero -> null', insets: { left: 0, top: 0, right: 0, bottom: 0 }, crop: null },
  { name: 'one pixel from the left and one from the right', insets: { left: 1, top: 0, right: 1, bottom: 0 }, crop: { x: 1, y: 0, width: 2, height: 2 } },
  { name: 'one pixel from the top', insets: { left: 0, top: 1, right: 0, bottom: 0 }, crop: { x: 0, y: 1, width: 4, height: 1 } },
  { name: 'three from the left and one from the top', insets: { left: 3, top: 1, right: 0, bottom: 0 }, crop: { x: 3, y: 1, width: 1, height: 1 } },
  { name: 'three from the right and one from the bottom', insets: { left: 0, top: 0, right: 3, bottom: 1 }, crop: { x: 0, y: 0, width: 1, height: 1 } },
]

for (const { name, insets, crop } of CROPS_FROM_INSETS) {
  test(`cropFromInsets: ${name}`, () => {
    assert.deepEqual(cropFromInsets({ pixel_width: PNG_WIDTH, pixel_height: PNG_HEIGHT }, insets), crop)
  })
}

/** Insets that the crop form refuses with undefined: a crop that keeps no pixel, a negative, a fraction or NaN. */
const INVALID_INSETS = [
  { name: 'left + right = width', insets: { left: 2, top: 0, right: 2, bottom: 0 } },
  { name: 'top + bottom = height', insets: { left: 0, top: 1, right: 0, bottom: 1 } },
  { name: 'left past the width', insets: { left: 5, top: 0, right: 0, bottom: 0 } },
  { name: 'negative left', insets: { left: -1, top: 0, right: 0, bottom: 0 } },
  { name: 'left 1.5', insets: { left: 1.5, top: 0, right: 0, bottom: 0 } },
  { name: 'NaN top', insets: { left: 0, top: Number.NaN, right: 0, bottom: 0 } },
]

for (const { name, insets } of INVALID_INSETS) {
  test(`cropFromInsets refuses ${name}`, () => {
    assert.equal(cropFromInsets({ pixel_width: PNG_WIDTH, pixel_height: PNG_HEIGHT }, insets), undefined)
  })
}

/** A stored crop and an edited crop, with whether the edit leaves the stored crop unchanged. */
const UNCHANGED_CASES = [
  { name: 'null on the whole PNG', stored: null, crop: null, unchanged: true },
  { name: 'a crop with its fields in another order', stored: CROP, crop: { height: 1, width: 2, y: 0, x: 1 }, unchanged: true },
  { name: 'a crop on the whole PNG', stored: null, crop: CROP, unchanged: false },
  { name: 'null on a crop', stored: CROP, crop: null, unchanged: false },
  { name: 'a crop with another height', stored: CROP, crop: { x: 1, y: 0, width: 2, height: 2 }, unchanged: false },
]

for (const { name, stored, crop, unchanged } of UNCHANGED_CASES) {
  test(`imageCropUnchanged compares field by field: ${name}`, () => {
    assert.equal(imageCropUnchanged({ crop: stored }, crop), unchanged)
  })
}

/** The press-time capture of a crop edit to `crop` on the s6 image of the snapshot that `snapshotEdit` makes. */
function pressedCropEdit(snapshotEdit, crop) {
  const { document, image } = snapshotOf(snapshotEdit)
  return { document, edit: { documentId: document.id, revision: document.revision, image, crop } }
}

/** A crop that is neither the stored CROP nor the whole PNG, and that fits the 4 x 2 PNG. */
const NEW_CROP = { x: 1, y: 0, width: 2, height: 2 }

test('imageCropCommands sends one set_image_crop for a new crop', () => {
  const { document, edit } = pressedCropEdit(withCrop(null), NEW_CROP)
  assert.deepEqual(imageCropCommands(document, edit), [{ op: 'set_image_crop', object: 's6', crop: NEW_CROP }])
})

test('Remove crop sends crop null', () => {
  const { document, edit } = pressedCropEdit(withCrop(CROP), null)
  const commands = imageCropCommands(document, edit)
  assert.deepEqual(commands, [{ op: 'set_image_crop', object: 's6', crop: null }])
  assert.equal(Object.hasOwn(commands[0], 'crop'), true)
})

/** Crop edits that set the stored crop again: each one sends nothing. */
const UNCHANGED_EDITS = [
  { name: 'null on the whole PNG', stored: null, crop: null },
  { name: 'a copy of the stored crop', stored: CROP, crop: { ...CROP } },
]

for (const { name, stored, crop } of UNCHANGED_EDITS) {
  test(`unchanged crop sends nothing: ${name}`, () => {
    const { document, edit } = pressedCropEdit(withCrop(stored), crop)
    assert.equal(imageCropCommands(document, edit), null)
  })
}

/** Changes made after the press, each of which makes the captured crop edit stale. */
const STALE_CHANGES = [
  { name: 'the revision moved', change: (document) => { document.revision += 1 } },
  { name: 'another document', change: (document) => { document.id = 'other' } },
  {
    name: 'the image was deleted',
    change: (document) => { document.scene.objects = document.scene.objects.filter((object) => object.id !== 's6') },
  },
  {
    name: 'the object is no longer an image',
    change: (document) => {
      const graphic = { kind: 'graphic', id: 's6', parent: 's4', shape: 'line', points: [{ x: 1, y: 2 }, { x: 31, y: 2 }] }
      document.scene.objects = document.scene.objects.map((object) => (object.id === 's6' ? graphic : object))
    },
  },
  { name: 'the image moved', change: (document) => { objectWithId(document, 's6').origin.x += 1 } },
]

for (const { name, change } of STALE_CHANGES) {
  test(`imageCropCommands sends nothing when ${name}`, () => {
    const { document, edit } = pressedCropEdit(withCrop(null), NEW_CROP)
    assert.notEqual(imageCropCommands(document, edit), null)
    const changed = structuredClone(document)
    change(changed)
    assert.equal(imageCropCommands(changed, edit), null)
  })
}

/** Crops that the crop form must not send: outside the PNG, the whole PNG (stored as null) and with no width. */
const INVALID_EDIT_CROPS = [
  { name: 'out of bounds', crop: { x: 3, y: 0, width: 2, height: 1 } },
  { name: 'the whole PNG', crop: { x: 0, y: 0, width: 4, height: 2 } },
  { name: 'zero width', crop: { x: 0, y: 0, width: 0, height: 1 } },
]

for (const { name, crop } of INVALID_EDIT_CROPS) {
  test(`imageCropCommands sends nothing for a crop that is ${name}`, () => {
    const { document, edit } = pressedCropEdit(withCrop(null), crop)
    assert.equal(imageCropCommands(document, edit), null)
  })
}
