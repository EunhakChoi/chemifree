// Checks the web's reading and drawing of arrows (P36 S1): the snapshot reader's `arrow` on a graphic, the render.scene
// reader's `open_head` marks, and the local graphicMarks that paints an arrow while its endpoints are dragged. The
// expected ink is written out from the arrow geometry, not computed by graphicMarks. Heads are 6 pt long and 3 pt
// half-wide; equilibrium shafts lie 1.5 pt either side of the line; retrosynthetic shafts lie 2 pt either side, stop
// 2.4 pt short of the tip and meet a 5 pt half-wide open chevron. A head's points are its tip and then its other two
// points in layout order: a full head is [tip, right, left], a half head is [tip, side corner, axis point], and an open
// head is [right, tip, left].
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { SCENE_MODEL, isDocumentResponse, readRenderScene } = await import('../apps/web/src/lib/document-contract.ts')
const { graphicMarks } = await import('../apps/web/src/editor/graphic-marks.ts')

const NON_SINGLE_VARIANTS = ['equilibrium', 'retrosynthetic', 'resonance']
const SINGLE_END_HEAD = { start: 'none', end: 'full', variant: 'single' }
const twoPoints = () => [{ x: 1, y: 12 }, { x: 31, y: 12 }]
const fourPoints = () => [{ x: 1, y: 12 }, { x: 11, y: 12 }, { x: 21, y: 12 }, { x: 31, y: 12 }]

/** The scene-cut reply with its arrow graphic s5 replaced by `graphic`; the reply has an arrow key only if `graphic` does. */
function replyWith(graphic) {
  const reply = sceneCutSource()
  const objects = reply.document.scene.objects
  objects[objects.findIndex((object) => object.id === 's5')] = { kind: 'graphic', id: 's5', parent: 's4', ...graphic }
  return reply
}

const ACCEPTED = [
  ['a line without an arrow key', { shape: 'line', points: twoPoints() }],
  ['an arrow without an arrow key', { shape: 'arrow', points: twoPoints() }],
  ['an arrow with a null arrow', { shape: 'arrow', points: twoPoints(), arrow: null }],
  ['an arrow with a half head and an open head', { shape: 'arrow', points: twoPoints(), arrow: { start: 'half_left', end: 'open', variant: 'single' } }],
  ['an arrow with the equilibrium variant and no heads', { shape: 'arrow', points: twoPoints(), arrow: { start: 'none', end: 'none', variant: 'equilibrium' } }],
  ['a spline with heads at both ends', { shape: 'spline', points: fourPoints(), arrow: { start: 'full', end: 'half_right', variant: 'single' } }],
]

const REFUSED = [
  ['an arrow with a head that the model does not list', { shape: 'arrow', points: twoPoints(), arrow: { start: 'double', end: 'none', variant: 'single' } }],
  ['an arrow without a variant and with an end head', { shape: 'arrow', points: twoPoints(), arrow: { start: 'none', end: 'full' } }],
  ['an arrow without a variant and with no heads', { shape: 'arrow', points: twoPoints(), arrow: { start: 'none', end: 'none' } }],
  ['an arrow with an extra key', { shape: 'arrow', points: twoPoints(), arrow: { ...SINGLE_END_HEAD, role: 'reactant' } }],
  ['an arrow given as a string', { shape: 'arrow', points: twoPoints(), arrow: 'full' }],
  ['an equilibrium arrow with a start head', { shape: 'arrow', points: twoPoints(), arrow: { start: 'full', end: 'none', variant: 'equilibrium' } }],
  ...NON_SINGLE_VARIANTS.map((variant) => [
    `an arrow with the ${variant} variant and an end head`,
    { shape: 'arrow', points: twoPoints(), arrow: { start: 'none', end: 'half_left', variant } },
  ]),
  ...['line', 'rectangle', 'ellipse'].map((shape) => [
    `a ${shape} with a non-null arrow`,
    { shape, points: twoPoints(), arrow: SINGLE_END_HEAD },
  ]),
  ...NON_SINGLE_VARIANTS.map((variant) => [
    `a spline with the ${variant} variant`,
    { shape: 'spline', points: fourPoints(), arrow: { start: 'none', end: 'none', variant } },
  ]),
]

