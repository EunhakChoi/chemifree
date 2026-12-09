// Client checks for the web editor's scene layout (apps/web/src/editor/scene-layout.ts): when render.scene is
// asked, which answer is painted, what is shown while a request is pending or failed, and how a painted
// graphic or image moves by a drag offset.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const {
  SceneLayoutRunner,
  heldPreviewActive,
  paintedLayout,
  sceneLayoutFailureText,
  settledRevision,
  shownFailure,
  translatedGraphicLayout,
  translatedImageLayout,
  wantsSceneLayout,
} = await import('../apps/web/src/editor/scene-layout.ts')

const EMPTY_STATE = { layout: null, failure: null }
const GRAPHICS_ONLY = { graphics: true, pages: false }
const INSTANCE = { kind: 'instance', id: 'a1' }
const DELTA = { x: 12, y: -5 }
const HELD_MOVE = { kind: 'move', documentId: 'd', revision: 4, objects: new Set(['s2']), delta: { x: 1, y: 1 } }

const flush = () => new Promise((resolve) => setImmediate(resolve))

function deferred() {
  let resolve
  let reject
  const promise = new Promise((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

/** A drawing on screen. By default it holds the graphic s2 and the image s3 that `sceneReply` lays out. */
function drawing(id, revision, objects = [{ kind: 'graphic', id: 's2' }, { kind: 'image', id: 's3' }]) {
  return { id, revision, scene: { objects } }
}

function graphicLayout() {
  return { kind: 'graphic', id: 's2', width: 1.5, marks: [{ shape: 'line', x1: 0, y1: 0, x2: 10, y2: 10 }], style: null }
}

function imageLayout() {
  return { kind: 'image', id: 's3', x: 40, y: 50, width: 20, height: 30, orientation: { quarter_turns: 0, reflected: false }, crop: null }
}

/** A `render.scene` answer for one snapshot of the document `documentId`. */
function sceneReply(documentId, revision) {
  return {
    model: 'chemifree-scene-10',
    fontTable: 'fonts',
    viewBox: { x: 0, y: 0, width: 100, height: 50 },
    snapshot: { documentId, revision },
    objects: [graphicLayout(), imageLayout()],
    notLaidOut: [],
  }
}

/**
 * The service side of `render`. Each call records the snapshot on screen at that moment, and the test
 * settles the returned promise as the service would, so the order of the replies is the test's choice.
 */
function fakeService() {
  const requests = []
  let screen = null
  const render = (documentId) => {
    const request = { documentId, revision: screen.document.revision, generation: screen.generation, ...deferred() }
    requests.push(request)
    return request.promise
  }
  return {
    requests,
    /** The snapshots asked for so far, as `documentId@revision`. */
    asked: () => requests.map((request) => `${request.documentId}@${request.revision}`),
    /** The runner source while `document` is on screen, for the service process `generation`. */
    show(document, generation = 1) {
      screen = { document, generation, render }
      return screen
    },
  }
}

async function resolveRequest(service, index, scene) {
  service.requests[index].resolve(scene)
  await flush()
}

async function rejectRequest(service, index, error) {
  service.requests[index].reject(error)
  await flush()
}

/** A runner whose drawing went from revision 1 (answered) to revision 2 (failed). */
async function failedAtRevisionTwo() {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  await resolveRequest(service, 0, sceneReply('d', 1))
  runner.update(service.show(drawing('d', 2)))
  await rejectRequest(service, 1, new Error('boom'))
  return { service, runner }
}

for (const [name, document] of [
  ['no scene', { id: 'd', revision: 1 }],
  ['no objects', drawing('d', 1, [])],
  ['instances, captions and groups only', drawing('d', 1, [INSTANCE, { kind: 'caption', id: 'c1' }, { kind: 'group', id: 'g1', parent: null, children: ['a1'] }])],
]) {
  test(`wantsSceneLayout is false for a drawing with ${name}`, () => {
    assert.equal(wantsSceneLayout(document), false)
  })
}

for (const [kind, phrase] of [['graphic', 'a graphic'], ['image', 'an image']]) {
  test(`wantsSceneLayout is true for a drawing that holds ${phrase}`, () => {
    assert.equal(wantsSceneLayout(drawing('d', 1, [INSTANCE, { kind, id: 'x1' }])), true)
  })
}

test('attach asks for no layout when the drawing holds no graphic or image', () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1, [INSTANCE])))
  runner.attach()
  assert.deepEqual(service.asked(), [])
  assert.deepEqual(runner.getState(), EMPTY_STATE)
})

