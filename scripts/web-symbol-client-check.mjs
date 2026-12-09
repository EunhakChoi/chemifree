// Checks the web's reading of scene symbols (P36 S3a): the validator that the snapshot reader and the scene clipboard
// share, the chemifree-scene-10 render.scene reader, the drag preview, the selection and pivot counts of a symbol's
// position, clipboard v9, the restart list and the hit geometry. Expected values are written out here, not computed by
// the code under test. The functions checked here read no clock, random source or network.
// The file also checks the P36 S3b tool and form writers: symbol creation, symbol edits, the angle parser and the reach pin.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { SCENE_MODEL, isDocumentResponse, readRenderScene } = await import('../apps/web/src/lib/document-contract.ts')
const { isSymbolFields } = await import('../apps/web/src/lib/document-contract/readers.ts')
const { sceneClipboardCopyMatches, sceneClipboardGraphicStyles, sceneClipboardPasteMapping } = await import('../apps/web/src/lib/scene-clipboard-contract.ts')
const { layoutPartsOf, translatedSymbolLayout, wantsSceneLayout } = await import('../apps/web/src/editor/scene-layout.ts')
const { marqueeSelection, selectionMove, selectionTransform } = await import('../apps/web/src/editor/selection-geometry.ts')
const { RESTART_REFUSED_OPS } = await import('../apps/web/src/hooks/restart-refused-ops.ts')
const { SYMBOL_REACH_PT, symbolFitCorners, symbolHitRadius } = await import('../apps/web/src/editor/symbol-geometry.ts')
const { normalizeSymbolAngle, rotatedSymbolAngle, symbolAppearanceUnchanged, symbolEditCommands } = await import('../apps/web/src/editor/symbol-edit.ts')
const { DEFAULT_SYMBOL_KIND, SYMBOL_KIND_CHOICES, symbolCreationCommands, symbolCreationCurrent } = await import('../apps/web/src/editor/symbol-creation.ts')
const { parseRotationDegrees } = await import('../apps/web/src/editor/selection-rotation.ts')

/** The seven glyphs of the model, written out here rather than read from the code under test. */
const GLYPHS = ['plus', 'minus', 'circled_plus', 'circled_minus', 'radical', 'lone_pair', 'dagger']

/** A symbol object as a snapshot holds it: at (10, 20), 45 degrees, the theme colour. `change` edits the fresh copy. */
function snapshotSymbol(change = () => {}) {
  const symbol = { kind: 'symbol', id: 's8', parent: null, symbol: 'plus', position: { x: 10, y: 20 }, angle_deg: 45, color: null }
  change(symbol)
  return symbol
}

/** The same symbol as a v9 clipboard object, which has exactly six keys: it carries no `parent`. */
function clipboardSymbol(change = () => {}) {
  const symbol = snapshotSymbol(change)
  delete symbol.parent
  return symbol
}

/** The scene-cut reply with `symbol` appended as the last object and the last root, so the tree order stays valid. */
function withRootSymbol(reply, symbol) {
  reply.document.scene.objects.push(symbol)
  reply.document.scene.roots.push(symbol.id)
  return reply
}

/** Clipboard text of `version` whose forest is `symbol` alone: a root with no links, under the scene-cut settings. */
function clipboardText(version, symbol) {
  const text = JSON.stringify({ format: 'chemifree.clipboard', version, kind: 'graphics', settings: sceneCutSource().document.settings,
    roots: [symbol.id], objects: [symbol], references: [] })
  // JSON.stringify writes -0 as 0, so a negative zero angle is spliced into the text, where the reader parses it as -0.
  return Object.is(symbol.angle_deg, -0) ? text.replace('"angle_deg":0,', '"angle_deg":-0,') : text
}

/** A selection of the given scene objects, with no atom or bond. */
function selectionOf(...objects) {
  return { objects, atoms: [], bonds: [] }
}

/** The scene-cut drawing with the root symbol s8 at (10, 20), which `change` may edit. */
function drawingWithSymbol(change) {
  return withRootSymbol(sceneCutSource(), snapshotSymbol(change)).document
}

/*
 * Each row is a symbol edit and whether the shared validator, the snapshot reader and the clipboard all accept the symbol.
 * A row that edits nothing is the default symbol, which every reader accepts.
 */