for (const [name, graphic] of ACCEPTED) {
  test(`the snapshot reader accepts ${name}`, () => {
    assert.equal(isDocumentResponse(replyWith(graphic)), true)
  })
}

for (const [name, graphic] of REFUSED) {
  test(`the snapshot reader refuses ${name}`, () => {
    assert.equal(isDocumentResponse(replyWith(graphic)), false)
  })
}

/** A render.scene reply for the document `drawing` at revision 3 whose only paint-list entry is graphic s5 with `marks`. */
function renderReply(marks) {
  return {
    envelope: 'operation_result', contract: 1, request_id: 'r1', operation: 'render.scene', profile: 'preserve-semantics',
    document_revision: 3, model_id: 'chemifree-scene-10', outcome: 'ok', diagnostics: [], loss_report: [],
    result: {
      model: 'chemifree-scene-10', font_table: 'font-table', view_box: { x: 0, y: 0, width: 100, height: 80 },
      snapshot: { document_id: 'drawing', revision: 3 },
      layout: { table: 'atoms', instances: [], objects: [{ kind: 'graphic', id: 's5', width: 1.2, marks, style: null }] },
      not_laid_out: [], pages: null,
    },
  }
}

const openHeadPoints = () => [{ x: -3, y: 14 }, { x: 0, y: 20 }, { x: 3, y: 14 }]

test('readRenderScene names the chemifree-scene-10 model and keeps an open head as its three points in order', () => {
  assert.equal(SCENE_MODEL, 'chemifree-scene-10')
  const scene = readRenderScene(renderReply([{ shape: 'open_head', points: openHeadPoints() }]), 'drawing')
  assert.notEqual(scene, null)
  assert.deepEqual(scene.objects, [{ kind: 'graphic', id: 's5', width: 1.2, marks: [{ shape: 'open_head', points: openHeadPoints() }], style: null }])
})

const MALFORMED_OPEN_HEADS = [
  ['no points', []],
  ['one point', [{ x: 0, y: 20 }]],
  ['two points', [{ x: -3, y: 14 }, { x: 0, y: 20 }]],
  ['four points', [{ x: -3, y: 14 }, { x: 0, y: 20 }, { x: 3, y: 14 }, { x: 0, y: 0 }]],
  ['a NaN coordinate', [{ x: -3, y: 14 }, { x: 0, y: NaN }, { x: 3, y: 14 }]],
  ['an infinite coordinate', [{ x: -3, y: 14 }, { x: Infinity, y: 20 }, { x: 3, y: 14 }]],
  ['a string coordinate', [{ x: -3, y: 14 }, { x: '0', y: 20 }, { x: 3, y: 14 }]],
  ['a missing coordinate', [{ x: -3, y: 14 }, { x: 0 }, { x: 3, y: 14 }]],
]

for (const [name, points] of MALFORMED_OPEN_HEADS) {
  test(`readRenderScene refuses an open head with ${name}`, () => {
    assert.equal(readRenderScene(renderReply([{ shape: 'open_head', points }]), 'drawing'), null)
  })
}

/** A point from its `[x, y]` pair. */
const pt = ([x, y]) => ({ x, y })
/** Expected ink: a shaft, a filled head, an open head, a cubic and a rectangle, with points given as `[x, y]` pairs. */
const shaft = ([x1, y1], [x2, y2]) => ({ shape: 'line', x1, y1, x2, y2 })
const head = (tip, corner, other) => ({ shape: 'head', points: [pt(tip), pt(corner), pt(other)] })
const openHead = (right, tip, left) => ({ shape: 'open_head', points: [pt(right), pt(tip), pt(left)] })
const cubic = (...points) => ({ shape: 'cubic', points: points.map(pt) })
const rect = (x, y, width, height) => ({ shape: 'rect', x, y, width, height })

