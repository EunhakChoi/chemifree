// Checks the web's render.scene reader (readRenderScene) and client (DocumentClient.renderScene).
// The canvas paints the graphic and image entries of a reply as they are, so the reader must return the
// entries of every parity golden document (crates/application/tests/fixtures/svg/parity.json) unchanged.
// It must ignore unknown fields, refuse every object and mark that the model does not list, and accept a
// reply only for the document and revision that it names. The client must send the render.scene body, and
// a refusal or an incompatible reply must reject with an ApiError. A refusal by a restarted service must
// report the restart and must not retry on the new process: the layout is then asked again under the new
// service generation, and a reply from the new process is never painted for the old one.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { ApiError, DocumentClient, SCENE_MODEL, readRenderScene } = await import('../apps/web/src/lib/document-contract.ts')
const fixture = JSON.parse(readFileSync(new URL('../crates/application/tests/fixtures/svg/parity.json', import.meta.url), 'utf8'))

const DOCUMENT_ID = 'parity-fixture'
const json = (body, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** Answers the session and operation requests. `reply(body, count)` answers the count-th operation. */
function service(t, reply) {
  const bodies = []
  t.mock.method(globalThis, 'fetch', async (path, init = {}) => {
    if (path === '/api/v1/session') return json({ header: 'x-chemifree-session', token: 'scene-service' })
    assert.equal(path, '/api/v1/operations')
    const body = JSON.parse(init.body)
    bodies.push(body)
    return reply(body, bodies.length)
  })
  return bodies
}

/** A validator for `assert.rejects`: the rejection is a `type` whose listed fields are as expected. */
function rejectedWith(type, expected) {
  return (error) => {
    assert.ok(error instanceof type, `expected a ${type.name}, got ${error}`)
    assert.deepEqual(Object.fromEntries(Object.keys(expected).map((key) => [key, error[key]])), expected)
    return true
  }
}

/** The golden document `name`, as the parity fixture holds it. */
function caseNamed(name) {
  const testCase = fixture.cases.find((item) => item.name === name)
  assert.ok(testCase, `the parity fixture has no ${name} case`)
  return testCase
}

/** The reply that the service sends for a golden document: its layout at its revision, with no losses. */
function replyFor(testCase) {
  const doc = testCase.document
  return {
    envelope: 'operation_result', contract: 1, request_id: 'r1', operation: 'render.scene', profile: 'preserve-semantics',
    document_revision: doc.revision, model_id: 'chemifree-scene-10', outcome: 'ok', diagnostics: [], loss_report: [],
    result: {
      model: 'chemifree-scene-10', font_table: fixture.table, view_box: { x: 0, y: 0, width: 100, height: 80 },
      snapshot: { document_id: doc.id, revision: doc.revision }, layout: structuredClone(testCase.layout), not_laid_out: [], pages: null,
    },
  }
}

/** The entries that a canvas paints from the layout: graphics and images. */
const isPainted = (object) => object.kind === 'graphic' || object.kind === 'image'

/** The paint-list entry with `id` in a reply. */
function entryOf(reply, id) {
  const object = reply.result.layout.objects.find((item) => item.id === id)
  assert.ok(object, `the reply has no entry ${id}`)
  return object
}

/** The mark of `shape` in a graphic entry. */
function markOf(object, shape) {
  const mark = object.marks.find((item) => item.shape === shape)
  assert.ok(mark, `${object.id} has no ${shape} mark`)
  return mark
}

test('names the chemifree-scene-10 model', () => {
  assert.equal(SCENE_MODEL, 'chemifree-scene-10')
})

for (const testCase of fixture.cases) {
  test(`accepts the Rust layout of the ${testCase.name} golden document unchanged`, () => {
    const { document: doc, layout } = testCase
    const scene = readRenderScene(replyFor(testCase), doc.id)
    assert.notEqual(scene, null)
    assert.equal(scene.model, SCENE_MODEL)
    assert.equal(scene.fontTable, fixture.table)
    assert.deepEqual(scene.snapshot, { documentId: doc.id, revision: doc.revision })
    assert.deepEqual(scene.objects.map((object) => [object.kind, object.id]), layout.objects.map((object) => [object.kind, object.id]))
    assert.deepEqual(scene.objects.filter(isPainted), layout.objects.filter(isPainted))
  })
}

test('reads all six mark shapes of the scene-graphics golden document', () => {
  const scene = readRenderScene(replyFor(caseNamed('scene-graphics')), DOCUMENT_ID)
  assert.notEqual(scene, null)
  const shapes = scene.objects.filter((object) => object.kind === 'graphic').flatMap((object) => object.marks.map((mark) => mark.shape))
  assert.deepEqual([...new Set(shapes)].sort(), ['cubic', 'ellipse', 'head', 'line', 'polygon', 'rect'])
})

test('reads the image of the scene-image golden document with its box', () => {
  const scene = readRenderScene(replyFor(caseNamed('scene-image')), DOCUMENT_ID)
  assert.deepEqual(scene.objects.filter(isPainted), [{ kind: 'image', id: 's2', x: 0, y: 30, width: 20, height: 10, orientation: { quarter_turns: 0, reflected: false }, crop: null }])
})

/**
 * The reply with `extra: 1` at every level that the reader rebuilds: the envelope, the result, the snapshot,
 * the view box, the layout, each paint-list entry, and each mark and point of a graphic.
 */
function withExtraFields(reply) {
  const { result } = reply
  reply.extra = 1
  result.extra = 1
  result.snapshot.extra = 1
  result.view_box.extra = 1
  result.layout.extra = 1
  for (const object of result.layout.objects) {
    object.extra = 1
    for (const mark of object.marks ?? []) {
      mark.extra = 1
      for (const point of mark.points ?? []) point.extra = 1
    }
  }
  return reply
}

for (const name of ['scene-graphics', 'scene-image']) {
  test(`ignores unknown fields at every level of the ${name} reply`, () => {
    const clean = readRenderScene(replyFor(caseNamed(name)), DOCUMENT_ID)
    assert.notEqual(clean, null)
    assert.deepEqual(readRenderScene(withExtraFields(replyFor(caseNamed(name))), DOCUMENT_ID), clean)
  })
}

test('reads a reply without a loss report as a reply with no losses', () => {
  const reply = replyFor(caseNamed('scene-graphics'))
  delete reply.loss_report
  assert.notEqual(readRenderScene(reply, DOCUMENT_ID), null)
})

/**
 * Replies that the reader must refuse. Each `edit` changes a fresh reply of the `golden` document (the
 * scene-graphics document unless a row names another), and the reply is read for `documentId`.
 */
const REFUSED = [
  { name: 'a model id other than the layout model', edit: (reply) => { reply.model_id = 'chemifree-scene-0' } },
  { name: 'a result model other than the layout model', edit: (reply) => { reply.result.model = 'chemifree-scene-0' } },
  { name: 'an outcome other than ok', edit: (reply) => { reply.outcome = 'error' } },
  { name: 'a document revision that is not a count', edit: (reply) => { reply.document_revision = 'x'; reply.result.snapshot.revision = 'x' } },
  { name: 'a loss report with an entry', edit: (reply) => { reply.loss_report = [{}] } },
  { name: 'a reply with no result', edit: (reply) => { delete reply.result } },
  { name: 'a snapshot of another document', edit: (reply) => { reply.result.snapshot.document_id = 'other' } },
  { name: 'a snapshot at another revision', edit: (reply) => { reply.result.snapshot.revision = reply.document_revision + 1 } },
  { name: 'a request for another document', documentId: 'other', edit: () => {} },
  { name: 'a font table that is not a string', edit: (reply) => { reply.result.font_table = 7 } },
  { name: 'an empty font table', edit: (reply) => { reply.result.font_table = '' } },
  { name: 'a reply with no view box', edit: (reply) => { delete reply.result.view_box } },
  { name: 'a view box with a non-number x', edit: (reply) => { reply.result.view_box.x = '0' } },
  { name: 'a view box with a null width', edit: (reply) => { reply.result.view_box.width = null } },
  { name: 'a view box with a negative height', edit: (reply) => { reply.result.view_box.height = -1 } },
  { name: 'a reply with no snapshot', edit: (reply) => { delete reply.result.snapshot } },
  { name: 'a reply with no layout', edit: (reply) => { delete reply.result.layout } },
  { name: 'a layout without a table', edit: (reply) => { delete reply.result.layout.table } },
  { name: 'a layout without instances', edit: (reply) => { delete reply.result.layout.instances } },
  { name: 'a layout without objects', edit: (reply) => { delete reply.result.layout.objects } },
  { name: 'an object kind that the model does not list', edit: (reply) => { entryOf(reply, 's2').kind = 'group' } },
  { name: 'a paint-list entry that is not an object', edit: (reply) => { reply.result.layout.objects.push(null) } },
  { name: 'a paint-list entry without an id', edit: (reply) => { delete entryOf(reply, 's2').id } },
  { name: 'a paint-list entry with an empty id', edit: (reply) => { entryOf(reply, 's2').id = '' } },
  { name: 'a duplicate object id', edit: (reply) => { entryOf(reply, 's3').id = 's2' } },
  { name: 'a graphic with zero width', edit: (reply) => { entryOf(reply, 's2').width = 0 } },
  { name: 'a graphic without marks', edit: (reply) => { delete entryOf(reply, 's2').marks } },
  { name: 'a mark that is not an object', edit: (reply) => { entryOf(reply, 's2').marks.push(null) } },
  { name: 'a mark shape that the model does not list', edit: (reply) => { markOf(entryOf(reply, 's2'), 'line').shape = 'arc' } },
  { name: 'a line with a non-number x1', edit: (reply) => { markOf(entryOf(reply, 's2'), 'line').x1 = '1' } },
  { name: 'a rect with a negative width', edit: (reply) => { markOf(entryOf(reply, 's3'), 'rect').width = -1 } },
  { name: 'an ellipse with a negative radius', edit: (reply) => { markOf(entryOf(reply, 's4'), 'ellipse').rx = -1 } },
  { name: 'a head with two points', edit: (reply) => { markOf(entryOf(reply, 's5'), 'head').points.pop() } },
  { name: 'a head point with a non-number x', edit: (reply) => { markOf(entryOf(reply, 's5'), 'head').points[0].x = '1' } },
  { name: 'a polygon with two points', edit: (reply) => { markOf(entryOf(reply, 's6'), 'polygon').points.pop() } },
  { name: 'a cubic with three points', edit: (reply) => { markOf(entryOf(reply, 's7'), 'cubic').points.pop() } },
  { name: 'a not_laid_out list of numbers', edit: (reply) => { reply.result.not_laid_out = [1] } },
  { name: 'an image of zero width', golden: 'scene-image', edit: (reply) => { entryOf(reply, 's2').width = 0 } },
  { name: 'an image of zero height', golden: 'scene-image', edit: (reply) => { entryOf(reply, 's2').height = 0 } },
  { name: 'an image with a non-number x', golden: 'scene-image', edit: (reply) => { entryOf(reply, 's2').x = '0' } },
]

for (const { name, golden = 'scene-graphics', documentId = DOCUMENT_ID, edit } of REFUSED) {
  test(`refuses ${name}`, () => {
    const reply = replyFor(caseNamed(golden))
    edit(reply)
    assert.equal(readRenderScene(reply, documentId), null)
  })
}

for (const [name, value] of [['null', null], ['a string', 'chemifree-scene-10'], ['an array', []]]) {
  test(`refuses a reply that is ${name}`, () => {
    assert.equal(readRenderScene(value, DOCUMENT_ID), null)
  })
}

test('sends the render.scene request body and resolves to the checked layout', async (t) => {
  const { document: doc, layout } = caseNamed('scene-graphics')
  const bodies = service(t, () => json(replyFor(caseNamed('scene-graphics'))))
  const scene = await new DocumentClient().renderScene(DOCUMENT_ID)
  assert.deepEqual(scene.snapshot, { documentId: DOCUMENT_ID, revision: doc.revision })
  assert.deepEqual(scene.objects.filter(isPainted), layout.objects.filter(isPainted))
  assert.equal(bodies.length, 1)
  assert.equal(typeof bodies[0].request_id, 'string')
  assert.deepEqual({ ...bodies[0], request_id: 'fixed' }, {
    contract: 1, request_id: 'fixed', profile: 'preserve-semantics', operation: 'render.scene',
    parameters: { document_id: DOCUMENT_ID },
  })
})

test('a render.scene error reply rejects with its diagnostic', async (t) => {
  service(t, () => json({
    envelope: 'operation_result', contract: 1, outcome: 'error', model_id: 'chemifree-scene-10', document_revision: null,
    loss_report: [], result: null,
    diagnostics: [{ code: 'document_not_found', severity: 'error', path: null, message: 'No such document.', details: {} }],
  }))
  await assert.rejects(new DocumentClient().renderScene(DOCUMENT_ID),
    rejectedWith(ApiError, { code: 'document_not_found', message: 'No such document.' }))
})

test('an error reply without a diagnostic rejects with scene_unavailable', async (t) => {
  service(t, () => json({
    envelope: 'operation_result', contract: 1, outcome: 'error', model_id: 'chemifree-scene-10', document_revision: null,
    loss_report: [], result: null, diagnostics: [],
  }))
  await assert.rejects(new DocumentClient().renderScene(DOCUMENT_ID), rejectedWith(ApiError, { code: 'scene_unavailable' }))
})

test('an ok reply for another document rejects as an incompatible response', async (t) => {
  const reply = replyFor(caseNamed('scene-graphics'))
  reply.result.snapshot.document_id = 'other'
  service(t, () => json(reply))
  await assert.rejects(new DocumentClient().renderScene(DOCUMENT_ID), rejectedWith(ApiError, { code: 'incompatible_response' }))
})

/**
 * A service whose session token belongs to one process: `restart()` starts a new process, so an operation that
 * presents the token of an earlier one is refused as `unauthorized`. `tokens` lists the token of each operation.
 */
function restartableService(t) {
  let current = 1
  const tokens = []
  t.mock.method(globalThis, 'fetch', async (path, init = {}) => {
    if (path === '/api/v1/session') return json({ header: 'x-chemifree-session', token: `process-${current}` })
    assert.equal(path, '/api/v1/operations')
    const token = init.headers['x-chemifree-session']
    tokens.push(token)
    if (token !== `process-${current}`) return json({ api_version: 'v1', code: 'unauthorized', message: 'New process.' }, 401)
    return json(replyFor(caseNamed('scene-graphics')))
  })
  return { tokens, restart: () => { current += 1 } }
}

test('a render.scene refused by a restart rejects with service_restarted, and the next one uses the new session', async (t) => {
  const service = restartableService(t)
  const client = new DocumentClient()
  const generations = []
  client.onRestart(() => generations.push(client.serviceGeneration))
  await client.renderScene(DOCUMENT_ID)
  service.restart()
  await assert.rejects(client.renderScene(DOCUMENT_ID), rejectedWith(ApiError, { code: 'service_restarted' }))
  assert.deepEqual(generations, [1])
  await client.renderScene(DOCUMENT_ID)
  assert.deepEqual(service.tokens, ['process-1', 'process-1', 'process-2'])
})
