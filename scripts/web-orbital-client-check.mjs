// Checks the web's reading of scene orbitals (P36 S4a): the validator that the snapshot reader and the scene clipboard
// share, the clipboard v10 version choice, the chemifree-scene-12 render.scene reader for path marks, the layout index and
// the render.scene request, the commands that name an orbital, the restart list, selection, marquee, move and pivot by
// position, the hit target, fit square and tint helpers, the Orbital tool's creation and edit commands with their labels,
// fills, size and angle parsing (S4b), and the tool's presence in two web source files.
// Expected values are written out here, not computed by the code under test. The functions checked here read no clock,
// random source or network; the tool-presence rows only read two web source files.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { register } from 'node:module'
import { test } from 'node:test'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { SCENE_MODEL, isDocumentResponse, readRenderScene } = await import('../apps/web/src/lib/document-contract.ts')
const { isOrbitalFields } = await import('../apps/web/src/lib/document-contract/readers.ts')
const { sceneClipboardCopyMatches, sceneClipboardGraphicStyles, sceneClipboardPasteMapping } = await import('../apps/web/src/lib/scene-clipboard-contract.ts')
const { SceneLayoutRunner, layoutPartsOf, wantsSceneLayout } = await import('../apps/web/src/editor/scene-layout.ts')
const { stillApplicable } = await import('../apps/web/src/editor/commands.ts')
const { marqueeSelection, selectionGeometry, selectionMove, selectionTransform } = await import('../apps/web/src/editor/selection-geometry.ts')
const { RESTART_REFUSED_OPS } = await import('../apps/web/src/hooks/restart-refused-ops.ts')
const { orbitalFitCorners, orbitalHitStrokeWidth, orbitalTintColor, orbitalTranslate } = await import('../apps/web/src/editor/orbital-geometry.ts')
const { DEFAULT_ORBITAL_FILL, DEFAULT_ORBITAL_KIND, DXY_CREATION_ANGLE, ORBITAL_FILL_LABELS, ORBITAL_KIND_GLYPHS, ORBITAL_KIND_LABELS, orbitalCreationCommands, orbitalCreationCurrent, orbitalFillChoices, orbitalFillForKind, orbitalShadingAllowed } = await import('../apps/web/src/editor/orbital-creation.ts')
const { DEFAULT_ORBITAL_APPEARANCE, ORBITAL_SIZE_MESSAGE, orbitalAppearanceUnchanged, orbitalEditCommands, orbitalIsDefault, parseOrbitalSize, rotatedOrbitalAppearance } = await import('../apps/web/src/editor/orbital-edit.ts')
const { parseRotationDegrees } = await import('../apps/web/src/editor/selection-rotation.ts')
const { ORBITAL_FILLS, ORBITAL_KINDS } = await import('../apps/web/src/lib/document-contract/model.ts')

/** The nine kinds of the model, written out here rather than read from the code under test. */
const KINDS = ['s', 'oval', 'lobe', 'p', 'hybrid_plus', 'hybrid_minus', 'dz2_plus', 'dz2_minus', 'dxy']

/** An orbital object as a snapshot holds it: a p orbital of 20 pt at (10, 20), turned 45 degrees, open, in the theme colour. */
function orbitalObject(change = () => {}) {
  const object = { kind: 'orbital', id: 's8', parent: null, orbital: 'p', position: { x: 10, y: 20 }, size: 20, angle_deg: 45, fill: 'open', color: null }
  change(object)
  return object
}

/** The same orbital as a v10 clipboard object, which has exactly eight keys: it carries no `parent`. */
function clipboardOrbital(change = () => {}) {
  const object = orbitalObject(change)
  delete object.parent
  return object
}

/** A symbol object as a snapshot holds it: a plus at (10, 20), turned 45 degrees, in the theme colour. */
function symbolObject() {
  return { kind: 'symbol', id: 's8', parent: null, symbol: 'plus', position: { x: 10, y: 20 }, angle_deg: 45, color: null }
}

/** The same symbol as a clipboard object, which has exactly six keys: it carries no `parent`. */
function clipboardSymbol() {
  const object = symbolObject()
  delete object.parent
  return object
}

/** Stands in for negative zero while the payload is serialised, since JSON.stringify writes -0 as 0. */
const NEGATIVE_ZERO_MARK = 'negative-zero-mark'

/** Clipboard text of `version` whose forest is `objects`, each a root with no links, under the scene-cut settings. */
function clipboardText(version, ...objects) {
  const payload = { format: 'chemifree.clipboard', version, kind: 'graphics', settings: sceneCutSource().document.settings,
    roots: objects.map((object) => object.id), objects, references: [] }
  return JSON.stringify(payload, (_key, value) => (Object.is(value, -0) ? NEGATIVE_ZERO_MARK : value))
    .replaceAll(`"${NEGATIVE_ZERO_MARK}"`, '-0')
}

/** The scene-cut reply with `objects` appended as the last objects and roots, in order, so the tree order stays valid. */
function withRootObjects(reply, ...objects) {
  reply.document.scene.objects.push(...objects)
  reply.document.scene.roots.push(...objects.map((object) => object.id))
  return reply
}

/** The scene-cut drawing with the orbital s8 appended as a root; `change` may edit the orbital first. */
function drawingWithOrbital(change) {
  return withRootObjects(sceneCutSource(), orbitalObject(change)).document
}

/** A selection of the given scene objects, with no atom or bond. */
function selectionOf(...objects) {
  return { objects, atoms: [], bonds: [] }
}

/*
 * Each row changes one orbital and says whether the shared validator, the snapshot reader and the v10 clipboard reader all
 * accept it. A row that changes nothing is the default orbital, which every reader accepts.
 */