/** A graphic of `shape` through the `[x, y]` pairs, with its stored `arrow`; the arrow key is absent when `arrow` is undefined. */
function graphicOf(shape, pairs, arrow) {
  const graphic = { kind: 'graphic', id: 'g1', parent: null, shape, points: pairs.map(pt), line_width_pt: null }
  if (arrow !== undefined) graphic.arrow = arrow
  return graphic
}

/** The value with every number rounded to 1e-9 pt and negative zero made positive, so that equal ink compares equal. */
function inkOf(value) {
  if (typeof value === 'number') return Math.round(value * 1e9) / 1e9 + 0
  if (Array.isArray(value)) return value.map(inkOf)
  if (value !== null && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, inkOf(item)]))
  return value
}

const UP = [[0, 0], [0, 20]]
const ZERO_LENGTH = [[5, 5], [5, 5]]
const STRAIGHT_SPLINE = [[0, 0], [0, 10], [0, 20], [0, 30]]

/*
 * Each row is a graphic at document width 1 with its expected marks in paint order. The arrow rows use the vertical arrow
 * UP, whose unit direction is (0, 1); the start heads point along (0, -1) and the end heads along (0, 1).
 */
const INK = [
  ['a null arrow, which has a full head at its end', graphicOf('arrow', UP, null), [shaft([0, 0], [0, 20]), head([0, 20], [-3, 14], [3, 14])]],
  ['an arrow without an arrow key, which has a full head at its end', graphicOf('arrow', UP), [shaft([0, 0], [0, 20]), head([0, 20], [-3, 14], [3, 14])]],
  ['a single arrow with full heads at both ends', graphicOf('arrow', UP, { start: 'full', end: 'full', variant: 'single' }), [shaft([0, 0], [0, 20]), head([0, 0], [3, 6], [-3, 6]), head([0, 20], [-3, 14], [3, 14])]],
  ['a single arrow with half heads', graphicOf('arrow', UP, { start: 'half_left', end: 'half_right', variant: 'single' }), [shaft([0, 0], [0, 20]), head([0, 0], [-3, 6], [0, 6]), head([0, 20], [-3, 14], [0, 14])]],
  ['a single arrow with open heads', graphicOf('arrow', UP, { start: 'open', end: 'open', variant: 'single' }), [shaft([0, 0], [0, 20]), openHead([3, 6], [0, 0], [-3, 6]), openHead([-3, 14], [0, 20], [3, 14])]],
  ['a single arrow without heads', graphicOf('arrow', UP, { start: 'none', end: 'none', variant: 'single' }), [shaft([0, 0], [0, 20])]],
  ['a diagonal single arrow with a half right head at its end', graphicOf('arrow', [[0, 0], [3, 4]], { start: 'none', end: 'half_right', variant: 'single' }), [shaft([0, 0], [3, 4]), head([3, 4], [-3, 1], [-0.6, -0.8])]],
  ['a resonance arrow', graphicOf('arrow', UP, { start: 'none', end: 'none', variant: 'resonance' }), [shaft([0, 0], [0, 20]), head([0, 0], [3, 6], [-3, 6]), head([0, 20], [-3, 14], [3, 14])]],
  ['an equilibrium arrow', graphicOf('arrow', UP, { start: 'none', end: 'none', variant: 'equilibrium' }), [shaft([1.5, 0], [1.5, 20]), head([1.5, 20], [4.5, 14], [1.5, 14]), shaft([-1.5, 0], [-1.5, 20]), head([-1.5, 0], [-4.5, 6], [-1.5, 6])]],
  ['a retrosynthetic arrow', graphicOf('arrow', UP, { start: 'none', end: 'none', variant: 'retrosynthetic' }), [shaft([2, 0], [2, 17.6]), shaft([-2, 0], [-2, 17.6]), openHead([-5, 14], [0, 20], [5, 14])]],
  ['a zero-length arrow without a style', graphicOf('arrow', ZERO_LENGTH, null), [shaft([5, 5], [5, 5])]],
  ['a zero-length single arrow with full heads', graphicOf('arrow', ZERO_LENGTH, { start: 'full', end: 'full', variant: 'single' }), [shaft([5, 5], [5, 5])]],
  ['a zero-length equilibrium arrow', graphicOf('arrow', ZERO_LENGTH, { start: 'none', end: 'none', variant: 'equilibrium' }), [shaft([5, 5], [5, 5])]],
  ['a spline without an arrow', graphicOf('spline', STRAIGHT_SPLINE, null), [cubic([0, 0], [0, 10], [0, 20], [0, 30])]],
  ['a straight spline with full heads at both ends', graphicOf('spline', STRAIGHT_SPLINE, { start: 'full', end: 'full', variant: 'single' }), [cubic([0, 0], [0, 10], [0, 20], [0, 30]), head([0, 0], [3, 6], [-3, 6]), head([0, 30], [-3, 24], [3, 24])]],
  ['a spline whose start falls back to its second control point', graphicOf('spline', [[0, 0], [0, 0], [3, 4], [6, 0]], { start: 'half_right', end: 'open', variant: 'single' }), [cubic([0, 0], [0, 0], [3, 4], [6, 0]), head([0, 0], [6, 3], [3.6, 4.8]), openHead([4.8, 6.6], [6, 0], [0, 3])]],
  ['a spline whose start falls back to its far end', graphicOf('spline', [[0, 0], [0, 0], [0, 0], [6, 8]], { start: 'full', end: 'none', variant: 'single' }), [cubic([0, 0], [0, 0], [0, 0], [6, 8]), head([0, 0], [6, 3], [1.2, 6.6])]],
  ['a spline whose end falls back to its first control point', graphicOf('spline', [[0, 0], [6, 0], [6, 8], [6, 8]], { start: 'none', end: 'full', variant: 'single' }), [cubic([0, 0], [6, 0], [6, 8], [6, 8]), head([6, 8], [3, 2], [9, 2])]],
  ['a spline whose end falls back to its start', graphicOf('spline', [[0, 0], [6, 8], [6, 8], [6, 8]], { start: 'none', end: 'full', variant: 'single' }), [cubic([0, 0], [6, 8], [6, 8], [6, 8]), head([6, 8], [0, 5], [4.8, 1.4])]],
  ['a spline whose end direction comes from its second control point first', graphicOf('spline', [[0, 0], [6, 6], [3, 4], [6, 0]], { start: 'none', end: 'full', variant: 'single' }), [cubic([0, 0], [6, 6], [3, 4], [6, 0]), head([6, 0], [4.8, 6.6], [0, 3])]],
  ['a spline with all four points at one place', graphicOf('spline', [[4, 4], [4, 4], [4, 4], [4, 4]], { start: 'full', end: 'full', variant: 'single' }), [cubic([4, 4], [4, 4], [4, 4], [4, 4])]],
  ['a rectangle that ignores a stored arrow', graphicOf('rectangle', [[50, 0], [80, 30]], { start: 'full', end: 'full', variant: 'single' }), [rect(50, 0, 30, 30)]],
]