test('deleting the last graphic clears the layout, and a reply still pending for it is ignored', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  await resolveRequest(service, 0, sceneReply('d', 1))
  runner.update(service.show(drawing('d', 2)))
  runner.update(service.show(drawing('d', 3, [INSTANCE])))
  assert.deepEqual(runner.getState(), EMPTY_STATE)
  assert.deepEqual(service.asked(), ['d@1', 'd@2'])
  await resolveRequest(service, 1, sceneReply('d', 2))
  assert.deepEqual(runner.getState(), EMPTY_STATE)
})

test('a request retired by the deletion does not hold back the next graphic', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  await resolveRequest(service, 0, sceneReply('d', 1))
  runner.update(service.show(drawing('d', 2)))
  runner.update(service.show(drawing('d', 3, [INSTANCE])))
  runner.update(service.show(drawing('d', 4)))
  assert.deepEqual(service.asked(), ['d@1', 'd@2', 'd@4'])
  await resolveRequest(service, 1, sceneReply('d', 2))
  assert.deepEqual(runner.getState(), EMPTY_STATE)
  await resolveRequest(service, 2, sceneReply('d', 4))
  assert.equal(paintedLayout(runner.getState(), drawing('d', 4))?.revision, 4)
})

test('while a request is in flight, a newer revision waits for it', () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  runner.update(service.show(drawing('d', 2)))
  assert.deepEqual(service.asked(), ['d@1'])
})

test('a reply for a revision that left the screen is dropped, and the snapshot on screen is asked', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  runner.update(service.show(drawing('d', 2)))
  await resolveRequest(service, 0, sceneReply('d', 1))
  assert.equal(paintedLayout(runner.getState(), drawing('d', 2)), null)
  assert.deepEqual(service.asked(), ['d@1', 'd@2'])
  await resolveRequest(service, 1, sceneReply('d', 2))
  const layout = paintedLayout(runner.getState(), drawing('d', 2))
  assert.notEqual(layout, null)
  assert.equal(layout.revision, 2)
  assert.deepEqual(layout.graphics.get('s2'), graphicLayout())
  assert.deepEqual(layout.images.get('s3'), imageLayout())
})

test('an unchanged snapshot is not asked again', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  await resolveRequest(service, 0, sceneReply('d', 1))
  runner.update(service.show(drawing('d', 1)))
  runner.update(service.show(drawing('d', 1)))
  assert.deepEqual(service.asked(), ['d@1'])
  assert.equal(paintedLayout(runner.getState(), drawing('d', 1))?.revision, 1)
})

test('a reply for another document is dropped, and the same snapshot is not asked again', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  await resolveRequest(service, 0, sceneReply('other', 1))
  assert.deepEqual(runner.getState(), EMPTY_STATE)
  assert.deepEqual(service.asked(), ['d@1'])
})

test('while a newer revision is pending, the last layout of the same document is painted', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  await resolveRequest(service, 0, sceneReply('d', 1))
  runner.update(service.show(drawing('d', 2)))
  assert.deepEqual(service.asked(), ['d@1', 'd@2'])
  assert.equal(paintedLayout(runner.getState(), drawing('d', 2))?.revision, 1)
})

test('a document switch asks for the new drawing at once and drops the pending reply of the old one', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('a', 1)))
  runner.attach()
  runner.update(service.show(drawing('b', 1)))
  assert.deepEqual(service.asked(), ['a@1', 'b@1'])
  await resolveRequest(service, 0, sceneReply('a', 1))
  assert.deepEqual(runner.getState(), EMPTY_STATE)
  assert.deepEqual(service.asked(), ['a@1', 'b@1'])
  await resolveRequest(service, 1, sceneReply('b', 1))
  assert.equal(paintedLayout(runner.getState(), drawing('b', 1))?.documentId, 'b')
})

test('a document switch clears the old layout, which is not painted for the new drawing', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('a', 1)))
  runner.attach()
  await resolveRequest(service, 0, sceneReply('a', 1))
  assert.equal(paintedLayout(runner.getState(), drawing('b', 1)), null)
  runner.update(service.show(drawing('b', 1)))
  assert.deepEqual(service.asked(), ['a@1', 'b@1'])
  assert.deepEqual(runner.getState(), EMPTY_STATE)
  assert.equal(paintedLayout(runner.getState(), drawing('b', 1)), null)
})

test('a failed request is shown as not laid out when no layout came before it', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  await rejectRequest(service, 0, new Error('boom'))
  const failure = shownFailure(runner.getState(), drawing('d', 1), 1)
  assert.deepEqual(failure, { message: 'boom', layoutShown: false })
  assert.equal(sceneLayoutFailureText(failure, GRAPHICS_ONLY), 'Graphics and images could not be laid out (boom). They are not shown.')
  assert.deepEqual(service.asked(), ['d@1'])
})

