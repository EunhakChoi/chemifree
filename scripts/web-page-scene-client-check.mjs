// Client checks for the page grid of render.scene (CONTRACT.md "Page operations (P40 S2)"): the reader of `pages`
// (readRenderScene), the page setup of a snapshot (isDocumentResponse), the render.scene request that a page setup
// makes (wantsSceneLayout), the layout that the runner keeps for the page grid (SceneLayoutRunner), and the parts,
// failure text and page list of a page-only drawing whose render.scene request fails (layoutPartsOf,
// sceneLayoutFailureText, pageListView).
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { SCENE_MODEL, isDocumentResponse, readRenderScene } = await import('../apps/web/src/lib/document-contract.ts')
const { SceneLayoutRunner, layoutPartsOf, pageListView, paintedLayout, sceneLayoutFailureText, shownFailure, wantsSceneLayout } = await import('../apps/web/src/editor/scene-layout.ts')

const DOCUMENT_ID = 'pages-fixture'
const REVISION = 3
const INSTANCE = { kind: 'instance', id: 'a1' }
const PAGE_SETUP = {
  preset: 'a4',
  size_pt: { width: 595.2756, height: 841.8898 },
  orientation: 'portrait',
  margins_pt: { top: 36, right: 36, bottom: 36, left: 36 },
  origin_pt: { x: 0, y: 0 },
  columns: 1,
  rows: 1,
}

/**
 * The `pages` of a render.scene reply, as the service sends it: a grid of two columns and one row. Cell 0 holds the
 * atoms a1 and a2 of the instance s1 and crosses the graphic s3; cell 1 is empty. The object s4 lies off the grid.
 */
const WIRE_PAGES = {
  cells: [
    {
      index: 0,
      column: 0,
      row: 0,
      rect_pt: { x: 0, y: 0, width: 595.2756, height: 841.8898 },
      printable_rect_pt: { x: 36, y: 36, width: 523.2756, height: 769.8898 },
      members: [{ instance: 's1', atoms: ['a1', 'a2'] }],
      crossing: [{ object: 's3' }],
    },
    {
      index: 1,
      column: 1,
      row: 0,
      rect_pt: { x: 595.2756, y: 0, width: 595.2756, height: 841.8898 },
      printable_rect_pt: { x: 631.2756, y: 36, width: 523.2756, height: 769.8898 },
      members: [],
      crossing: [],
    },
  ],
  off_grid: [{ object: 's4' }],
}

/** The page grid that the reader returns for WIRE_PAGES: camelCase keys, and every unit as it was sent. */
const READ_PAGES = {
  cells: [
    {
      index: 0,
      column: 0,
      row: 0,
      rect: { x: 0, y: 0, width: 595.2756, height: 841.8898 },
      printableRect: { x: 36, y: 36, width: 523.2756, height: 769.8898 },
      members: [{ instance: 's1', atoms: ['a1', 'a2'] }],
      crossing: [{ object: 's3' }],
    },
    {
      index: 1,
      column: 1,
      row: 0,
      rect: { x: 595.2756, y: 0, width: 595.2756, height: 841.8898 },
      printableRect: { x: 631.2756, y: 36, width: 523.2756, height: 769.8898 },
      members: [],
      crossing: [],
    },
  ],
  offGrid: [{ object: 's4' }],
}

/**
 * A render.scene reply for `documentId` at `revision`, with the page grid `pages` (null without a page setup) and the
 * paint list `objects`, shaped as the service sends it.
 */
function sceneReply(pages, { documentId = DOCUMENT_ID, revision = REVISION, objects = [] } = {}) {
  return {
    envelope: 'operation_result', contract: 1, request_id: 'r1', operation: 'render.scene', profile: 'preserve-semantics',
    document_revision: revision, model_id: SCENE_MODEL, outcome: 'ok', diagnostics: [], loss_report: [],
    result: {
      model: SCENE_MODEL, font_table: 'font-table', view_box: { x: 0, y: 0, width: 100, height: 80 },
      snapshot: { document_id: documentId, revision }, layout: { table: 'table', instances: [], objects },
      not_laid_out: [], pages,
    },
  }
}