for (const [name, object, marks] of INK) {
  test(`graphicMarks draws ${name} as the scene layout does`, () => {
    assert.deepStrictEqual(inkOf(graphicMarks(object, 1)), inkOf({ width: 1, marks }))
  })
}

test('an endpoint drag previews the stored arrow at the dragged points', () => {
  const stored = graphicOf('arrow', [[10, 10], [30, 10]], { start: 'none', end: 'half_right', variant: 'single' })
  const dragged = { ...stored, points: [pt([0, 0]), pt([0, 20])] }
  assert.deepStrictEqual(inkOf(graphicMarks(dragged, 1)), inkOf({ width: 1, marks: [shaft([0, 0], [0, 20]), head([0, 20], [-3, 14], [0, 14])] }))
})

const { effectiveArrowStyle, graphicArrowCommands, withArrowVariant } = await import('../apps/web/src/editor/graphic-arrow.ts')

/** The scene-cut document with its arrow graphic s5 replaced by `graphic`, for the arrow form's command builder. */
function documentWith(graphic) {
  return replyWith(graphic).document
}

test('the arrow form starts from the appearance a null arrow draws', () => {
  assert.deepStrictEqual(effectiveArrowStyle({ shape: 'arrow', arrow: null }), { start: 'none', end: 'full', variant: 'single' })
  assert.deepStrictEqual(effectiveArrowStyle({ shape: 'spline' }), { start: 'none', end: 'none', variant: 'single' })
  assert.deepStrictEqual(effectiveArrowStyle({ shape: 'arrow', arrow: { start: 'open', end: 'none', variant: 'single' } }), { start: 'open', end: 'none', variant: 'single' })
})