const VALIDATOR_ROWS = [
  ...GLYPHS.map((glyph) => [`the ${glyph} glyph`, (symbol) => { symbol.symbol = glyph }, true]),
  ['a canonical colour at 0 degrees', (symbol) => { symbol.angle_deg = 0; symbol.color = '#1A2B3C' }, true],
  ['an angle just below 360 degrees', (symbol) => { symbol.angle_deg = 359.99 }, true],
  ['positions on the -100000 and 100000 pt bounds', (symbol) => { symbol.position = { x: -100000, y: 100000 } }, true],
  ['an angle of 360 degrees', (symbol) => { symbol.angle_deg = 360 }, false],
  ['an angle of negative zero', (symbol) => { symbol.angle_deg = -0 }, false],
  ['a negative angle', (symbol) => { symbol.angle_deg = -1 }, false],
  ['a non-finite angle', (symbol) => { symbol.angle_deg = Number.NaN }, false],
  ['a lowercase colour', (symbol) => { symbol.color = '#ff0000' }, false],
  ['a three-digit colour', (symbol) => { symbol.color = '#ABC' }, false],
  ['a missing colour', (symbol) => { delete symbol.color }, false],
  ['an unknown glyph', (symbol) => { symbol.symbol = 'star' }, false],
  ['a position x of 100001 pt', (symbol) => { symbol.position = { x: 100001, y: 0 } }, false],
]

test('readers share one symbol validator: the reply without a symbol is a valid snapshot', () => {
  assert.equal(isDocumentResponse(sceneCutSource()), true)
})

for (const [name, change, accepted] of VALIDATOR_ROWS) {
  test(`readers share one symbol validator: ${name}`, () => {
    assert.deepStrictEqual(
      {
        validator: isSymbolFields(snapshotSymbol(change)),
        snapshot: isDocumentResponse(withRootSymbol(sceneCutSource(), snapshotSymbol(change))),
        clipboard: sceneClipboardGraphicStyles(clipboardText(9, clipboardSymbol(change))) !== null,
      },
      { validator: accepted, snapshot: accepted, clipboard: accepted },
    )
  })
}

test('chemifree-scene-10 is the model that render.scene reads', () => {
  assert.equal(SCENE_MODEL, 'chemifree-scene-10')
})

/** A render.scene reply of the current model at revision 3 whose paint list holds `objects`. */
function renderReply(objects) {
  return {
    envelope: 'operation_result', contract: 1, request_id: 'r1', operation: 'render.scene', profile: 'preserve-semantics',
    document_revision: 3, model_id: SCENE_MODEL, outcome: 'ok', diagnostics: [], loss_report: [],
    result: {
      model: SCENE_MODEL, font_table: 'font-table', view_box: { x: 0, y: 0, width: 100, height: 80 },
      snapshot: { document_id: 'drawing', revision: 3 },
      layout: { table: 'atoms', instances: [], objects }, not_laid_out: [], pages: null,
    },
  }
}

/** Marks of every shape the model lists, written out as render.scene states them: a circle, two lines and a dot. */
function symbolMarks() {
  return [
    { shape: 'circle', cx: 0, cy: 0, r: 4.5, width: 0.8 },
    { shape: 'line', x1: -2.5, y1: 0, x2: 2.5, y2: 0, width: 0.8 },
    { shape: 'line', x1: 0, y1: -2.5, x2: 0, y2: 2.5, width: 0.8 },
    { shape: 'dot', cx: 0, cy: 0, r: 1.4 },
  ]
}

/** A symbol layout at the origin with the marks above and the theme colour. `change` may edit the fresh layout. */
function symbolLayout(change = () => {}) {
  const layout = { kind: 'symbol', id: 's8', marks: symbolMarks(), color: null }
  change(layout)
  return layout
}

for (const [name, color] of [['a stored colour', '#1A2B3C'], ['the theme colour', null]]) {
  test(`render.scene reads symbol layouts: ${name}`, () => {
    const scene = readRenderScene(renderReply([symbolLayout((layout) => { layout.color = color })]), 'drawing')
    assert.notEqual(scene, null)
    assert.deepStrictEqual(scene.objects, [{ kind: 'symbol', id: 's8', marks: symbolMarks(), color }])
  })
}