/** The checked render.scene reply of the document `d` at `revision`, as the runner is given it. */
function checkedScene(revision, pages = structuredClone(WIRE_PAGES), objects = []) {
  const scene = readRenderScene(sceneReply(pages, { documentId: 'd', revision, objects }), 'd')
  assert.notEqual(scene, null)
  return scene
}

/** The reply with `extra: 1` on its page grid, on each cell and rectangle of the grid, and on each unit of it. */
function withPageExtraFields(reply) {
  const { pages } = reply.result
  pages.extra = 1
  for (const cell of pages.cells) {
    cell.extra = 1
    cell.rect_pt.extra = 1
    cell.printable_rect_pt.extra = 1
    for (const unit of [...cell.members, ...cell.crossing]) unit.extra = 1
  }
  for (const unit of pages.off_grid) unit.extra = 1
  return reply
}

/**
 * Edits of a fresh reply that carries WIRE_PAGES, each of which the reader must refuse. An `edit` changes the reply
 * in place, and the reply is read for DOCUMENT_ID.
 */
const REFUSED_PAGES = [
  { name: 'pages key missing', edit: (reply) => { delete reply.result.pages } },
  { name: 'pages that is a string', edit: (reply) => { reply.result.pages = 'pages' } },
  { name: 'cells that are not a list', edit: (reply) => { reply.result.pages.cells = {} } },
  { name: 'off_grid missing', edit: (reply) => { delete reply.result.pages.off_grid } },
  { name: 'off_grid that is not a list', edit: (reply) => { reply.result.pages.off_grid = 'none' } },
  { name: 'a cell that is not an object', edit: (reply) => { reply.result.pages.cells[1] = null } },
  { name: 'a cell whose index is not its position', edit: (reply) => { reply.result.pages.cells[1].index = 2 } },
  { name: 'a cell with a negative column', edit: (reply) => { reply.result.pages.cells[1].column = -1 } },
  { name: 'a cell with a column that is a string', edit: (reply) => { reply.result.pages.cells[1].column = '1' } },
  { name: 'a cell with a non-integer row', edit: (reply) => { reply.result.pages.cells[0].row = 1.5 } },
  { name: 'a cell whose rect has zero width', edit: (reply) => { reply.result.pages.cells[0].rect_pt.width = 0 } },
  { name: 'a cell without a printable rect', edit: (reply) => { delete reply.result.pages.cells[0].printable_rect_pt } },
  { name: 'a cell whose printable rect has a string x', edit: (reply) => { reply.result.pages.cells[0].printable_rect_pt.x = 'NaN' } },
  { name: 'a cell whose printable rect has a NaN x', edit: (reply) => { reply.result.pages.cells[0].printable_rect_pt.x = Number.NaN } },
  { name: 'a cell without members', edit: (reply) => { delete reply.result.pages.cells[0].members } },
  { name: 'a member that is not an object', edit: (reply) => { reply.result.pages.cells[0].members = [null] } },
  { name: 'a unit with both instance and object', edit: (reply) => { reply.result.pages.cells[0].members[0].object = 's3' } },
  { name: 'a unit with neither instance nor object', edit: (reply) => { reply.result.pages.off_grid = [{}] } },
  { name: 'a unit with empty atoms', edit: (reply) => { reply.result.pages.cells[0].members[0].atoms = [] } },
  { name: 'a unit with duplicate atoms', edit: (reply) => { reply.result.pages.cells[0].members[0].atoms = ['a1', 'a1'] } },
  { name: 'a unit with a non-string atom', edit: (reply) => { reply.result.pages.cells[0].members[0].atoms = [1, 'a2'] } },
  { name: 'a unit whose object is not a string', edit: (reply) => { reply.result.pages.off_grid = [{ object: 4 }] } },
  { name: 'an off-grid entry that is not an object', edit: (reply) => { reply.result.pages.off_grid = [null] } },
  { name: 'a unit with an empty object id', edit: (reply) => { reply.result.pages.off_grid = [{ object: '' }] } },
]

test('reads the page grid of a reply in camelCase, with each unit as it was sent', () => {
  const scene = readRenderScene(sceneReply(structuredClone(WIRE_PAGES)), DOCUMENT_ID)
  assert.notEqual(scene, null)
  assert.deepEqual(scene.pages, READ_PAGES)
})

