// Checks the web's reading of graphic styles (P36 S2a): the validator that the snapshot reader and the scene clipboard
// share, the chemifree-scene-10 render.scene reader, the dash numbers of graphicDashPaint, the clipboard v7 and v8
// profiles, and the moved and preview layouts, which keep a stored style and draw the same geometry without one.
// Expected values are written out here, not computed by the code under test.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { SCENE_MODEL, isDocumentResponse, readRenderScene } = await import('../apps/web/src/lib/document-contract.ts')
const { isGraphicStyleFor } = await import('../apps/web/src/lib/document-contract/readers.ts')
const { sceneClipboardCopyMatches, sceneClipboardGraphicStyles } = await import('../apps/web/src/lib/scene-clipboard-contract.ts')
const { graphicDashPaint, translatedGraphicLayout } = await import('../apps/web/src/editor/scene-layout.ts')
const { graphicMarks } = await import('../apps/web/src/editor/graphic-marks.ts')

const twoPoints = () => [{ x: 1, y: 12 }, { x: 31, y: 12 }]
const threePoints = () => [{ x: 0, y: 0 }, { x: 30, y: 0 }, { x: 15, y: 20 }]
const fourPoints = () => [{ x: 1, y: 12 }, { x: 11, y: 12 }, { x: 21, y: 12 }, { x: 31, y: 12 }]
/** A fresh point list for each shape: two for lines, arrows, rectangles and ellipses, three for polygons, four for splines. */
const POINTS = { line: twoPoints, arrow: twoPoints, rectangle: twoPoints, ellipse: twoPoints, polygon: threePoints, spline: fourPoints }
const SHAPES = Object.keys(POINTS)
const LINE_MARK = () => ({ shape: 'line', x1: 0, y1: 0, x2: 0, y2: 20 })

/** The scene-cut reply with its graphic s5 replaced by `graphic`, which states only the keys it names. */
function replyWith(graphic) {
  const reply = sceneCutSource()
  const objects = reply.document.scene.objects
  objects[objects.findIndex((object) => object.id === 's5')] = { kind: 'graphic', id: 's5', parent: 's4', ...graphic }
  return reply
}

/** The clipboard graphic s5 of `shape` with `style`; its arrow and line width are null, as every profile from v7 reads them. */
function clipboardGraphic(shape, style) {
  return { kind: 'graphic', id: 's5', shape, points: POINTS[shape](), line_width_pt: null, arrow: null, style }
}

/** Clipboard text of `version` whose forest is `graphic` alone: a root with no links, under the scene-cut settings. */
function clipboardText(version, graphic) {
  return JSON.stringify({ format: 'chemifree.clipboard', version, kind: 'graphics', settings: sceneCutSource().document.settings,
    roots: ['s5'], objects: [graphic], references: [] })
}

/** The scene-cut document whose graphic s5 is `graphic`, with no links, so that a copy of s5 carries no reference. */
function documentWith(graphic) {
  const document = replyWith(graphic).document
  document.scene.references = []
  return document
}

/** The selection of the graphic s5 alone. */
const selectionOfS5 = () => ({ objects: ['s5'], atoms: [], bonds: [] })

/*
 * Each row is a stored style on one shape and whether the shared validator, the snapshot reader and the clipboard accept
 * it. A stored style is never null here: null is the default and has its own checks below.
 */