test('a failure next to the last layout of the same document says that the layout is still shown', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  await resolveRequest(service, 0, sceneReply('d', 1))
  runner.update(service.show(drawing('d', 2)))
  await rejectRequest(service, 1, new Error('boom'))
  const failure = shownFailure(runner.getState(), drawing('d', 2), 1)
  assert.deepEqual(failure, { message: 'boom', layoutShown: true })
  assert.equal(sceneLayoutFailureText(failure, GRAPHICS_ONLY), 'Graphics and images could not be laid out (boom). Their last layout is shown.')
  assert.deepEqual(service.asked(), ['d@1', 'd@2'])
})

test('a failure is not shown once the drawing has moved on to another revision', async () => {
  const { service, runner } = await failedAtRevisionTwo()
  runner.update(service.show(drawing('d', 3)))
  assert.deepEqual(service.asked(), ['d@1', 'd@2', 'd@3'])
  assert.equal(shownFailure(runner.getState(), drawing('d', 3), 1), null)
})

test('a later answer for the drawing on screen clears the failure', async () => {
  const { service, runner } = await failedAtRevisionTwo()
  runner.update(service.show(drawing('d', 3)))
  await resolveRequest(service, 2, sceneReply('d', 3))
  assert.equal(runner.getState().failure, null)
  assert.equal(paintedLayout(runner.getState(), drawing('d', 3))?.revision, 3)
})

for (const [name, document, generation] of [
  ['another document', drawing('e', 2), 1],
  ['another service process', drawing('d', 2), 2],
]) {
  test(`a failure is not shown for ${name}`, async () => {
    const { runner } = await failedAtRevisionTwo()
    assert.equal(shownFailure(runner.getState(), document, generation), null)
  })
}

test('a rejection for a snapshot that is no longer on screen is dropped', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  runner.update(service.show(drawing('d', 2)))
  runner.update(service.show(drawing('d', 3)))
  assert.deepEqual(service.asked(), ['d@1'])
  await rejectRequest(service, 0, new Error('boom'))
  assert.deepEqual(runner.getState(), EMPTY_STATE)
  assert.deepEqual(service.asked(), ['d@1', 'd@3'])
})

test('a new service process is asked for the snapshot on screen, and the last layout stays painted meanwhile', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1), 1))
  runner.attach()
  await resolveRequest(service, 0, sceneReply('d', 1))
  runner.update(service.show(drawing('d', 1), 2))
  assert.deepEqual(service.requests.map((request) => request.generation), [1, 2])
  assert.equal(paintedLayout(runner.getState(), drawing('d', 1))?.revision, 1)
})

test('an answer from the earlier service process is not painted', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1), 1))
  runner.attach()
  runner.update(service.show(drawing('d', 1), 2))
  assert.deepEqual(service.requests.map((request) => request.generation), [1])
  await resolveRequest(service, 0, sceneReply('d', 1))
  assert.deepEqual(runner.getState(), EMPTY_STATE)
  assert.deepEqual(service.requests.map((request) => request.generation), [1, 2])
})

test('a failure of an earlier service process is asked again for the new one, and its answer clears the failure', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1), 1))
  runner.attach()
  await rejectRequest(service, 0, new Error('The local service restarted.'))
  assert.deepEqual(shownFailure(runner.getState(), drawing('d', 1), 1), { message: 'The local service restarted.', layoutShown: false })
  runner.update(service.show(drawing('d', 1), 2))
  assert.equal(shownFailure(runner.getState(), drawing('d', 1), 2), null)
  assert.deepEqual(service.requests.map((request) => request.generation), [1, 2])
  await resolveRequest(service, 1, sceneReply('d', 1))
  assert.equal(runner.getState().failure, null)
  assert.equal(paintedLayout(runner.getState(), drawing('d', 1))?.generation, 2)
})

test('detach retires the request in flight, so its answer changes nothing', async () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  assert.deepEqual(service.asked(), ['d@1'])
  runner.detach()
  await resolveRequest(service, 0, sceneReply('d', 1))
  assert.deepEqual(runner.getState(), EMPTY_STATE)
})

test('attach after detach asks for the snapshot on screen again', () => {
  const service = fakeService()
  const runner = new SceneLayoutRunner(service.show(drawing('d', 1)))
  runner.attach()
  runner.detach()
  runner.attach()
  assert.deepEqual(service.asked(), ['d@1', 'd@1'])
})

const graphicWith = (...marks) => ({ kind: 'graphic', id: 's2', width: 1.5, marks, style: null })