const MALFORMED_LAYOUTS = [
  ['a missing colour', (layout) => { delete layout.color }],
  ['an empty mark list', (layout) => { layout.marks = [] }],
  ['an unknown mark shape', (layout) => { layout.marks.push({ shape: 'rect', x: 0, y: 0, width: 1, height: 1 }) }],
  ['a lowercase colour', (layout) => { layout.color = '#ff0000' }],
  ['a mark without a width', (layout) => { delete layout.marks[0].width }],
]

for (const [name, change] of MALFORMED_LAYOUTS) {
  test(`render.scene reads symbol layouts: refuses ${name}`, () => {
    assert.equal(readRenderScene(renderReply([symbolLayout(change)]), 'drawing'), null)
  })
}

/** The offset of a drag preview, in pt. */
const DRAG = { x: 10, y: -5 }

for (const [name, color] of [['a stored colour', '#1A2B3C'], ['the theme colour', null]]) {
  test(`drag preview translates the last layout by the delta and keeps widths, radii and colour: ${name}`, () => {
    assert.deepStrictEqual(translatedSymbolLayout(symbolLayout((layout) => { layout.color = color }), DRAG), {
      kind: 'symbol', id: 's8', color,
      marks: [
        { shape: 'circle', cx: 10, cy: -5, r: 4.5, width: 0.8 },
        { shape: 'line', x1: 7.5, y1: -5, x2: 12.5, y2: -5, width: 0.8 },
        { shape: 'line', x1: 10, y1: -7.5, x2: 10, y2: -2.5, width: 0.8 },
        { shape: 'dot', cx: 10, cy: -5, r: 1.4 },
      ],
    })
  })
}

test('drag preview leaves the answered symbol layout unchanged', () => {
  const layout = symbolLayout()
  const answered = structuredClone(layout)
  translatedSymbolLayout(layout, DRAG)
  assert.deepStrictEqual(layout, answered)
})

/** The scene-cut drawing reduced to its root symbol s8, so that nothing else in it asks for a layout. */
function symbolOnlyDrawing() {
  const { document } = withRootSymbol(sceneCutSource(), snapshotSymbol())
  document.scene.objects = document.scene.objects.filter((object) => object.kind === 'symbol')
  document.scene.roots = ['s8']
  return document
}

test('symbol-only drawings ask for a layout', () => {
  const drawing = symbolOnlyDrawing()
  assert.deepStrictEqual(layoutPartsOf(drawing), { graphics: true, pages: false })
  assert.equal(wantsSceneLayout(drawing), true)
})

test('a drawing with only instances asks for no layout', () => {
  const drawing = sceneCutSource().document
  drawing.scene.objects = drawing.scene.objects.filter((object) => object.kind === 'instance')
  drawing.scene.roots = ['s1', 's2']
  assert.deepStrictEqual(layoutPartsOf(drawing), { graphics: false, pages: false })
  assert.equal(wantsSceneLayout(drawing), false)
})

/*
 * [name, drag start, drag end, selected]: a symbol is selected by its position alone, with edges inclusive. The glyph reach
 * of the symbol at (10, 20) is 5.5 pt, so the last row encloses the glyph but not the position.
 */
const MARQUEE_ROWS = [
  ['the top-left corner is inside', { x: 10, y: 20 }, { x: 20, y: 30 }, ['s8']],
  ['the bottom-right corner is inside', { x: 0, y: 0 }, { x: 10, y: 20 }, ['s8']],
  ['a marquee that stops just short of the centre misses it', { x: 0, y: 0 }, { x: 9.99, y: 20 }, []],
  ['a marquee that encloses the glyph reach but not the centre misses it', { x: 4, y: 20.5 }, { x: 16, y: 26 }, []],
]

for (const [name, start, end, selected] of MARQUEE_ROWS) {
  test(`selection, marquee, move and pivot count the symbol position: marquee, ${name}`, () => {
    assert.deepStrictEqual(marqueeSelection(drawingWithSymbol(), null, start, end, new Set(), false, true), new Set(selected))
  })
}

test('selection, marquee, move and pivot count the symbol position: a symbol-only selection moves as one move_selection', () => {
  assert.deepStrictEqual(selectionMove(drawingWithSymbol(), new Set(['s8']), null, { x: 5, y: 7 }), [{
    op: 'move_selection', selection: selectionOf('s8'), delta: { x: 5, y: 7 },
  }])
})