const STYLES = [
  ['a dashed red stroke on a line', 'line', { color: '#FF0000', dash: 'dashed', fill: null }, true],
  ['a dashed red stroke on an arrow', 'arrow', { color: '#FF0000', dash: 'dashed', fill: null }, true],
  ['a dashed red stroke on a spline', 'spline', { color: '#FF0000', dash: 'dashed', fill: null }, true],
  ['a dotted green fill on a rectangle', 'rectangle', { color: null, dash: 'dotted', fill: '#00FF00' }, true],
  ['a dotted green fill on an ellipse', 'ellipse', { color: null, dash: 'dotted', fill: '#00FF00' }, true],
  ['a dotted green fill on a polygon', 'polygon', { color: null, dash: 'dotted', fill: '#00FF00' }, true],
  ['an explicit black stroke on a line', 'line', { color: '#000000', dash: 'solid', fill: null }, true],
  ['a lowercase colour', 'line', { color: '#ff0000', dash: 'solid', fill: null }, false],
  ['a three-digit colour', 'line', { color: '#ABC', dash: 'solid', fill: null }, false],
  ['an eight-digit colour', 'line', { color: '#AABBCCDD', dash: 'solid', fill: null }, false],
  ['a colour name', 'line', { color: 'black', dash: 'solid', fill: null }, false],
  ['a fill on a line', 'line', { color: null, dash: 'solid', fill: '#00FF00' }, false],
  ['a fill on an arrow', 'arrow', { color: null, dash: 'solid', fill: '#00FF00' }, false],
  ['a fill on a spline', 'spline', { color: null, dash: 'solid', fill: '#00FF00' }, false],
  ['the all-default style', 'line', { color: null, dash: 'solid', fill: null }, false],
  ['an extra key', 'line', { color: '#FF0000', dash: 'solid', fill: null, opacity: 0.5 }, false],
  ['a missing fill', 'line', { color: '#FF0000', dash: 'dashed' }, false],
  ['an unknown dash', 'line', { color: null, dash: 'dash_dot', fill: null }, false],
]

for (const [name, shape, style, accepted] of STYLES) {
  test(`the validator, the snapshot reader and the clipboard agree on a stored style: ${name}`, () => {
    assert.deepStrictEqual(
      {
        validator: isGraphicStyleFor(style, shape),
        snapshot: isDocumentResponse(replyWith({ shape, points: POINTS[shape](), style })),
        clipboard: sceneClipboardGraphicStyles(clipboardText(8, clipboardGraphic(shape, style))) !== null,
      },
      { validator: accepted, snapshot: accepted, clipboard: accepted },
    )
  })
}

for (const shape of SHAPES) {
  test(`a null style is the default for a ${shape}, in the snapshot reader and the clipboard`, () => {
    assert.deepStrictEqual(
      {
        snapshot: isDocumentResponse(replyWith({ shape, points: POINTS[shape](), style: null })),
        clipboard: sceneClipboardGraphicStyles(clipboardText(8, clipboardGraphic(shape, null))) !== null,
      },
      { snapshot: true, clipboard: true },
    )
  })
}

test('the snapshot reader accepts a graphic without a style key, as older replies have none', () => {
  assert.equal(isDocumentResponse(replyWith({ shape: 'line', points: twoPoints() })), true)
})

test('a version 7 clipboard graphic with a stored style is refused', () => {
  const graphic = { kind: 'graphic', id: 's5', shape: 'line', points: twoPoints(), line_width_pt: null, arrow: null, style: { color: '#FF0000', dash: 'dashed', fill: null } }
  assert.equal(sceneClipboardGraphicStyles(clipboardText(7, graphic)), null)
})

test('a version 7 clipboard graphic without a style key is still read', () => {
  const graphic = { kind: 'graphic', id: 's5', shape: 'line', points: twoPoints(), line_width_pt: null, arrow: null }
  assert.deepStrictEqual(sceneClipboardGraphicStyles(clipboardText(7, graphic)), [{ id: 's5', shape: 'line', lineWidth: null }])
})

test('a version 8 clipboard payload with a stored style is read', () => {
  const graphic = clipboardGraphic('rectangle', { color: null, dash: 'dotted', fill: '#00FF00' })
  assert.deepStrictEqual(sceneClipboardGraphicStyles(clipboardText(8, graphic)), [{ id: 's5', shape: 'rectangle', lineWidth: null }])
})

test('a version 8 clipboard graphic without an arrow key is refused', () => {
  const graphic = { kind: 'graphic', id: 's5', shape: 'line', points: twoPoints(), line_width_pt: null, style: { color: '#FF0000', dash: 'dashed', fill: null } }
  assert.equal(sceneClipboardGraphicStyles(clipboardText(8, graphic)), null)
})

test('a version 8 clipboard graphic without a style key is refused', () => {
  const graphic = { kind: 'graphic', id: 's5', shape: 'line', points: twoPoints(), line_width_pt: null, arrow: null }
  assert.equal(sceneClipboardGraphicStyles(clipboardText(8, graphic)), null)
})

test('a version 11 clipboard payload is refused', () => {
  assert.equal(sceneClipboardGraphicStyles(clipboardText(11, clipboardGraphic('line', { color: '#FF0000', dash: 'dashed', fill: null }))), null)
})