const VALIDATOR_ROWS = [
  ['the theme colour', () => {}, true],
  ['a canonical colour', (object) => { object.color = '#1A2B3C' }, true],
  ['the lower size bound of 4 pt', (object) => { object.size = 4 }, true],
  ['the upper size bound of 200 pt', (object) => { object.size = 200 }, true],
  ['a size of 3.99 pt', (object) => { object.size = 3.99 }, false],
  ['a size of 200.01 pt', (object) => { object.size = 200.01 }, false],
  ['a size given as text', (object) => { object.size = '20' }, false],
  ['a non-finite size', (object) => { object.size = Number.NaN }, false],
  ['an angle just below 360 degrees', (object) => { object.angle_deg = 359.99 }, true],
  ['an angle of 360 degrees', (object) => { object.angle_deg = 360 }, false],
  ['an angle of negative zero', (object) => { object.angle_deg = -0 }, false],
  ['a negative angle', (object) => { object.angle_deg = -1 }, false],
  ['a non-finite angle', (object) => { object.angle_deg = Number.NaN }, false],
  ['a lowercase colour', (object) => { object.color = '#ff0000' }, false],
  ['a three-digit colour', (object) => { object.color = '#ABC' }, false],
  ['a missing colour', (object) => { delete object.color }, false],
  ['an unknown kind', (object) => { object.orbital = 'star' }, false],
  ['an unknown fill', (object) => { object.fill = 'gradient' }, false],
  ['positions on the -100000 and 100000 pt bounds', (object) => { object.position = { x: -100000, y: 100000 } }, true],
  ['a position x of 100001 pt', (object) => { object.position = { x: 100001, y: 0 } }, false],
]

/** Each kind with a fill, and whether the readers accept it: shading is allowed only on s, oval, lobe and p. */
const KIND_FILL_ROWS = [
  ['s', 'open', true], ['s', 'filled', true], ['s', 'shaded', true],
  ['oval', 'open', true], ['oval', 'filled', true], ['oval', 'shaded', true],
  ['lobe', 'open', true], ['lobe', 'filled', true], ['lobe', 'shaded', true],
  ['p', 'open', true], ['p', 'filled', true], ['p', 'shaded', true],
  ['hybrid_plus', 'open', true], ['hybrid_plus', 'filled', true], ['hybrid_plus', 'shaded', false],
  ['hybrid_minus', 'open', true], ['hybrid_minus', 'filled', true], ['hybrid_minus', 'shaded', false],
  ['dz2_plus', 'open', true], ['dz2_plus', 'filled', true], ['dz2_plus', 'shaded', false],
  ['dz2_minus', 'open', true], ['dz2_minus', 'filled', true], ['dz2_minus', 'shaded', false],
  ['dxy', 'open', true], ['dxy', 'filled', true], ['dxy', 'shaded', false],
]

const KIND_FILL_CASES = KIND_FILL_ROWS.map(([kind, fill, accepted]) => [
  `${fill} fill on the ${kind} kind`, (object) => { object.orbital = kind; object.fill = fill }, accepted,
])

test('readers share one orbital validator: the reply without an orbital is a valid snapshot', () => {
  assert.equal(isDocumentResponse(sceneCutSource()), true)
})

for (const [name, change, accepted] of [...VALIDATOR_ROWS, ...KIND_FILL_CASES]) {
  test(`readers share one orbital validator: ${name}`, () => {
    assert.deepStrictEqual(
      {
        validator: isOrbitalFields(orbitalObject(change)),
        snapshot: isDocumentResponse(withRootObjects(sceneCutSource(), orbitalObject(change))),
        clipboard: sceneClipboardGraphicStyles(clipboardText(10, clipboardOrbital(change))) !== null,
      },
      { validator: accepted, snapshot: accepted, clipboard: accepted },
    )
  })
}

test('clipboard v10 reader: an orbital with an extra key is refused', () => {
  assert.equal(sceneClipboardGraphicStyles(clipboardText(10, clipboardOrbital((object) => { object.extra = 1 }))), null)
})

for (const version of [8, 9]) {
  test(`clipboard v10 reader: an orbital in a version ${version} payload is refused`, () => {
    assert.equal(sceneClipboardGraphicStyles(clipboardText(version, clipboardOrbital())), null)
  })
}

test('clipboard v10 reader: a version 11 payload with an orbital is refused', () => {
  assert.equal(sceneClipboardGraphicStyles(clipboardText(11, clipboardOrbital())), null)
})

test('clipboard v10 reader: a version 10 payload may carry a symbol', () => {
  assert.deepStrictEqual(sceneClipboardGraphicStyles(clipboardText(10, clipboardSymbol())), [])
})

test('clipboard v10 reader: a version 10 payload with a symbol and an orbital is accepted', () => {
  assert.deepStrictEqual(sceneClipboardGraphicStyles(clipboardText(10, clipboardSymbol(), clipboardOrbital((object) => { object.id = 's9' }))), [])
})

test('clipboard v10 copy check: a copy of an orbital is a version 10 payload', () => {
  const document = drawingWithOrbital()
  assert.equal(sceneClipboardCopyMatches(clipboardText(10, clipboardOrbital()), selectionOf('s8'), ['s8'], selectionOf('s8'), document, document.settings), true)
})

test('clipboard v10 copy check: a copy of an orbital is refused as a version 9 payload', () => {
  const document = drawingWithOrbital()
  assert.equal(sceneClipboardCopyMatches(clipboardText(9, clipboardOrbital()), selectionOf('s8'), ['s8'], selectionOf('s8'), document, document.settings), false)
})

test('clipboard v10 copy check: a copy of a symbol alone stays a version 9 payload', () => {
  const document = withRootObjects(sceneCutSource(), symbolObject()).document
  assert.equal(sceneClipboardCopyMatches(clipboardText(9, clipboardSymbol()), selectionOf('s8'), ['s8'], selectionOf('s8'), document, document.settings), true)
})

test('clipboard v10 copy check: a copy of a symbol alone is refused as a version 10 payload', () => {
  const document = withRootObjects(sceneCutSource(), symbolObject()).document
  assert.equal(sceneClipboardCopyMatches(clipboardText(10, clipboardSymbol()), selectionOf('s8'), ['s8'], selectionOf('s8'), document, document.settings), false)
})

test('clipboard v10 copy check: a copy of a symbol and an orbital is a version 10 payload', () => {
  const document = withRootObjects(sceneCutSource(), symbolObject(), orbitalObject((object) => { object.id = 's9' })).document
  const text = clipboardText(10, clipboardSymbol(), clipboardOrbital((object) => { object.id = 's9' }))
  assert.equal(sceneClipboardCopyMatches(text, selectionOf('s8', 's9'), ['s8', 's9'], selectionOf('s8', 's9'), document, document.settings), true)
})

const PASTE_OFFSET = { x: 5, y: -3 }

/** The drawing after the paste of the orbital s8 as s9, moved by PASTE_OFFSET; `change` edits the pasted orbital before it is added. */
function drawingAfterOrbitalPaste(change = () => {}) {
  const document = drawingWithOrbital()
  const pasted = orbitalObject((object) => { object.id = 's9'; object.position = { x: 15, y: 17 } })
  change(pasted)
  document.scene.objects.push(pasted)
  document.scene.roots.push('s9')
  document.selection = selectionOf('s9')
  return document
}