test('selection, marquee, move and pivot count the symbol position: the pivot of a symbol alone is its position', () => {
  assert.deepStrictEqual(selectionTransform(drawingWithSymbol(), new Set(['s8']), null, { type: 'rotate', degrees: 90 }), [{
    op: 'transform_selection', selection: selectionOf('s8'), transform: { type: 'rotate', degrees: 90 }, pivot: { x: 10, y: 20 },
  }])
})

test('selection, marquee, move and pivot count the symbol position: the pivot of a symbol and a graphic is the centre of both', () => {
  // The graphic s6 runs from (1, 2) to (31, 2), so the box of both points spans x 1 to 31 and y 2 to 20.
  const commands = selectionTransform(drawingWithSymbol(), new Set(['s8', 's6']), null, { type: 'rotate', degrees: 90 })
  assert.deepStrictEqual(commands?.map((command) => command.pivot), [{ x: 16, y: 11 }])
})

test('clipboard v9 copy and paste checks: a copy of a symbol is a version 9 payload that the copy check accepts', () => {
  const document = drawingWithSymbol()
  assert.equal(sceneClipboardCopyMatches(clipboardText(9, clipboardSymbol()), selectionOf('s8'), ['s8'], selectionOf('s8'), document, document.settings), true)
})

test('clipboard v9 copy and paste checks: a version 9 symbol payload is read with no graphic styles', () => {
  assert.deepStrictEqual(sceneClipboardGraphicStyles(clipboardText(9, clipboardSymbol())), [])
})

for (const version of [8, 11]) {
  test(`clipboard v9 copy and paste checks: a symbol payload of version ${version} is refused by the reader and the copy check`, () => {
    const document = drawingWithSymbol()
    assert.deepStrictEqual({
      reader: sceneClipboardGraphicStyles(clipboardText(version, clipboardSymbol())),
      copy: sceneClipboardCopyMatches(clipboardText(version, clipboardSymbol()), selectionOf('s8'), ['s8'], selectionOf('s8'), document, document.settings),
    }, { reader: null, copy: false })
  })
}

const PASTE_OFFSET = { x: 5, y: -3 }

/** The drawing after the paste of s8 as s9, moved by PASTE_OFFSET. `change` may edit the pasted symbol before it is added. */
function drawingAfterPaste(change = () => {}) {
  const document = drawingWithSymbol()
  const pasted = { kind: 'symbol', id: 's9', parent: null, symbol: 'plus', position: { x: 15, y: 17 }, angle_deg: 45, color: null }
  change(pasted)
  document.scene.objects.push(pasted)
  document.scene.roots.push('s9')
  document.selection = selectionOf('s9')
  return document
}

const pasteMapping = () => ({ objects: [{ source: 's8', target: 's9' }] })

test('clipboard v9 copy and paste checks: a symbol moved by the offset is pasted as its new id', () => {
  const before = drawingWithSymbol()
  assert.deepStrictEqual(
    sceneClipboardPasteMapping(clipboardText(9, clipboardSymbol()), pasteMapping(), PASTE_OFFSET, before, drawingAfterPaste(), before.settings),
    [{ source: 's8', target: 's9' }],
  )
})

const MISPLACED_PASTES = [
  ['its position is not moved by the offset', (pasted) => { pasted.position = { x: 10, y: 20 } }],
  ['its position is moved by another offset', (pasted) => { pasted.position = { x: 16, y: 17 } }],
  ['its glyph changes', (pasted) => { pasted.symbol = 'minus' }],
  ['its angle changes', (pasted) => { pasted.angle_deg = 46 }],
  ['its colour changes', (pasted) => { pasted.color = '#1A2B3C' }],
]

for (const [name, change] of MISPLACED_PASTES) {
  test(`clipboard v9 copy and paste checks: a pasted symbol is refused when ${name}`, () => {
    const before = drawingWithSymbol()
    assert.equal(
      sceneClipboardPasteMapping(clipboardText(9, clipboardSymbol()), pasteMapping(), PASTE_OFFSET, before, drawingAfterPaste(change), before.settings),
      null,
    )
  })
}

test('restart refuses update_symbol', () => {
  assert.ok(RESTART_REFUSED_OPS.has('update_symbol'))
})

test('restart does not refuse add_symbol, which creates a symbol rather than editing one', () => {
  assert.equal(RESTART_REFUSED_OPS.has('add_symbol'), false)
})