test('a copy of a styled graphic is a version 8 payload', () => {
  const style = { color: null, dash: 'dotted', fill: '#00FF00' }
  const document = documentWith({ kind: 'graphic', id: 's5', parent: 's4', shape: 'rectangle', points: twoPoints(), arrow: null, style })
  const text = clipboardText(8, clipboardGraphic('rectangle', style))
  assert.equal(sceneClipboardCopyMatches(text, selectionOfS5(), ['s5'], selectionOfS5(), document, document.settings), true)
})

test('the same copy relabelled as version 7 is refused', () => {
  const style = { color: null, dash: 'dotted', fill: '#00FF00' }
  const document = documentWith({ kind: 'graphic', id: 's5', parent: 's4', shape: 'rectangle', points: twoPoints(), arrow: null, style })
  const text = clipboardText(7, clipboardGraphic('rectangle', style))
  assert.equal(sceneClipboardCopyMatches(text, selectionOfS5(), ['s5'], selectionOfS5(), document, document.settings), false)
})

/** A render.scene reply of `model` at revision 3 whose paint list holds `graphic` as its only entry. */
function renderReply(model, graphic) {
  return {
    envelope: 'operation_result', contract: 1, request_id: 'r1', operation: 'render.scene', profile: 'preserve-semantics',
    document_revision: 3, model_id: model, outcome: 'ok', diagnostics: [], loss_report: [],
    result: {
      model, font_table: 'font-table', view_box: { x: 0, y: 0, width: 100, height: 80 },
      snapshot: { document_id: 'drawing', revision: 3 },
      layout: { table: 'atoms', instances: [], objects: [graphic] },
      not_laid_out: [], pages: null,
    },
  }
}

/** A graphic s5 of width 1 with one line mark and `style`, or with no style key when `style` is undefined. */
function sceneGraphic(style) {
  const graphic = { kind: 'graphic', id: 's5', width: 1, marks: [LINE_MARK()] }
  if (style !== undefined) graphic.style = style
  return graphic
}

test('chemifree-scene-10 is the model that render.scene reads', () => {
  assert.equal(SCENE_MODEL, 'chemifree-scene-10')
})

test('render.scene reads a graphic whose style is null', () => {
  const scene = readRenderScene(renderReply(SCENE_MODEL, sceneGraphic(null)), 'drawing')
  assert.notEqual(scene, null)
  assert.deepStrictEqual(scene.objects, [{ kind: 'graphic', id: 's5', width: 1, marks: [LINE_MARK()], style: null }])
})

test('render.scene reads a stored style back as it was written', () => {
  const style = { color: '#FF0000', dash: 'dashed', fill: null }
  const scene = readRenderScene(renderReply(SCENE_MODEL, sceneGraphic(style)), 'drawing')
  assert.notEqual(scene, null)
  assert.deepStrictEqual(scene.objects, [{ kind: 'graphic', id: 's5', width: 1, marks: [LINE_MARK()], style }])
})

test('render.scene refuses a graphic without a style key', () => {
  assert.equal(readRenderScene(renderReply(SCENE_MODEL, sceneGraphic(undefined)), 'drawing'), null)
})

test('render.scene refuses a chemifree-scene-6 reply even with a valid style', () => {
  assert.equal(readRenderScene(renderReply('chemifree-scene-6', sceneGraphic({ color: '#FF0000', dash: 'dashed', fill: null })), 'drawing'), null)
})

const MALFORMED_STYLES = [
  ['a lowercase colour', { color: '#ff0000', dash: 'solid', fill: null }],
  ['an all-default style', { color: null, dash: 'solid', fill: null }],
  ['an unknown dash', { color: null, dash: 'dash_dot', fill: null }],
  ['an extra key', { color: '#FF0000', dash: 'solid', fill: null, opacity: 0.5 }],
  ['a missing fill', { color: '#FF0000', dash: 'dashed' }],
  ['a style given as a string', 'dashed'],
]

for (const [name, style] of MALFORMED_STYLES) {
  test(`render.scene refuses a graphic with ${name}`, () => {
    assert.equal(readRenderScene(renderReply(SCENE_MODEL, sceneGraphic(style)), 'drawing'), null)
  })
}