const pasteMapping = () => ({ objects: [{ source: 's8', target: 's9' }] })

test('clipboard v10 paste check: an orbital moved by the offset is pasted as its new id', () => {
  const before = drawingWithOrbital()
  assert.deepStrictEqual(
    sceneClipboardPasteMapping(clipboardText(10, clipboardOrbital()), pasteMapping(), PASTE_OFFSET, before, drawingAfterOrbitalPaste(), before.settings),
    [{ source: 's8', target: 's9' }],
  )
})

const MISPLACED_ORBITAL_PASTES = [
  ['its position is not moved by the offset', (pasted) => { pasted.position = { x: 10, y: 20 } }],
  ['its position is moved by another offset', (pasted) => { pasted.position = { x: 16, y: 17 } }],
  ['its kind changes', (pasted) => { pasted.orbital = 'lobe' }],
  ['its size changes', (pasted) => { pasted.size = 21 }],
  ['its angle changes', (pasted) => { pasted.angle_deg = 46 }],
  ['its fill changes', (pasted) => { pasted.fill = 'filled' }],
  ['its colour changes', (pasted) => { pasted.color = '#1A2B3C' }],
]

for (const [name, change] of MISPLACED_ORBITAL_PASTES) {
  test(`clipboard v10 paste check: a pasted orbital is refused when ${name}`, () => {
    const before = drawingWithOrbital()
    assert.equal(
      sceneClipboardPasteMapping(clipboardText(10, clipboardOrbital()), pasteMapping(), PASTE_OFFSET, before, drawingAfterOrbitalPaste(change), before.settings),
      null,
    )
  })
}

/** The path of the up lobe of a 20 pt orbital at the origin, as render.scene writes it: absolute M, C and Z commands. */
const UP_LOBE = 'M 0 0 C -11 -6 -8 -20 0 -20 C 8 -20 11 -6 0 0 Z'
/** The path of the down lobe, which is the up lobe turned half a turn. */
const DOWN_LOBE = 'M 0 0 C 11 6 8 20 0 20 C -8 20 -11 6 0 0 Z'

/** A p orbital layout at the origin: the up lobe solid, the down lobe open, in the theme colour. `change` may edit the fresh layout. */
function orbitalLayout(change = () => {}) {
  const layout = {
    kind: 'orbital', id: 's8',
    marks: [{ shape: 'path', d: UP_LOBE, fill: 'solid', width: 1 }, { shape: 'path', d: DOWN_LOBE, fill: 'none', width: 1 }],
    color: null,
  }
  change(layout)
  return layout
}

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

const ACCEPTED_ORBITAL_LAYOUTS = [
  ['a stored colour', (layout) => { layout.color = '#1A2B3C' }],
  ['the theme colour', () => {}],
  ['a part filled with the tint', (layout) => { layout.marks[0].fill = 'tint' }],
]

for (const [name, change] of ACCEPTED_ORBITAL_LAYOUTS) {
  test(`render.scene reads orbital layouts: ${name}`, () => {
    const scene = readRenderScene(renderReply([orbitalLayout(change)]), 'drawing')
    assert.notEqual(scene, null)
    assert.deepStrictEqual(scene.objects, [orbitalLayout(change)])
  })
}

test('render.scene reads orbital layouts: refuses a chemifree-scene-8 reply', () => {
  const reply = renderReply([orbitalLayout()])
  reply.model_id = 'chemifree-scene-8'
  assert.equal(readRenderScene(reply, 'drawing'), null)
})

/** Each row breaks one part of a well-formed orbital layout, and the whole reply must then be refused. */
const MALFORMED_ORBITAL_LAYOUTS = [
  ['a missing colour', (layout) => { delete layout.color }],
  ['an empty mark list', (layout) => { layout.marks = [] }],
  ['a part of an unknown shape', (layout) => { layout.marks[0].shape = 'arc' }],
  ['a lowercase colour', (layout) => { layout.color = '#ff0000' }],
  ['a part with no width', (layout) => { delete layout.marks[0].width }],
  ['a part with a width of 0', (layout) => { layout.marks[0].width = 0 }],
  ['a part with a gradient fill', (layout) => { layout.marks[0].fill = 'gradient' }],
  ['a path that starts with a lowercase m', (layout) => { layout.marks[0].d = 'm 0 0 C -11 -6 -8 -20 0 -20 C 8 -20 11 -6 0 0 Z' }],
  ['a path with a lowercase c segment', (layout) => { layout.marks[0].d = 'M 0 0 c -11 -6 -8 -20 0 -20 C 8 -20 11 -6 0 0 Z' }],
  ['a path with an L segment', (layout) => { layout.marks[0].d = 'M 0 0 L -11 -6 -8 -20 0 -20 C 8 -20 11 -6 0 0 Z' }],
  ['a number with an exponent', (layout) => { layout.marks[0].d = 'M 0 0 C -1.1e1 -6 -8 -20 0 -20 C 8 -20 11 -6 0 0 Z' }],
  ['a path without Z', (layout) => { layout.marks[0].d = 'M 0 0 C -11 -6 -8 -20 0 -20 C 8 -20 11 -6 0 0' }],
  ['a segment one argument short', (layout) => { layout.marks[0].d = 'M 0 0 C -11 -6 -8 -20 0 -20 C 8 -20 11 -6 0 Z' }],
  ['a segment one argument too long', (layout) => { layout.marks[0].d = 'M 0 0 C -11 -6 -8 -20 0 -20 C 8 -20 11 -6 0 0 0 Z' }],
  ['a path with no segment', (layout) => { layout.marks[0].d = 'M 0 0 Z' }],
]

for (const [name, change] of MALFORMED_ORBITAL_LAYOUTS) {
  test(`render.scene reads orbital layouts: refuses ${name}`, () => {
    assert.equal(readRenderScene(renderReply([orbitalLayout(change)]), 'drawing'), null)
  })
}

const flush = () => new Promise((resolve) => setImmediate(resolve))

/** A drawing on screen that holds only the orbital s8, so nothing else asks for the layout. */
function orbitalOnlyDrawing() {
  return { id: 'd', revision: 1, scene: { objects: [{ kind: 'orbital', id: 's8' }] } }
}