test('reads a reply whose pages is null as a reply without a page grid', () => {
  const scene = readRenderScene(sceneReply(null), DOCUMENT_ID)
  assert.notEqual(scene, null)
  assert.equal(scene.pages, null)
})

test('the page grid that is read shares no array or rectangle with the reply', () => {
  const reply = sceneReply(structuredClone(WIRE_PAGES))
  const scene = readRenderScene(reply, DOCUMENT_ID)
  assert.notEqual(scene, null)
  const { pages } = reply.result
  pages.cells[0].members[0].atoms.push('a9')
  pages.cells[0].crossing.push({ object: 's9' })
  pages.cells[0].rect_pt.width = 1
  pages.cells[1].printable_rect_pt.x = 0
  pages.off_grid.pop()
  assert.deepEqual(scene.pages, READ_PAGES)
})

for (const { name, edit } of REFUSED_PAGES) {
  test(`refuses ${name}`, () => {
    const reply = sceneReply(structuredClone(WIRE_PAGES))
    edit(reply)
    assert.equal(readRenderScene(reply, DOCUMENT_ID), null)
  })
}

test('ignores unknown fields of the page grid, its cells, rectangles and units', () => {
  const scene = readRenderScene(withPageExtraFields(sceneReply(structuredClone(WIRE_PAGES))), DOCUMENT_ID)
  assert.notEqual(scene, null)
  assert.deepEqual(scene.pages, READ_PAGES)
})

/** The scene-cut snapshot, which is valid and has no page setup, with `pageSetup` as its page_setup. */
function snapshotWithPageSetup(pageSetup) {
  const source = sceneCutSource()
  source.document.page_setup = pageSetup
  return source
}

test('accepts a snapshot without a page setup', () => {
  assert.equal(isDocumentResponse(sceneCutSource()), true)
})

test('accepts a snapshot whose page setup is null', () => {
  assert.equal(isDocumentResponse(snapshotWithPageSetup(null)), true)
})

for (const [name, edit] of [
  ['a well-formed page setup', () => {}],
  ['a landscape page setup', (setup) => { setup.orientation = 'landscape' }],
  ['a custom page setup that has an unknown field', (setup) => { setup.preset = 'custom'; setup.extra = 1 }],
]) {
  test(`accepts a snapshot with ${name}`, () => {
    const setup = structuredClone(PAGE_SETUP)
    edit(setup)
    assert.equal(isDocumentResponse(snapshotWithPageSetup(setup)), true)
  })
}

/** Malformed page setups that the snapshot reader must refuse. Each `edit` changes a fresh copy of PAGE_SETUP. */
const REFUSED_SETUPS = [
  { name: 'an orientation that is neither portrait nor landscape', edit: (setup) => { setup.orientation = 'sideways' } },
  { name: 'a preset that is not a4, letter or custom', edit: (setup) => { setup.preset = 'a3' } },
  { name: 'a size without a width', edit: (setup) => { delete setup.size_pt.width } },
  { name: 'a margin without a left value', edit: (setup) => { delete setup.margins_pt.left } },
  { name: 'an origin whose x is the string Infinity', edit: (setup) => { setup.origin_pt.x = 'Infinity' } },
  { name: 'an origin whose x is infinite', edit: (setup) => { setup.origin_pt.x = Number.POSITIVE_INFINITY } },
  { name: 'zero columns', edit: (setup) => { setup.columns = 0 } },
  { name: 'a non-integer row count', edit: (setup) => { setup.rows = 1.5 } },
]

for (const { name, edit } of REFUSED_SETUPS) {
  test(`refuses a snapshot whose page setup has ${name}`, () => {
    const setup = structuredClone(PAGE_SETUP)
    edit(setup)
    assert.equal(isDocumentResponse(snapshotWithPageSetup(setup)), false)
  })
}

test('refuses a snapshot whose page setup is a string', () => {
  assert.equal(isDocumentResponse(snapshotWithPageSetup('a4')), false)
})

/** A drawing of one instance (atoms only) with no graphic or image; its page setup is `pageSetup`, or none when undefined. */
function atomsOnly(pageSetup) {
  const drawing = { id: 'd', revision: 1, scene: { objects: [INSTANCE] } }
  if (pageSetup !== undefined) drawing.page_setup = pageSetup
  return drawing
}