/*
 * [name, dash, width, expected]: the dash of a stroke of effective width `width` in pt, as the SVG writer gives it
 * (crates/application/src/svg/writer.rs): dashes and gaps are 3w and 2w, at least 0.5 pt and rounded to the hundredth.
 */
const DASH_PAINT = [
  ['a dashed stroke at 1 pt', 'dashed', 1, { strokeDasharray: '3 2', strokeLinecap: 'butt' }],
  ['a dotted stroke at 1 pt', 'dotted', 1, { strokeDasharray: '0 2', strokeLinecap: 'round' }],
  ['a dashed stroke at 2 pt', 'dashed', 2, { strokeDasharray: '6 4', strokeLinecap: 'butt' }],
  ['a dashed stroke below the 0.5 pt floor', 'dashed', 0.1, { strokeDasharray: '0.5 0.5', strokeLinecap: 'butt' }],
  ['a dotted stroke below the 0.5 pt floor', 'dotted', 0.1, { strokeDasharray: '0 0.5', strokeLinecap: 'round' }],
  ['a dashed stroke rounded to the hundredth', 'dashed', 1.234, { strokeDasharray: '3.7 2.47', strokeLinecap: 'butt' }],
  ['a solid stroke, which has no dash', 'solid', 1, null],
]

for (const [name, dash, width, expected] of DASH_PAINT) {
  test(`graphicDashPaint gives ${name}`, () => {
    assert.deepStrictEqual(graphicDashPaint(dash, width), expected)
  })
}

test('a moved graphic keeps its stored style', () => {
  const style = { color: '#FF0000', dash: 'dashed', fill: null }
  const moved = translatedGraphicLayout({ kind: 'graphic', id: 'g', width: 1, marks: [LINE_MARK()], style }, { x: 1, y: 2 })
  assert.deepStrictEqual(moved.style, style)
})

test('a moved graphic keeps a null style as null', () => {
  const moved = translatedGraphicLayout({ kind: 'graphic', id: 'g', width: 1, marks: [LINE_MARK()], style: null }, { x: 1, y: 2 })
  assert.equal(moved.style, null)
})

test('a moved graphic moves its marks by the offset and keeps its width', () => {
  const moved = translatedGraphicLayout({ kind: 'graphic', id: 'g', width: 1, marks: [LINE_MARK()], style: null }, { x: 1, y: 2 })
  assert.equal(moved.width, 1)
  assert.deepStrictEqual(moved.marks, [{ shape: 'line', x1: 1, y1: 2, x2: 1, y2: 22 }])
})

/** A document graphic of `shape` as the web previews it: its points, a null line width and no style key. */
function previewGraphic(shape, extra = {}) {
  return { kind: 'graphic', id: 'g1', parent: null, shape, points: POINTS[shape](), line_width_pt: null, ...extra }
}

/*
 * [name, graphic without a style, its stored style]: the style is valid for the graphic's shape, so a closed shape
 * may hold a fill and an open one may not.
 */
const PREVIEWS = [
  ['a dashed red line', previewGraphic('line'), { color: '#FF0000', dash: 'dashed', fill: null }],
  ['an arrow with heads at both ends', previewGraphic('arrow', { arrow: { start: 'full', end: 'open', variant: 'single' } }), { color: '#FF0000', dash: 'dotted', fill: null }],
  ['a filled rectangle', previewGraphic('rectangle'), { color: null, dash: 'dotted', fill: '#00FF00' }],
  ['an ellipse', previewGraphic('ellipse'), { color: null, dash: 'dotted', fill: '#00FF00' }],
  ['a polygon', previewGraphic('polygon'), { color: '#0000FF', dash: 'dashed', fill: '#00FF00' }],
  ['a spline', previewGraphic('spline'), { color: '#0000FF', dash: 'dashed', fill: null }],
]

for (const [name, graphic, style] of PREVIEWS) {
  test(`a stored style changes no preview geometry for ${name}`, () => {
    const plain = graphicMarks(graphic, 1)
    assert.ok(plain.marks.length > 0, 'the unstyled preview has ink to compare')
    assert.deepStrictEqual(graphicMarks({ ...graphic, style }, 1), plain)
  })
}

const { effectiveGraphicStyle, graphicStyleCommands, graphicTakesFill, parseGraphicColor, sameGraphicStyle, storedGraphicStyle } = await import('../apps/web/src/editor/graphic-style.ts')