/** A render.scene answer for the drawing 'd' at revision 1, whose paint list holds the orbital s8. */
function orbitalAnswer() {
  return {
    model: SCENE_MODEL, fontTable: 'fonts', viewBox: { x: 0, y: 0, width: 100, height: 50 },
    snapshot: { documentId: 'd', revision: 1 }, objects: [orbitalLayout()], notLaidOut: [], pages: null,
  }
}

test('an orbital-only drawing asks for a layout: the orbital counts as a graphic part', () => {
  assert.deepStrictEqual(layoutPartsOf(orbitalOnlyDrawing()), { graphics: true, pages: false })
  assert.equal(wantsSceneLayout(orbitalOnlyDrawing()), true)
})

test('an orbital-only drawing asks for a layout, and the answer exposes the orbital by id', async () => {
  const asked = []
  const runner = new SceneLayoutRunner({
    document: orbitalOnlyDrawing(),
    generation: 1,
    render: async (documentId) => {
      asked.push(documentId)
      return orbitalAnswer()
    },
  })
  runner.attach()
  await flush()
  assert.deepStrictEqual(asked, ['d'])
  const { layout } = runner.getState()
  assert.notEqual(layout, null)
  assert.deepStrictEqual([...layout.orbitals.keys()], ['s8'])
  assert.deepStrictEqual(layout.orbitals.get('s8'), orbitalLayout())
})

const UPDATE_ORBITAL = { op: 'update_orbital', object: 's8', size: 30, angle_deg: 90, fill: 'filled', color: null }
const ADD_ORBITAL = { op: 'add_orbital', orbital: 'p', position: { x: 1, y: 2 }, size: 20, angle_deg: 0, fill: 'open', color: null }

test('referenced ids: an update_orbital of an orbital on the screen is still applicable', () => {
  assert.deepStrictEqual(stillApplicable([UPDATE_ORBITAL], drawingWithOrbital()), [UPDATE_ORBITAL])
})

test('referenced ids: an update_orbital of a removed orbital lapses', () => {
  assert.equal(stillApplicable([{ ...UPDATE_ORBITAL, object: 's99' }], drawingWithOrbital()), null)
})

test('referenced ids: an add_orbital into a group on the screen is still applicable', () => {
  const command = { ...ADD_ORBITAL, parent: 's3' }
  assert.deepStrictEqual(stillApplicable([command], drawingWithOrbital()), [command])
})

test('referenced ids: an add_orbital into a removed group lapses', () => {
  assert.equal(stillApplicable([{ ...ADD_ORBITAL, parent: 's99' }], drawingWithOrbital()), null)
})

test('referenced ids: an add_orbital into an object created earlier in the same transaction is applicable', () => {
  const command = { ...ADD_ORBITAL, parent: '$0' }
  assert.deepStrictEqual(stillApplicable([command], drawingWithOrbital()), [command])
})

test('referenced ids: an add_orbital at the page root names no object and is applicable', () => {
  assert.deepStrictEqual(stillApplicable([ADD_ORBITAL], drawingWithOrbital()), [ADD_ORBITAL])
})

test('restart refuses update_orbital', () => {
  assert.equal(RESTART_REFUSED_OPS.has('update_orbital'), true)
})

test('restart does not refuse add_orbital, which creates an orbital rather than editing one', () => {
  assert.equal(RESTART_REFUSED_OPS.has('add_orbital'), false)
})

test('selection scope lists an orbital among the objects alone, with no placement or graphic', () => {
  assert.deepStrictEqual(selectionGeometry(drawingWithOrbital(), new Set(['s8']), null), {
    objects: new Set(['s8']), positions: new Map(), graphics: new Set(),
  })
})

/*
 * [name, drag start, drag end, selected]: an orbital is selected by its position alone, with edges inclusive. The orbital at
 * (10, 20) is a p orbital of 20 pt, so its lobes reach 20 pt above and below the position; a marquee that holds only part
 * of those lobes misses it.
 */
const ORBITAL_MARQUEE_ROWS = [
  ['a marquee around the position selects it, though the lobes reach out of it', { x: 9, y: 19 }, { x: 11, y: 21 }, ['s8']],
  ['a marquee whose bottom-right corner is the position includes it', { x: 0, y: 0 }, { x: 10, y: 20 }, ['s8']],
  ['a marquee that stops just short of the position misses it', { x: 0, y: 0 }, { x: 9.99, y: 20 }, []],
  ['a marquee over the lobe below the position misses it', { x: 5, y: 21 }, { x: 15, y: 45 }, []],
]

for (const [name, start, end, selected] of ORBITAL_MARQUEE_ROWS) {
  test(`selection, marquee, move and pivot count the orbital position: marquee, ${name}`, () => {
    assert.deepStrictEqual(marqueeSelection(drawingWithOrbital(), null, start, end, new Set(), false, true), new Set(selected))
  })
}

test('selection, marquee, move and pivot count the orbital position: a lone orbital moves as one move_selection', () => {
  assert.deepStrictEqual(selectionMove(drawingWithOrbital(), new Set(['s8']), null, { x: 5, y: 7 }), [{
    op: 'move_selection', selection: selectionOf('s8'), delta: { x: 5, y: 7 },
  }])
})

test('selection, marquee, move and pivot count the orbital position: the pivot of a lone orbital is its position', () => {
  assert.deepStrictEqual(selectionTransform(drawingWithOrbital(), new Set(['s8']), null, { type: 'rotate', degrees: 90 }), [{
    op: 'transform_selection', selection: selectionOf('s8'), transform: { type: 'rotate', degrees: 90 }, pivot: { x: 10, y: 20 },
  }])
})

test('selection, marquee, move and pivot count the orbital position: the pivot of an orbital and a graphic is the centre of both', () => {
  // The graphic s6 runs from (1, 2) to (31, 2), so the box of both points spans x 1 to 31 and y 2 to 20.
  const commands = selectionTransform(drawingWithOrbital(), new Set(['s8', 's6']), null, { type: 'rotate', degrees: 90 })
  assert.deepStrictEqual(commands?.map((command) => command.pivot), [{ x: 16, y: 11 }])
})

for (const [unitsPerPixel, width] of [[0, 0], [0.5, 5], [1, 10], [2, 20]]) {
  test(`orbital hit target: at ${unitsPerPixel} pt per pixel the hit stroke is ${width} pt wide`, () => {
    assert.equal(orbitalHitStrokeWidth(unitsPerPixel), width)
  })
}

test('orbital tint: a theme tint mixes the foreground 30% over the background', () => {
  assert.equal(orbitalTintColor(null), 'color-mix(in srgb, var(--foreground) 30%, var(--background))')
})