for (const [unitsPerPixel, radius] of [[0, 6], [1, 11], [2, 16], [0.5, 8.5]]) {
  test(`hit disc and fit reach: at ${unitsPerPixel} pt per pixel the hit disc has radius ${radius} pt`, () => {
    assert.equal(symbolHitRadius(unitsPerPixel), radius)
  })
}

test('hit disc and fit reach: the fit corners lie 5.5 pt from the position on each axis', () => {
  assert.deepStrictEqual(symbolFitCorners({ x: 10, y: -4 }), [{ x: 4.5, y: -9.5 }, { x: 15.5, y: 1.5 }])
})

test('symbol kinds: the picker lists the seven kinds in contract order with their names and glyphs', () => {
  assert.deepStrictEqual(SYMBOL_KIND_CHOICES, [
    { value: 'plus', label: 'Plus', glyph: '+' },
    { value: 'minus', label: 'Minus', glyph: '−' },
    { value: 'circled_plus', label: 'Circled plus', glyph: '⊕' },
    { value: 'circled_minus', label: 'Circled minus', glyph: '⊖' },
    { value: 'radical', label: 'Radical', glyph: '•' },
    { value: 'lone_pair', label: 'Lone pair', glyph: ':' },
    { value: 'dagger', label: 'Dagger', glyph: '†' },
  ])
})

test('symbol kinds: the picker values are the GLYPHS kinds in that order', () => {
  assert.deepStrictEqual(SYMBOL_KIND_CHOICES.map((choice) => choice.value), GLYPHS)
})

test('symbol kinds: the Symbol tool starts with plus', () => {
  assert.equal(DEFAULT_SYMBOL_KIND, 'plus')
})

/** A press-time creation of `symbol` in `document`, as the Symbol tool records it: the document, its revision and the service process. */
function creationOf(document, symbol, position = { x: 12.5, y: -3 }) {
  return { documentId: document.id, revision: document.revision, serviceGeneration: 1, symbol, position }
}

for (const kind of GLYPHS) {
  test(`symbol creation: a press sends one page-root add_symbol for ${kind} at the pointer`, () => {
    const document = drawingWithSymbol()
    assert.deepStrictEqual(symbolCreationCommands(document, creationOf(document, kind)), [
      { op: 'add_symbol', symbol: kind, position: { x: 12.5, y: -3 } },
    ])
  })
}

test('symbol creation: a press at the -100000 and 100000 pt bounds is accepted', () => {
  const document = drawingWithSymbol()
  assert.deepStrictEqual(symbolCreationCommands(document, creationOf(document, 'plus', { x: 100000, y: -100000 })), [
    { op: 'add_symbol', symbol: 'plus', position: { x: 100000, y: -100000 } },
  ])
})

/** Each row changes one part of a press-time creation, which must then send nothing. */
const CREATION_REFUSALS = [
  ['a press from another document', (creation) => { creation.documentId = 'other' }],
  ['a press from an earlier revision', (creation) => { creation.revision -= 1 }],
  ['a position x beyond the 100000 pt bound', (creation) => { creation.position = { x: 100000.01, y: 0 } }],
  ['a position y that is not a number', (creation) => { creation.position = { x: 0, y: Number.NaN } }],
  ['an unknown kind', (creation) => { creation.symbol = 'star' }],
]

for (const [name, change] of CREATION_REFUSALS) {
  test(`symbol creation: refused for ${name}`, () => {
    const document = drawingWithSymbol()
    const creation = creationOf(document, 'plus')
    change(creation)
    assert.equal(symbolCreationCommands(document, creation), null)
  })
}

/** The arguments of symbolCreationCurrent for a plus pressed in a fresh drawing; `change` edits them before the check. */
function currentArgs(change = () => {}) {
  const document = drawingWithSymbol()
  const args = { document, kind: 'plus', serviceGeneration: 1, creation: creationOf(document, 'plus') }
  change(args)
  return args
}

test('symbol creation currency: an unchanged press is current', () => {
  const args = currentArgs()
  assert.equal(symbolCreationCurrent(args.document, args.kind, args.serviceGeneration, args.creation), true)
})