test('the style form reads colours like a caption run: blank is null, only canonical #RRGGBB is a colour', () => {
  assert.equal(parseGraphicColor(''), null)
  assert.equal(parseGraphicColor('#1A2B3C'), '#1A2B3C')
  for (const text of [' ', '#1a2b3c', '#ABC', '#AABBCCDD', 'black', ' #1A2B3C']) assert.equal(parseGraphicColor(text), undefined, text)
})

test('only rectangles, ellipses and polygons take a fill, and a null style shows the default', () => {
  assert.deepStrictEqual(SHAPES.filter((shape) => graphicTakesFill({ shape })), ['rectangle', 'ellipse', 'polygon'])
  assert.deepStrictEqual(effectiveGraphicStyle({ shape: 'line', style: null }), { color: null, dash: 'solid', fill: null })
  assert.deepStrictEqual(effectiveGraphicStyle({ shape: 'line' }), { color: null, dash: 'solid', fill: null })
  const style = { color: '#FF0000', dash: 'dotted', fill: null }
  assert.equal(effectiveGraphicStyle({ shape: 'line', style }), style)
})

test('an all-default style compares and is sent as null', () => {
  const plain = { color: null, dash: 'solid', fill: null }
  assert.equal(storedGraphicStyle(plain), null)
  assert.equal(sameGraphicStyle(plain, null), true)
  assert.equal(sameGraphicStyle({ color: '#000000', dash: 'solid', fill: null }, null), false, 'an explicit black is an override')
  assert.equal(sameGraphicStyle({ color: null, dash: 'dashed', fill: null }, { color: null, dash: 'dashed', fill: null }), true)
})

test('style commands send only a changed valid style to the press-time graphic', () => {
  const graphic = { kind: 'graphic', id: 's5', parent: 's4', shape: 'rectangle', points: twoPoints(), style: null }
  const document = replyWith(graphic).document
  const edit = { documentId: document.id, revision: document.revision, graphic }
  const style = { color: '#1A2B3C', dash: 'dashed', fill: '#00FF00' }
  assert.deepStrictEqual(graphicStyleCommands(document, { ...edit, style }), [{ op: 'set_graphic_style', object: 's5', style }])
  assert.equal(graphicStyleCommands(document, { ...edit, style: { color: null, dash: 'solid', fill: null } }), null, 'default over null is unchanged')
  assert.equal(graphicStyleCommands(document, { ...edit, style: null }), null)
  assert.equal(graphicStyleCommands(document, { ...edit, style, revision: document.revision + 1 }), null, 'stale revision')
  assert.equal(graphicStyleCommands(document, { ...edit, style, documentId: 'other' }), null, 'other document')
  assert.equal(graphicStyleCommands(document, { ...edit, style, graphic: { ...graphic, points: threePoints().slice(0, 2) } }), null, 'stale graphic')
  assert.equal(graphicStyleCommands(document, { ...edit, style: { ...style, color: '#1a2b3c' } }), null, 'a lowercase colour is never sent')

  const styled = { ...graphic, style }
  const styledDocument = replyWith(styled).document
  const styledEdit = { documentId: styledDocument.id, revision: styledDocument.revision, graphic: styled }
  assert.deepStrictEqual(graphicStyleCommands(styledDocument, { ...styledEdit, style: { color: null, dash: 'solid', fill: null } }), [{ op: 'set_graphic_style', object: 's5', style: null }], 'resetting every field sends null')
  assert.equal(graphicStyleCommands(styledDocument, { ...styledEdit, style: { ...style } }), null, 'an equal style is unchanged')

  const line = { kind: 'graphic', id: 's5', parent: 's4', shape: 'line', points: twoPoints(), style: null }
  const lineDocument = replyWith(line).document
  const lineEdit = { documentId: lineDocument.id, revision: lineDocument.revision, graphic: line }
  assert.equal(graphicStyleCommands(lineDocument, { ...lineEdit, style: { color: null, dash: 'solid', fill: '#00FF00' } }), null, 'a line takes no fill')
  assert.deepStrictEqual(graphicStyleCommands(lineDocument, { ...lineEdit, style: { color: '#FF0000', dash: 'dotted', fill: null } }), [{ op: 'set_graphic_style', object: 's5', style: { color: '#FF0000', dash: 'dotted', fill: null } }])
})