test('choosing a non-single variant clears both heads and single keeps them', () => {
  const style = { start: 'open', end: 'full', variant: 'single' }
  for (const variant of NON_SINGLE_VARIANTS) assert.deepStrictEqual(withArrowVariant(style, variant), { start: 'none', end: 'none', variant })
  assert.deepStrictEqual(withArrowVariant({ start: 'none', end: 'none', variant: 'resonance' }, 'single'), { start: 'none', end: 'none', variant: 'single' })
})

test('arrow commands send only a changed valid arrow to the press-time arrow or spline', () => {
  const graphic = { kind: 'graphic', id: 's5', parent: 's4', shape: 'arrow', points: twoPoints(), arrow: null }
  const document = documentWith(graphic)
  const edit = { documentId: document.id, revision: document.revision, graphic, arrow: SINGLE_END_HEAD }
  assert.deepStrictEqual(graphicArrowCommands(document, edit), [{ op: 'set_graphic_arrow', object: 's5', arrow: SINGLE_END_HEAD }],
    'an explicit arrow equal to the default appearance is still recorded')
  assert.equal(graphicArrowCommands(document, { ...edit, arrow: null }), null, 'null over null is unchanged')
  assert.equal(graphicArrowCommands(document, { ...edit, revision: document.revision + 1 }), null, 'stale revision')
  assert.equal(graphicArrowCommands(document, { ...edit, documentId: 'other' }), null, 'other document')
  assert.equal(graphicArrowCommands(document, { ...edit, graphic: { ...graphic, points: fourPoints().slice(0, 2).reverse() } }), null, 'stale graphic')
  assert.equal(graphicArrowCommands(document, { ...edit, arrow: { start: 'full', end: 'none', variant: 'equilibrium' } }), null, 'a non-single variant with a head is never sent')

  const styled = { ...graphic, arrow: { start: 'none', end: 'none', variant: 'resonance' } }
  const styledDocument = documentWith(styled)
  const styledEdit = { documentId: styledDocument.id, revision: styledDocument.revision, graphic: styled }
  assert.deepStrictEqual(graphicArrowCommands(styledDocument, { ...styledEdit, arrow: null }), [{ op: 'set_graphic_arrow', object: 's5', arrow: null }])
  assert.equal(graphicArrowCommands(styledDocument, { ...styledEdit, arrow: { start: 'none', end: 'none', variant: 'resonance' } }), null, 'an equal arrow is unchanged')

  const spline = { kind: 'graphic', id: 's5', parent: 's4', shape: 'spline', points: fourPoints(), arrow: null }
  const splineDocument = documentWith(spline)
  const splineEdit = { documentId: splineDocument.id, revision: splineDocument.revision, graphic: spline }
  assert.deepStrictEqual(graphicArrowCommands(splineDocument, { ...splineEdit, arrow: { start: 'full', end: 'open', variant: 'single' } }), [{ op: 'set_graphic_arrow', object: 's5', arrow: { start: 'full', end: 'open', variant: 'single' } }])
  assert.equal(graphicArrowCommands(splineDocument, { ...splineEdit, arrow: { start: 'none', end: 'none', variant: 'resonance' } }), null, 'a spline is single only')

  const line = { kind: 'graphic', id: 's5', parent: 's4', shape: 'line', points: twoPoints(), arrow: null }
  const lineDocument = documentWith(line)
  assert.equal(graphicArrowCommands(lineDocument, { documentId: lineDocument.id, revision: lineDocument.revision, graphic: line, arrow: SINGLE_END_HEAD }), null, 'a line takes no arrow')
})