/** Each row changes the latest document or the arguments of the check, which must then find the press stale. */
const CREATION_STALE = [
  ['the kind changed', (args) => { args.kind = 'minus' }],
  ['no kind is chosen', (args) => { args.kind = undefined }],
  ['the service process restarted', (args) => { args.serviceGeneration = 2 }],
  ['the revision moved on', (args) => { args.document.revision = 4 }],
  ['the document changed', (args) => { args.document.id = 'other' }],
]

for (const [name, change] of CREATION_STALE) {
  test(`symbol creation currency: a press is stale when ${name}`, () => {
    const args = currentArgs(change)
    assert.equal(symbolCreationCurrent(args.document, args.kind, args.serviceGeneration, args.creation), false)
  })
}

/** Each row is a degree value and the angle the server stores for it: modulo 360, with -0 and a rounded 360 stored as 0. */
const ANGLE_ROWS = [
  [450, 90],
  [-90, 270],
  [360, 0],
  [720, 0],
  [0, 0],
  [359.5, 359.5],
  [-1e-20, 0],
]

for (const [degrees, angle] of ANGLE_ROWS) {
  test(`symbol angles: ${degrees} degrees is stored as ${angle}`, () => {
    assert.equal(normalizeSymbolAngle(degrees), angle)
  })
}

test('symbol angles: negative zero is stored as positive zero', () => {
  assert.equal(Object.is(normalizeSymbolAngle(-0), 0), true)
})

/** The symbol s8 of `document`. */
function symbolIn(document) {
  return document.scene.objects.find((object) => object.id === 's8')
}

/** The press-time edit of s8 in `document` to `angle` and `color`, as the form records it. */
function editOf(document, angle, color) {
  return { documentId: document.id, revision: document.revision, symbol: symbolIn(document), angle, color }
}

/** Each row stores `stored` as the colour, then sends `angle` and `color`: one update_symbol with both fields. */
const EDIT_ROWS = [
  ['a new angle with the theme colour', null, 90, null],
  ['an angle of 450 is sent as typed', null, 450, null],
  ['a new colour keeps the stored angle', null, 45, '#1A2B3C'],
  ['a new angle keeps the stored colour', '#00FF00', 120, '#00FF00'],
]

for (const [name, stored, angle, color] of EDIT_ROWS) {
  test(`symbol edits: ${name}`, () => {
    const document = drawingWithSymbol((symbol) => { symbol.color = stored })
    assert.deepStrictEqual(symbolEditCommands(document, editOf(document, angle, color)), [
      { op: 'update_symbol', object: 's8', angle_deg: angle, color },
    ])
  })
}

/** Each row is a press that leaves the stored symbol (45 degrees, theme colour) as it is, so no command is sent. */
const NO_OP_ROWS = [
  ['the stored angle with the theme colour', 45, null],
  ['an equivalent angle of 405', 405, null],
  ['an equivalent angle of -315', -315, null],
]

for (const [name, angle, color] of NO_OP_ROWS) {
  test(`symbol edits: a press of ${name} sends nothing`, () => {
    const document = drawingWithSymbol()
    assert.equal(symbolEditCommands(document, editOf(document, angle, color)), null)
  })
}

test('symbol edits: the unchanged check compares the normalised angle', () => {
  assert.equal(symbolAppearanceUnchanged(snapshotSymbol(), 405, null), true)
})

/** A press-time edit of s8 at 90 degrees with the theme colour, and the latest document; each is a fresh copy that a row may change. */
function pressedAndLatest() {
  const pressed = drawingWithSymbol()
  return { edit: editOf(pressed, 90, null), latest: drawingWithSymbol() }
}

/** Each row changes the press-time edit or the latest document, and the edit must then send nothing. */
const EDIT_REFUSALS = [
  ['a press from an earlier revision', ({ edit }) => { edit.revision -= 1 }],
  ['a press from another document', ({ edit }) => { edit.documentId = 'other' }],
  ['a symbol deleted since the press', ({ latest }) => {
    latest.scene.objects = latest.scene.objects.filter((object) => object.id !== 's8')
    latest.scene.roots = latest.scene.roots.filter((id) => id !== 's8')
  }],
  ['a group under the symbol id', ({ latest }) => {
    latest.scene.objects = latest.scene.objects.map((object) => (object.id === 's8' ? { kind: 'group', id: 's8', parent: null, children: [] } : object))
  }],
  ['a symbol changed since the press', ({ latest }) => { symbolIn(latest).angle_deg = 30 }],
  ['an angle of NaN', ({ edit }) => { edit.angle = Number.NaN }],
  ['an angle of Infinity', ({ edit }) => { edit.angle = Number.POSITIVE_INFINITY }],
  ['a lowercase colour', ({ edit }) => { edit.color = '#1a2b3c' }],
  ['a three-digit colour', ({ edit }) => { edit.color = '#ABC' }],
]