test('orbital tint: a stored colour is mixed 30% over the background', () => {
  assert.equal(orbitalTintColor('#1A2B3C'), 'color-mix(in srgb, #1A2B3C 30%, var(--background))')
})

test('orbital drag: a null delta leaves the orbital untransformed', () => {
  assert.equal(orbitalTranslate(null), undefined)
})

test('orbital drag: a delta becomes an SVG translate', () => {
  assert.equal(orbitalTranslate({ x: 3, y: -4 }), 'translate(3 -4)')
})

/** The sizes every part is checked at: the smallest, a typical and the largest size of the model. */
const FIT_SIZES = [4, 20, 200]
/** Every 15 degrees of turn, from 0 to 345. */
const FIT_ANGLES = [0, 15, 30, 45, 60, 75, 90, 105, 120, 135, 150, 165, 180, 195, 210, 225, 240, 255, 270, 285, 300, 315, 330, 345]
/** The nucleus of the fit rows, off the origin so that a wrong offset shows. */
const FIT_POSITION = { x: 10, y: -4 }
/** The cubic constant of a quarter ellipse. */
const KAPPA = 0.5522847498

/**
 * The parts of each kind, written from the P36 S4a orbital geometry: a lobe of `factor` times the size turned `turn` degrees
 * clockwise about the nucleus (0 up, 90 right, 180 down, 270 left), or an ellipse with semi-axes `across` and `down` times the size.
 */
const KIND_PARTS = {
  s: [{ ellipse: { across: 0.5, down: 0.5 } }],
  oval: [{ ellipse: { across: 1 / 3, down: 1 / 2 } }],
  lobe: [{ lobe: { turn: 0, factor: 1 } }],
  p: [{ lobe: { turn: 0, factor: 1 } }, { lobe: { turn: 180, factor: 1 } }],
  hybrid_plus: [{ lobe: { turn: 0, factor: 1 } }, { lobe: { turn: 180, factor: 0.35 } }],
  hybrid_minus: [{ lobe: { turn: 0, factor: 1 } }, { lobe: { turn: 180, factor: 0.35 } }],
  dz2_plus: [{ lobe: { turn: 0, factor: 1 } }, { lobe: { turn: 180, factor: 1 } }, { ellipse: { across: 0.45, down: 0.15 } }],
  dz2_minus: [{ lobe: { turn: 0, factor: 1 } }, { lobe: { turn: 180, factor: 1 } }, { ellipse: { across: 0.45, down: 0.15 } }],
  dxy: [{ lobe: { turn: 0, factor: 1 } }, { lobe: { turn: 90, factor: 1 } }, { lobe: { turn: 180, factor: 1 } }, { lobe: { turn: 270, factor: 1 } }],
}

/** A point as an object, the form the fit checks read. */
const at = (x, y) => ({ x, y })

/** The six control points of a lobe of length `length` pointing along local -y, from its path M 0 0 C ... C ... Z. */
function lobeControls(length) {
  return [
    at(0, 0), at(-0.55 * length, -0.3 * length), at(-0.4 * length, -length),
    at(0, -length), at(0.4 * length, -length), at(0.55 * length, -0.3 * length),
  ]
}

/** The twelve control points of an ellipse with semi-axes `across` (x) and `down` (y): the ends and handles of its four arcs. */
function ellipseControls(across, down) {
  return [
    at(across, 0), at(across, KAPPA * down), at(KAPPA * across, down), at(0, down),
    at(-KAPPA * across, down), at(-across, KAPPA * down), at(-across, 0), at(-across, -KAPPA * down),
    at(-KAPPA * across, -down), at(0, -down), at(KAPPA * across, -down), at(across, -KAPPA * down),
  ]
}

/** `point` turned clockwise by `degrees` in +y-down coordinates: x' = x cos a - y sin a, y' = x sin a + y cos a. */
function turned(point, degrees) {
  const radians = (degrees * Math.PI) / 180
  return { x: point.x * Math.cos(radians) - point.y * Math.sin(radians), y: point.x * Math.sin(radians) + point.y * Math.cos(radians) }
}

/** Every control point of `kind` at `size`, turned `angle` degrees about the nucleus and placed at FIT_POSITION. */
function controlPoints(kind, size, angle) {
  const local = KIND_PARTS[kind].flatMap((part) => (part.lobe
    ? lobeControls(part.lobe.factor * size).map((point) => turned(point, part.lobe.turn))
    : ellipseControls(part.ellipse.across * size, part.ellipse.down * size)))
  return local.map((point) => {
    const rotated = turned(point, angle)
    return { x: FIT_POSITION.x + rotated.x, y: FIT_POSITION.y + rotated.y }
  })
}

/** The control points of `kind` that leave the fit square once each is grown by the 0.5 pt half stroke on every side. */
function controlPointsOutsideFit(kind) {
  return FIT_SIZES.flatMap((size) => {
    const [low, high] = orbitalFitCorners(FIT_POSITION, size)
    return FIT_ANGLES.flatMap((angle) => controlPoints(kind, size, angle)
      .filter((point) => point.x - 0.5 < low.x || point.x + 0.5 > high.x || point.y - 0.5 < low.y || point.y + 0.5 > high.y)
      .map((point) => ({ size, angle, point })))
  })
}

for (const kind of KINDS) {
  test(`orbital fit: every control point of the ${kind} kind, with its half stroke, lies in the fit square at every angle and size`, () => {
    assert.deepStrictEqual(controlPointsOutsideFit(kind), [])
  })
}

const CANVAS_SOURCE = readFileSync(new URL('../apps/web/src/editor/structure-canvas.tsx', import.meta.url), 'utf8')
const WORKSPACE_SOURCE = readFileSync(new URL('../apps/web/src/components/document-workspace.tsx', import.meta.url), 'utf8')

test('orbital tool (S4b): the Tool union in structure-canvas.tsx names the existing tools and orbital', () => {
  const union = CANVAS_SOURCE.match(/^export type Tool = (.+)$/m)?.[1] ?? ''
  assert.match(union, /'symbol'/)
  assert.match(union, /'orbital'/)
})