const MOVES = [
  {
    name: 'graphic with a line mark',
    input: graphicWith({ shape: 'line', x1: 1, y1: 2, x2: 3, y2: 4 }),
    expected: graphicWith({ shape: 'line', x1: 13, y1: -3, x2: 15, y2: -1 }),
    translate: translatedGraphicLayout,
  },
  {
    name: 'graphic with a head mark',
    input: graphicWith({ shape: 'head', points: [{ x: 10, y: 20 }, { x: 5, y: 15 }, { x: 15, y: 25 }] }),
    expected: graphicWith({ shape: 'head', points: [{ x: 22, y: 15 }, { x: 17, y: 10 }, { x: 27, y: 20 }] }),
    translate: translatedGraphicLayout,
  },
  {
    name: 'graphic with a rect mark',
    input: graphicWith({ shape: 'rect', x: 1, y: 2, width: 30, height: 40 }),
    expected: graphicWith({ shape: 'rect', x: 13, y: -3, width: 30, height: 40 }),
    translate: translatedGraphicLayout,
  },
  {
    name: 'graphic with an ellipse mark',
    input: graphicWith({ shape: 'ellipse', cx: 50, cy: 60, rx: 7, ry: 9 }),
    expected: graphicWith({ shape: 'ellipse', cx: 62, cy: 55, rx: 7, ry: 9 }),
    translate: translatedGraphicLayout,
  },
  {
    name: 'graphic with a polygon mark',
    input: graphicWith({ shape: 'polygon', points: [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 10 }, { x: 0, y: 10 }] }),
    expected: graphicWith({ shape: 'polygon', points: [{ x: 12, y: -5 }, { x: 22, y: -5 }, { x: 22, y: 5 }, { x: 12, y: 5 }] }),
    translate: translatedGraphicLayout,
  },
  {
    name: 'graphic with a cubic mark',
    input: graphicWith({ shape: 'cubic', points: [{ x: 0, y: 0 }, { x: 1, y: 2 }, { x: 3, y: 4 }, { x: 5, y: 6 }] }),
    expected: graphicWith({ shape: 'cubic', points: [{ x: 12, y: -5 }, { x: 13, y: -3 }, { x: 15, y: -1 }, { x: 17, y: 1 }] }),
    translate: translatedGraphicLayout,
  },
  {
    name: 'styled graphic keeps its style and',
    input: { ...graphicWith({ shape: 'line', x1: 1, y1: 2, x2: 3, y2: 4 }), style: { color: '#FF0000', dash: 'dashed', fill: null } },
    expected: { ...graphicWith({ shape: 'line', x1: 13, y1: -3, x2: 15, y2: -1 }), style: { color: '#FF0000', dash: 'dashed', fill: null } },
    translate: translatedGraphicLayout,
  },
  {
    name: 'image',
    input: { kind: 'image', id: 's3', x: 40, y: 50, width: 20, height: 30, orientation: { quarter_turns: 0, reflected: false }, crop: null },
    expected: { kind: 'image', id: 's3', x: 52, y: 45, width: 20, height: 30, orientation: { quarter_turns: 0, reflected: false }, crop: null },
    translate: translatedImageLayout,
  },
]

for (const { name, input, expected, translate } of MOVES) {
  test(`${name} moves by the drag offset, and its input is unchanged`, () => {
    const before = structuredClone(input)
    assert.deepEqual(translate(input, DELTA), expected)
    assert.deepEqual(input, before)
  })
}

for (const [name, document, settled, busy, expected] of [
  ['kept while the editor is busy at the release revision', drawing('d', 4), null, true, true],
  ['kept while the edit made on release is not answered yet', drawing('d', 5), 4, false, true],
  ['released once the service has answered for the edit', drawing('d', 5), 5, false, false],
  ['released when the edit was refused and the editor is idle at the release revision', drawing('d', 4), 4, false, false],
  ['released for another document', drawing('e', 5), null, false, false],
]) {
  test(`a held preview is ${name}`, () => {
    assert.equal(heldPreviewActive(HELD_MOVE, document, settled, busy), expected)
  })
}

const layoutAt = (documentId, revision) => ({ documentId, revision, generation: 1, graphics: new Map(), images: new Map(), symbols: new Map(), orbitals: new Map() })
const failureAt = (documentId, revision) => ({ documentId, revision, generation: 1, message: 'boom' })

for (const [name, state, document, expected] of [
  ['is null when nothing was answered', EMPTY_STATE, drawing('d', 1), null],
  ['is the revision of the last layout', { layout: layoutAt('d', 3), failure: null }, drawing('d', 3), 3],
  ['is the revision of a failure that is newer than the layout', { layout: layoutAt('d', 3), failure: failureAt('d', 4) }, drawing('d', 4), 4],
  ['is the revision of a layout that is newer than the failure', { layout: layoutAt('d', 5), failure: failureAt('d', 4) }, drawing('d', 5), 5],
  ['is null for another document', { layout: layoutAt('e', 5), failure: null }, drawing('d', 5), null],
]) {
  test(`the settled revision ${name}`, () => {
    assert.equal(settledRevision(state, document), expected)
  })
}