for (const [name, change] of EDIT_REFUSALS) {
  test(`symbol edits: refused for ${name}`, () => {
    const state = pressedAndLatest()
    change(state)
    assert.equal(symbolEditCommands(state.latest, state.edit), null)
  })
}

test('symbol edits: Use default sends angle 0 with the theme colour', () => {
  const document = drawingWithSymbol()
  assert.deepStrictEqual(symbolEditCommands(document, editOf(document, 0, null)), [
    { op: 'update_symbol', object: 's8', angle_deg: 0, color: null },
  ])
})

test('symbol edits: Use default on a stored colour sends the theme colour', () => {
  const document = drawingWithSymbol((symbol) => { symbol.color = '#00FF00' })
  assert.deepStrictEqual(symbolEditCommands(document, editOf(document, 0, null)), [
    { op: 'update_symbol', object: 's8', angle_deg: 0, color: null },
  ])
})

test('symbol edits: Use default on a symbol already at the default sends nothing', () => {
  const document = drawingWithSymbol((symbol) => { symbol.angle_deg = 0 })
  assert.equal(symbolEditCommands(document, editOf(document, 0, null)), null)
})

/** Each row turns a symbol stored at `stored` degrees by `quarter` and names the stored angle that results. */
const ROTATION_ROWS = [
  ['a quarter turn from 45 degrees is 135', 45, 90, 135],
  ['a quarter turn back from 45 degrees wraps to 315', 45, -90, 315],
  ['a quarter turn from 300 degrees wraps to 30', 300, 90, 30],
  ['a quarter turn back from 0 degrees wraps to 270', 0, -90, 270],
]

for (const [name, stored, quarter, angle] of ROTATION_ROWS) {
  test(`symbol rotation: ${name}`, () => {
    const symbol = snapshotSymbol((snapshot) => { snapshot.angle_deg = stored })
    assert.equal(rotatedSymbolAngle(symbol, quarter), angle)
  })
}

test('symbol rotation: a quarter turn sends the rotated angle with the stored colour', () => {
  const document = drawingWithSymbol((symbol) => { symbol.color = '#00FF00' })
  const symbol = symbolIn(document)
  assert.deepStrictEqual(symbolEditCommands(document, editOf(document, rotatedSymbolAngle(symbol, 90), symbol.color)), [
    { op: 'update_symbol', object: 's8', angle_deg: 135, color: '#00FF00' },
  ])
})

for (const [text, degrees] of [['450', 450], ['-90', -90]]) {
  test(`angle input: "${text}" is ${degrees} degrees`, () => {
    assert.equal(parseRotationDegrees(text), degrees)
  })
}

for (const text of ['', '   ', 'abc']) {
  test(`angle input: ${JSON.stringify(text)} is invalid, never 0`, () => {
    assert.equal(parseRotationDegrees(text), null)
  })
}

/*
 * The marks of each kind in local pt, written from CONTRACT.md "Scientific symbols (P36 S3a)", the Drawing paragraph (line 1317):
 * centred on the position, +y down, then rotated clockwise by angle_deg. The shapes use the names render.scene gives them.
 * This table is independent of symbol-geometry.ts, so the reach pin compares the code's constant with the contract.
 */