test('orbital tool (S4b): the TOOLS list in document-workspace.tsx has the Orbital entry with key O', () => {
  const tools = WORKSPACE_SOURCE.match(/const TOOLS: [^=]*= \[([\s\S]*?)\n\]/)?.[1] ?? ''
  assert.match(tools, /value: 'symbol'/)
  assert.match(tools, /\{ value: 'orbital', labelKey: 'tool\.orbital', key: 'O',/)
  const en = readFileSync(new URL('../apps/web/src/lib/i18n/en.ts', import.meta.url), 'utf8')
  assert.match(en, /'tool\.orbital': 'Orbital',/)
})

/*
 * The S4b tool and form writers. The expected values are written out from CONTRACT.md "Orbitals (P36 S4a)" and the P36 S4b
 * lead decisions, not read from the code under test.
 */

const LATEST = drawingWithOrbital()

/** The kinds that may be shaded, in contract order. */
const SHADING_KINDS = ['s', 'oval', 'lobe', 'p']

/** The kinds that refuse shading, in contract order. */
const NO_SHADE_KINDS = ['hybrid_plus', 'hybrid_minus', 'dz2_plus', 'dz2_minus', 'dxy']

/** The fills the picker offers for each kind: Shaded only where the kind may be shaded. */
const FILL_CHOICES = {
  s: ['open', 'filled', 'shaded'],
  oval: ['open', 'filled', 'shaded'],
  lobe: ['open', 'filled', 'shaded'],
  p: ['open', 'filled', 'shaded'],
  hybrid_plus: ['open', 'filled'],
  hybrid_minus: ['open', 'filled'],
  dz2_plus: ['open', 'filled'],
  dz2_minus: ['open', 'filled'],
  dxy: ['open', 'filled'],
}

/** The accessible name and the short label of each kind; the minus signs are U+2212 and the superscript two is U+00B2. */
const KIND_NAMES = [
  ['s', 's orbital', 's'],
  ['oval', 'Oval', 'oval'],
  ['lobe', 'Lobe', 'lobe'],
  ['p', 'p orbital', 'p'],
  ['hybrid_plus', 'Hybrid plus', 'sp+'],
  ['hybrid_minus', 'Hybrid minus', 'sp−'],
  ['dz2_plus', 'dz2 plus', 'dz²+'],
  ['dz2_minus', 'dz2 minus', 'dz²−'],
  ['dxy', 'dxy orbital', 'dxy'],
]

test('orbital tool: the model lists the nine kinds in contract order and the three fills', () => {
  assert.deepStrictEqual({ kinds: ORBITAL_KINDS, fills: ORBITAL_FILLS }, { kinds: KINDS, fills: ['open', 'filled', 'shaded'] })
})

test('orbital tool: the two shading lists name each of the nine kinds once, in contract order', () => {
  assert.deepStrictEqual([...SHADING_KINDS, ...NO_SHADE_KINDS], KINDS)
})

test('orbital tool: the tool starts with a p orbital, open, and a dxy turned 45 degrees', () => {
  assert.deepStrictEqual({ kind: DEFAULT_ORBITAL_KIND, fill: DEFAULT_ORBITAL_FILL, dxyAngle: DXY_CREATION_ANGLE }, { kind: 'p', fill: 'open', dxyAngle: 45 })
})

for (const [kind, label, glyph] of KIND_NAMES) {
  test(`orbital tool: the ${kind} kind is named "${label}" with the short label "${glyph}"`, () => {
    assert.deepStrictEqual({ label: ORBITAL_KIND_LABELS[kind], glyph: ORBITAL_KIND_GLYPHS[kind] }, { label, glyph })
  })
}

test('orbital tool: the kind labels and short labels follow the contract order', () => {
  assert.deepStrictEqual(Object.keys(ORBITAL_KIND_LABELS), KINDS)
  assert.deepStrictEqual(Object.keys(ORBITAL_KIND_GLYPHS), KINDS)
})

test('orbital tool: the fill labels are Open, Filled and Shaded', () => {
  assert.deepStrictEqual(ORBITAL_FILL_LABELS, { open: 'Open', filled: 'Filled', shaded: 'Shaded' })
})

for (const kind of SHADING_KINDS) {
  test(`orbital tool: the ${kind} kind may be shaded`, () => {
    assert.equal(orbitalShadingAllowed(kind), true)
  })
  test(`orbital tool: a shaded fill stays shaded when the tool switches to the ${kind} kind`, () => {
    assert.equal(orbitalFillForKind(kind, 'shaded'), 'shaded')
  })
}

for (const kind of NO_SHADE_KINDS) {
  test(`orbital tool: the ${kind} kind refuses shading`, () => {
    assert.equal(orbitalShadingAllowed(kind), false)
  })
  test(`orbital tool: a shaded fill falls back to filled when the tool switches to the ${kind} kind`, () => {
    assert.equal(orbitalFillForKind(kind, 'shaded'), 'filled')
  })
}

for (const kind of KINDS) {
  test(`orbital tool: the ${kind} kind offers the fills ${FILL_CHOICES[kind].join(', ')}`, () => {
    assert.deepStrictEqual(orbitalFillChoices(kind), FILL_CHOICES[kind])
  })
  test(`orbital tool: an open or filled fill is kept when the tool switches to the ${kind} kind`, () => {
    assert.deepStrictEqual([orbitalFillForKind(kind, 'open'), orbitalFillForKind(kind, 'filled')], ['open', 'filled'])
  })
}

/** A press-time creation over the latest drawing: a p orbital, open, at (12.5, -30) pt, in service process 1, with `change` applied. */
function pressedCreation(change = {}) {
  return { documentId: LATEST.id, revision: LATEST.revision, serviceGeneration: 1, orbital: 'p', fill: 'open', position: { x: 12.5, y: -30 }, ...change }
}

/** The kinds whose creation carries no angle: every kind except dxy. */
const ANGLE_FREE_KINDS = ['s', 'oval', 'lobe', 'p', 'hybrid_plus', 'hybrid_minus', 'dz2_plus', 'dz2_minus']

for (const kind of ANGLE_FREE_KINDS) {
  for (const fill of FILL_CHOICES[kind]) {
    test(`orbital creation: a ${fill} ${kind} orbital is one add_orbital at the clicked point with no angle`, () => {
      assert.deepStrictEqual(orbitalCreationCommands(LATEST, pressedCreation({ orbital: kind, fill })), [
        { op: 'add_orbital', orbital: kind, position: { x: 12.5, y: -30 }, fill },
      ])
    })
  }
}

for (const fill of FILL_CHOICES.dxy) {
  test(`orbital creation: a ${fill} dxy orbital is one add_orbital turned 45 degrees`, () => {
    assert.deepStrictEqual(orbitalCreationCommands(LATEST, pressedCreation({ orbital: 'dxy', fill })), [
      { op: 'add_orbital', orbital: 'dxy', position: { x: 12.5, y: -30 }, fill, angle_deg: 45 },
    ])
  })
}

test('orbital creation: an add_orbital carries no size, colour or angle key, so the model defaults apply', () => {
  const commands = orbitalCreationCommands(LATEST, pressedCreation())
  assert.notEqual(commands, null)
  assert.deepStrictEqual(Object.keys(commands[0]).sort(), ['fill', 'op', 'orbital', 'position'])
})

test('orbital creation: the add_orbital carries a copy of the press-time position', () => {
  const creation = pressedCreation()
  const commands = orbitalCreationCommands(LATEST, creation)
  assert.notEqual(commands, null)
  assert.notStrictEqual(commands[0].position, creation.position)
})

const CREATION_REFUSALS = [
  ['a shaded hybrid_plus orbital', { orbital: 'hybrid_plus', fill: 'shaded' }],
  ['a shaded hybrid_minus orbital', { orbital: 'hybrid_minus', fill: 'shaded' }],
  ['a shaded dz2_plus orbital', { orbital: 'dz2_plus', fill: 'shaded' }],
  ['a shaded dz2_minus orbital', { orbital: 'dz2_minus', fill: 'shaded' }],
  ['a shaded dxy orbital', { orbital: 'dxy', fill: 'shaded' }],
  ['another document', { documentId: 'other-document' }],
  ['a revision one behind the drawing', { revision: LATEST.revision - 1 }],
  ['an unknown kind', { orbital: 'd' }],
  ['an unknown fill', { fill: 'striped' }],
  ['an x position of 100000.01 pt', { position: { x: 100000.01, y: 0 } }],
  ['a y position of -100000.01 pt', { position: { x: 0, y: -100000.01 } }],
  ['a y position of NaN', { position: { x: 0, y: Number.NaN } }],
  ['an x position of Infinity', { position: { x: Number.POSITIVE_INFINITY, y: 0 } }],
]

for (const [name, change] of CREATION_REFUSALS) {
  test(`orbital creation: ${name} is refused`, () => {
    assert.equal(orbitalCreationCommands(LATEST, pressedCreation(change)), null)
  })
}

test('orbital creation: a position on the 100000 pt bounds is accepted', () => {
  assert.deepStrictEqual(orbitalCreationCommands(LATEST, pressedCreation({ position: { x: 100000, y: -100000 } })), [
    { op: 'add_orbital', orbital: 'p', position: { x: 100000, y: -100000 }, fill: 'open' },
  ])
})

test('orbital creation: a press-time record is current while the document, kind, fill and service process are unchanged', () => {
  assert.equal(orbitalCreationCurrent(LATEST, 'p', 'open', 1, pressedCreation()), true)
})

/** Each change to what the press saw: the current document, the kind, the fill or the service process. */
const CURRENCY_REFUSALS = [
  ['another document id', { ...LATEST, id: 'other-document' }, 'p', 'open', 1],
  ['another revision', { ...LATEST, revision: LATEST.revision + 1 }, 'p', 'open', 1],
  ['another kind', LATEST, 's', 'open', 1],
  ['another fill', LATEST, 'p', 'filled', 1],
  ['another service process', LATEST, 'p', 'open', 2],
  ['no kind', LATEST, undefined, 'open', 1],
  ['no fill', LATEST, 'p', undefined, 1],
]

for (const [name, document, kind, fill, serviceGeneration] of CURRENCY_REFUSALS) {
  test(`orbital creation: a press-time record is not current after ${name}`, () => {
    assert.equal(orbitalCreationCurrent(document, kind, fill, serviceGeneration, pressedCreation()), false)
  })
}

for (const [text, size] of [['4', 4], ['200', 200], [' 20 ', 20], ['1e2', 100], ['20.5', 20.5]]) {
  test(`orbital edits: the size text ${JSON.stringify(text)} parses to ${size} pt`, () => {
    assert.equal(parseOrbitalSize(text), size)
  })
}

for (const text of ['3.99', '200.01', '0', '-20', '', '   ', 'abc', '20pt', 'NaN', 'Infinity', '1e999', '0x14', '0b10100']) {
  test(`orbital edits: the size text ${JSON.stringify(text)} is refused, never 0`, () => {
    assert.equal(parseOrbitalSize(text), null)
  })
}

test('orbital edits: the size message names the 4 to 200 pt range', () => {
  assert.equal(ORBITAL_SIZE_MESSAGE, 'Enter a size from 4 to 200 pt.')
})

test('orbital edits: an empty angle is refused by the angle parser', () => {
  assert.equal(parseRotationDegrees(''), null)
})

test('orbital edits: an angle of letters is refused by the angle parser', () => {
  assert.equal(parseRotationDegrees('abc'), null)
})

test('orbital edits: an angle of 405 degrees is parsed as typed, without normalising', () => {
  assert.equal(parseRotationDegrees('405'), 405)
})

/** The press-time edit of `orbital` over `latest`: the stored appearance, with `values` replacing some of its fields. */
function pressedEdit(latest, orbital, values = {}) {
  return { documentId: latest.id, revision: latest.revision, orbital, size: orbital.size, angle: orbital.angle_deg, fill: orbital.fill, color: orbital.color, ...values }
}

/** Each accepted change and the four fields its update_orbital sends; the stored s8 is a p orbital of 20 pt at 45 degrees, open, no colour. */
const ACCEPTED_EDITS = [
  ['a size of 40 pt', { size: 40 }, { size: 40, angle_deg: 45, fill: 'open', color: null }],
  ['a size at the 4 pt lower bound', { size: 4 }, { size: 4, angle_deg: 45, fill: 'open', color: null }],
  ['a size at the 200 pt upper bound', { size: 200 }, { size: 200, angle_deg: 45, fill: 'open', color: null }],
  ['an angle of 90 degrees', { angle: 90 }, { size: 20, angle_deg: 90, fill: 'open', color: null }],
  ['the filled fill', { fill: 'filled' }, { size: 20, angle_deg: 45, fill: 'filled', color: null }],
  ['the shaded fill on a p orbital', { fill: 'shaded' }, { size: 20, angle_deg: 45, fill: 'shaded', color: null }],
  ['a colour of #FF0000', { color: '#FF0000' }, { size: 20, angle_deg: 45, fill: 'open', color: '#FF0000' }],
]

for (const [name, values, sent] of ACCEPTED_EDITS) {
  test(`orbital edits: ${name} sends one update_orbital with all four fields`, () => {
    assert.deepStrictEqual(orbitalEditCommands(LATEST, pressedEdit(LATEST, orbitalObject(), values)), [{ op: 'update_orbital', object: 's8', ...sent }])
  })
}

test('orbital edits: an angle of 405 degrees is sent as typed when the stored angle is 0 degrees', () => {
  const latest = drawingWithOrbital((object) => { object.angle_deg = 0 })
  const pressed = pressedEdit(latest, orbitalObject((object) => { object.angle_deg = 0 }), { angle: 405 })
  assert.deepStrictEqual(orbitalEditCommands(latest, pressed), [{ op: 'update_orbital', object: 's8', size: 20, angle_deg: 405, fill: 'open', color: null }])
})

test('orbital edits: an edit that repeats all four stored values is a no-op', () => {
  assert.equal(orbitalEditCommands(LATEST, pressedEdit(LATEST, orbitalObject())), null)
})

test('orbital edits: an angle of 405 degrees over a stored 45 degrees is a no-op after normalisation', () => {
  assert.equal(orbitalEditCommands(LATEST, pressedEdit(LATEST, orbitalObject(), { angle: 405 })), null)
})

test('orbital edits: an angle of -315 degrees over a stored 45 degrees is a no-op after normalisation', () => {
  assert.equal(orbitalEditCommands(LATEST, pressedEdit(LATEST, orbitalObject(), { angle: -315 })), null)
})

/** Latest drawings that no longer hold the pressed orbital unchanged; each is tried with a size edit to 40 pt. */
const LATEST_REFUSALS = [
  ['a revision that has moved on', { ...LATEST, revision: LATEST.revision + 1 }],
  ['another document', { ...LATEST, id: 'other-document' }],
  ['an orbital deleted from the drawing', sceneCutSource().document],
  ['an orbital replaced by a symbol under the same id', withRootObjects(sceneCutSource(), symbolObject()).document],
  ['an orbital whose size changed to 30 pt', drawingWithOrbital((object) => { object.size = 30 })],
]

for (const [name, latest] of LATEST_REFUSALS) {
  test(`orbital edits: a size edit is refused for ${name}`, () => {
    assert.equal(orbitalEditCommands(latest, pressedEdit(LATEST, orbitalObject(), { size: 40 })), null)
  })
}

const INVALID_EDITS = [
  ['a size of 3.99 pt', { size: 3.99 }],
  ['a size of 200.01 pt', { size: 200.01 }],
  ['a size that is NaN', { size: Number.NaN }],
  ['a size that is Infinity', { size: Number.POSITIVE_INFINITY }],
  ['an angle that is NaN', { angle: Number.NaN }],
  ['an angle that is Infinity', { angle: Number.POSITIVE_INFINITY }],
  ['a lowercase colour', { color: '#ff0000' }],
  ['a three-digit colour', { color: '#F00' }],
  ['a colour name', { color: 'red' }],
]

for (const [name, values] of INVALID_EDITS) {
  test(`orbital edits: an edit with ${name} is refused`, () => {
    assert.equal(orbitalEditCommands(LATEST, pressedEdit(LATEST, orbitalObject(), values)), null)
  })
}

test('orbital edits: a shaded fill on a stored dxy orbital is refused', () => {
  const latest = drawingWithOrbital((object) => { object.orbital = 'dxy' })
  assert.equal(orbitalEditCommands(latest, pressedEdit(latest, orbitalObject((object) => { object.orbital = 'dxy' }), { fill: 'shaded' })), null)
})

test('orbital edits: the default appearance is size 20, angle 0, open and no colour', () => {
  assert.deepStrictEqual(DEFAULT_ORBITAL_APPEARANCE, { size: 20, angle: 0, fill: 'open', color: null })
})

test('orbital edits: an orbital with the default appearance is default', () => {
  assert.equal(orbitalIsDefault(orbitalObject((object) => { object.angle_deg = 0 })), true)
})

const NON_DEFAULT_CHANGES = [
  ['a size of 21 pt', (object) => { object.size = 21 }],
  ['an angle of 45 degrees', (object) => { object.angle_deg = 45 }],
  ['the filled fill', (object) => { object.fill = 'filled' }],
  ['a colour of #000000', (object) => { object.color = '#000000' }],
]

for (const [name, change] of NON_DEFAULT_CHANGES) {
  test(`orbital edits: an orbital with ${name} is not default`, () => {
    assert.equal(orbitalIsDefault(orbitalObject((object) => { object.angle_deg = 0; change(object) })), false)
  })
}

test('orbital edits: Use default sends one update_orbital that restores size 20, angle 0, open and no colour', () => {
  assert.deepStrictEqual(orbitalEditCommands(LATEST, pressedEdit(LATEST, orbitalObject(), DEFAULT_ORBITAL_APPEARANCE)), [{ op: 'update_orbital', object: 's8', size: 20, angle_deg: 0, fill: 'open', color: null }])
})

test('orbital edits: Use default on an orbital that already has the defaults sends nothing', () => {
  const latest = drawingWithOrbital((object) => { object.angle_deg = 0 })
  assert.equal(orbitalEditCommands(latest, pressedEdit(latest, orbitalObject((object) => { object.angle_deg = 0 }), DEFAULT_ORBITAL_APPEARANCE)), null)
})

/** A p orbital of 40 pt at 300 degrees, filled, in red. */
function turnedOrbital() {
  return orbitalObject((object) => { object.size = 40; object.angle_deg = 300; object.fill = 'filled'; object.color = '#FF0000' })
}

test('orbital edits: a quarter turn clockwise from 300 degrees stores 30 degrees and keeps size, fill and colour', () => {
  assert.deepStrictEqual(rotatedOrbitalAppearance(turnedOrbital(), 90), { size: 40, angle: 30, fill: 'filled', color: '#FF0000' })
})

test('orbital edits: a quarter turn anticlockwise from 0 degrees stores 270 degrees', () => {
  assert.deepStrictEqual(rotatedOrbitalAppearance(orbitalObject((object) => { object.angle_deg = 0 }), -90), { size: 20, angle: 270, fill: 'open', color: null })
})

test('orbital edits: an angle of 660 degrees is unchanged over a stored 300 degrees', () => {
  assert.equal(orbitalAppearanceUnchanged(turnedOrbital(), { size: 40, angle: 660, fill: 'filled', color: '#FF0000' }), true)
})