for (const [name, drawing, expected] of [
  ['wantsSceneLayout is false for a drawing of only atoms without a page setup', atomsOnly(undefined), false],
  ['wantsSceneLayout is false for a drawing of only atoms whose page setup is null', atomsOnly(null), false],
  ['wantsSceneLayout is true for a drawing of only atoms with a page setup', atomsOnly(structuredClone(PAGE_SETUP)), true],
]) {
  test(name, () => {
    assert.equal(wantsSceneLayout(drawing), expected)
  })
}

const flush = () => new Promise((resolve) => setImmediate(resolve))

/** A promise with its resolver and rejecter, so that a test settles a request when it chooses. */
function deferred() {
  let resolve
  let reject
  const promise = new Promise((settle, fail) => {
    resolve = settle
    reject = fail
  })
  return { promise, resolve, reject }
}

/**
 * The service side of `render`: each request records the snapshot on screen when it was asked, and the test settles
 * it with `resolve`, so the order of the replies is the test's choice.
 */
function fakeService() {
  const requests = []
  let screen = null
  const render = (documentId) => {
    const request = { documentId, revision: screen.document.revision, ...deferred() }
    requests.push(request)
    return request.promise
  }
  return {
    /** The snapshots asked for so far, as `documentId@revision`. */
    asked: () => requests.map((request) => `${request.documentId}@${request.revision}`),
    /** The runner source for `document` on screen, for the service process `generation`. */
    show(document, generation = 1) {
      screen = { document, generation, render }
      return screen
    },
    /** Settles request `index` with `scene`, and lets the runner react to the answer. */
    async resolve(index, scene) {
      requests[index].resolve(scene)
      await flush()
    },
    /** Fails request `index` with an error whose message is `message`, and lets the runner react to the failure. */
    async reject(index, message) {
      requests[index].reject(new Error(message))
      await flush()
    },
  }
}

/** A drawing of the document `d` on screen: one instance, no graphic and no image, and the page setup `pageSetup`. */
function pageDrawing(revision, pageSetup) {
  return { id: 'd', revision, scene: { objects: [INSTANCE] }, page_setup: pageSetup }
}

test('a page setup without a graphic or an image is asked for once, and the layout keeps the page grid', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(pageDrawing(1, PAGE_SETUP)))
  runner.attach()
  assert.deepEqual(service.asked(), ['d@1'])
  const scene = checkedScene(1)
  await service.resolve(0, scene)
  assert.deepEqual(service.asked(), ['d@1'])
  const layout = paintedLayout(runner.getState(), pageDrawing(1, PAGE_SETUP))
  assert.notEqual(layout, null)
  assert.deepEqual(layout.pages, scene.pages)
})

test('removing the page setup of a drawing without graphics clears the layout and asks nothing more', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(pageDrawing(1, PAGE_SETUP)))
  runner.attach()
  await service.resolve(0, checkedScene(1))
  runner.update(service.show(pageDrawing(2, null)))
  assert.deepEqual(runner.getState(), { layout: null, failure: null })
  assert.deepEqual(service.asked(), ['d@1'])
})

test('a layout of a drawing without a page setup has no page grid', async () => {
  const service = fakeService()
  const drawing = { id: 'd', revision: 1, scene: { objects: [{ kind: 'graphic', id: 's2' }] } }
  const graphic = { kind: 'graphic', id: 's2', width: 1.5, marks: [{ shape: 'line', x1: 0, y1: 0, x2: 10, y2: 10 }], style: null }
  const runner = new SceneLayoutRunner(service.show(drawing))
  runner.attach()
  await service.resolve(0, checkedScene(1, null, [graphic]))
  const layout = paintedLayout(runner.getState(), drawing)
  assert.notEqual(layout, null)
  assert.equal(layout.pages, null)
})

/** A drawing of the document `d` at `revision` with a graphic and a page setup. */
function graphicPageDrawing(revision) {
  return { id: 'd', revision, scene: { objects: [INSTANCE, { kind: 'graphic', id: 's2' }] }, page_setup: structuredClone(PAGE_SETUP) }
}