const GEOMETRY = {
  plus: [
    { shape: 'line', x1: -3, y1: 0, x2: 3, y2: 0, width: 1 },
    { shape: 'line', x1: 0, y1: -3, x2: 0, y2: 3, width: 1 },
  ],
  minus: [{ shape: 'line', x1: -3, y1: 0, x2: 3, y2: 0, width: 1 }],
  circled_plus: [
    { shape: 'circle', cx: 0, cy: 0, r: 4.5, width: 0.8 },
    { shape: 'line', x1: -2.5, y1: 0, x2: 2.5, y2: 0, width: 0.8 },
    { shape: 'line', x1: 0, y1: -2.5, x2: 0, y2: 2.5, width: 0.8 },
  ],
  circled_minus: [
    { shape: 'circle', cx: 0, cy: 0, r: 4.5, width: 0.8 },
    { shape: 'line', x1: -2.5, y1: 0, x2: 2.5, y2: 0, width: 0.8 },
  ],
  radical: [{ shape: 'dot', cx: 0, cy: 0, r: 1.4 }],
  lone_pair: [
    { shape: 'dot', cx: -2.4, cy: 0, r: 1.4 },
    { shape: 'dot', cx: 2.4, cy: 0, r: 1.4 },
  ],
  dagger: [
    { shape: 'line', x1: 0, y1: -5, x2: 0, y2: 5, width: 1 },
    { shape: 'line', x1: -2.5, y1: -2, x2: 2.5, y2: -2, width: 1 },
  ],
}

/** The written distance of each kind's farthest ink from its position, in pt, worked out from the contract geometry above. */
const WRITTEN_REACH = { plus: 3.5, minus: 3.5, circled_plus: 4.9, circled_minus: 4.9, radical: 1.4, lone_pair: 3.8, dagger: 5.5 }

const REACH_ANGLES = [0, 30, 45, 90, 137.5, 180, 270, 333]

/** The points a mark is built around, and how far its ink grows past each: half the width of a line, the radius and half the width of a circle, the radius of a dot. */
function markSpan(mark) {
  switch (mark.shape) {
    case 'line':
      return { centres: [{ x: mark.x1, y: mark.y1 }, { x: mark.x2, y: mark.y2 }], grow: mark.width / 2 }
    case 'circle':
      return { centres: [{ x: mark.cx, y: mark.cy }], grow: mark.r + mark.width / 2 }
    case 'dot':
      return { centres: [{ x: mark.cx, y: mark.cy }], grow: mark.r }
    default:
      throw new Error(`unknown mark shape ${mark.shape}`)
  }
}

/** `point` turned clockwise by `degrees` in +y-down coordinates: x' = x cos a - y sin a, y' = x sin a + y cos a. */
function turned(point, degrees) {
  const radians = (degrees * Math.PI) / 180
  return {
    x: point.x * Math.cos(radians) - point.y * Math.sin(radians),
    y: point.x * Math.sin(radians) + point.y * Math.cos(radians),
  }
}

/** The farthest ink of `kind` from its position, and the farthest on the x and y axes, with the kind turned by `degrees`. */
function kindExtents(kind, degrees) {
  const inks = GEOMETRY[kind].flatMap((mark) => {
    const { centres, grow } = markSpan(mark)
    return centres.map((centre) => ({ centre: turned(centre, degrees), grow }))
  })
  return {
    reach: Math.max(...inks.map(({ centre, grow }) => Math.hypot(centre.x, centre.y) + grow)),
    x: Math.max(...inks.map(({ centre, grow }) => Math.abs(centre.x) + grow)),
    y: Math.max(...inks.map(({ centre, grow }) => Math.abs(centre.y) + grow)),
  }
}

for (const kind of GLYPHS) {
  for (const degrees of REACH_ANGLES) {
    test(`symbol reach pin: the ${kind} ink at ${degrees} degrees stays within SYMBOL_REACH_PT and reaches its written distance`, () => {
      const extents = kindExtents(kind, degrees)
      const [, high] = symbolFitCorners({ x: 0, y: 0 })
      assert.ok(extents.reach <= SYMBOL_REACH_PT + 1e-9, `reach ${extents.reach} pt exceeds SYMBOL_REACH_PT`)
      assert.ok(Math.abs(extents.reach - WRITTEN_REACH[kind]) <= 1e-9, `reach ${extents.reach} pt, written ${WRITTEN_REACH[kind]} pt`)
      assert.ok(extents.x <= high.x + 1e-9, `x extent ${extents.x} pt exceeds the fit square`)
      assert.ok(extents.y <= high.y + 1e-9, `y extent ${extents.y} pt exceeds the fit square`)
    })
  }
}

test('symbol reach pin: the dagger at 0 degrees reaches exactly SYMBOL_REACH_PT, which is 5.5 pt', () => {
  assert.equal(SYMBOL_REACH_PT, 5.5)
  assert.equal(kindExtents('dagger', 0).reach, SYMBOL_REACH_PT)
})