for (const [name, drawing, expected] of [
  ['a page-only drawing', pageDrawing(1, structuredClone(PAGE_SETUP)), { graphics: false, pages: true }],
  ['a drawing with a graphic and no page setup', { id: 'd', revision: 1, scene: { objects: [{ kind: 'graphic', id: 's2' }] } }, { graphics: true, pages: false }],
  ['a drawing with a graphic and a page setup', graphicPageDrawing(1), { graphics: true, pages: true }],
]) {
  test(`layoutPartsOf names what render.scene lays out for ${name}`, () => {
    assert.deepEqual(layoutPartsOf(drawing), expected)
  })
}

test('a failed render of a page-only drawing is named as the pages, not as graphics and images', async () => {
  const service = fakeService()
  const drawing = pageDrawing(1, structuredClone(PAGE_SETUP))
  const runner = new SceneLayoutRunner(service.show(drawing))
  runner.attach()
  await service.reject(0, 'boom')
  const failure = shownFailure(runner.getState(), drawing, 1)
  assert.deepEqual(failure, { message: 'boom', layoutShown: false })
  assert.equal(sceneLayoutFailureText(failure, { graphics: false, pages: true }), 'The pages could not be laid out (boom). They are not shown.')
})

test('a failed render of a drawing with a graphic and a page setup names graphics, images and pages', async () => {
  const service = fakeService()
  const drawing = graphicPageDrawing(1)
  const runner = new SceneLayoutRunner(service.show(drawing))
  runner.attach()
  await service.reject(0, 'boom')
  const failure = shownFailure(runner.getState(), drawing, 1)
  assert.equal(sceneLayoutFailureText(failure, { graphics: true, pages: true }), 'Graphics, images and pages could not be laid out (boom). They are not shown.')
})

test('the page list of a page-only drawing waits for its first answer, then shows the failure of its own request', async () => {
  const service = fakeService()
  const drawing = pageDrawing(1, structuredClone(PAGE_SETUP))
  const runner = new SceneLayoutRunner(service.show(drawing))
  runner.attach()
  assert.deepEqual(pageListView(runner.getState(), drawing, 1), { kind: 'status', text: 'Laying out the pages…' })
  await service.reject(0, 'boom')
  assert.deepEqual(pageListView(runner.getState(), drawing, 1), { kind: 'status', text: 'The pages could not be laid out (boom).' })
})

for (const [name, document, generation] of [
  ['another document', { ...pageDrawing(1, structuredClone(PAGE_SETUP)), id: 'e' }, 1],
  ['another service process', pageDrawing(1, structuredClone(PAGE_SETUP)), 2],
  ['a later revision', pageDrawing(2, structuredClone(PAGE_SETUP)), 1],
]) {
  test(`the page list does not show the failure of a page-only drawing for ${name}`, async () => {
    const service = fakeService()
    const runner = new SceneLayoutRunner(service.show(pageDrawing(1, structuredClone(PAGE_SETUP))))
    runner.attach()
    await service.reject(0, 'boom')
    assert.deepEqual(pageListView(runner.getState(), document, generation), { kind: 'status', text: 'Laying out the pages…' })
  })
}

test('a later answer for a page-only drawing replaces its failure with the pages', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(pageDrawing(1, structuredClone(PAGE_SETUP))))
  runner.attach()
  await service.reject(0, 'boom')
  const next = pageDrawing(2, structuredClone(PAGE_SETUP))
  runner.update(service.show(next))
  assert.deepEqual(service.asked(), ['d@1', 'd@2'])
  assert.deepEqual(pageListView(runner.getState(), next, 1), { kind: 'status', text: 'Laying out the pages…' })
  const scene = checkedScene(2)
  await service.resolve(1, scene)
  assert.deepEqual(pageListView(runner.getState(), next, 1), { kind: 'pages', pages: scene.pages })
})

test('the page list keeps the last pages of a page-only drawing while a newer revision fails', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(pageDrawing(1, structuredClone(PAGE_SETUP))))
  runner.attach()
  const first = checkedScene(1)
  await service.resolve(0, first)
  const next = pageDrawing(2, structuredClone(PAGE_SETUP))
  runner.update(service.show(next))
  await service.reject(1, 'boom')
  assert.deepEqual(pageListView(runner.getState(), next, 1), { kind: 'pages', pages: first.pages })
})
