// Checks the web's page setup helpers (apps/web/src/editor/page-setup.ts) and its page plan and commit client
// (DocumentClient.planPageEdit and commitPageEdit). Turning pages on sends A4 portrait with the origin on the view
// box corner less the margins, or (0, 0) without a layout or for an empty drawing. Each edit sends the whole setup,
// with the orientation derived and never sent, and typed lengths convert from the display unit. The page labels,
// the status line and the refusal sentences are what a person reads. Each page edit has one plan and one commit
// operation, and their replies are read strictly: a refusal keeps its code, reason and current revision, and a
// reply that does not answer its input rejects as an incompatible response.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { ApiError, DocumentClient } = await import('../apps/web/src/lib/document-contract.ts')
const {
  defaultPageSetup,
  drawingIsEmpty,
  orientationOf,
  pageCellLabel,
  pageEditDoneText,
  pageEditPlanText,
  pageEditRefusalSentence,
  pageGridStatus,
  pageSetupInput,
  typedCount,
  typedLength,
  withCount,
  withLength,
  withOrientation,
  withPreset,
} = await import('../apps/web/src/editor/page-setup.ts')

const DOCUMENT_ID = 'drawing'
const A4_PORTRAIT = { width: 595.2756, height: 841.8898 }
const A4_LANDSCAPE = { width: 841.8898, height: 595.2756 }
const LOSS = { feature: 'page_setup', source_path: 'document.page_setup', disposition: 'dropped', reason: 'not kept' }
const json = (body, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** The setup that turning pages on gives a drawing whose origin is (-26, -57): A4 portrait, 36 pt margins, one cell. */
function setupFixture() {
  return {
    preset: 'a4',
    size_pt: { ...A4_PORTRAIT },
    margins_pt: { top: 36, right: 36, bottom: 36, left: 36 },
    origin_pt: { x: -26, y: -57 },
    columns: 1,
    rows: 1,
  }
}

/** A page grid as render.scene reports it. */
function grid(cells, offGrid = []) {
  return { cells, offGrid }
}

/** A cell of a page grid; `crossing` lists the units that cross its printable area. */
function cell(index, column, row, crossing = []) {
  const rect = { x: column * A4_PORTRAIT.width, y: row * A4_PORTRAIT.height, ...A4_PORTRAIT }
  return { index, column, row, rect, printableRect: rect, members: [], crossing }
}

/** A page unit that is one object: a graphic, image, caption or group. */
const objectUnit = (id) => ({ object: id })

// The default setup and its origin

test('turning pages on sets A4 portrait with 36 pt margins and one cell, and rounds the origin down from the view box corner less the margins', () => {
  assert.deepEqual(defaultPageSetup({ x: 10.5, y: -20.2, width: 100, height: 80 }, false), setupFixture())
})

test('an origin that lands on zero is +0, which deep equality tells apart from -0', () => {
  assert.deepEqual(defaultPageSetup({ x: 36, y: 36, width: 100, height: 80 }, false).origin_pt, { x: 0, y: 0 })
})

for (const [name, viewBox, empty] of [
  ['without a layout', null, false],
  ['for an empty drawing', { x: 10, y: 10, width: 5, height: 5 }, true],
]) {
  test(`the origin of a new setup is (0, 0) ${name}`, () => {
    assert.deepEqual(defaultPageSetup(viewBox, empty).origin_pt, { x: 0, y: 0 })
  })
}

test('a drawing with no atoms and only instances and groups is empty', () => {
  assert.equal(drawingIsEmpty({ atoms: [], scene: { objects: [{ kind: 'instance', id: 's1' }, { kind: 'group', id: 's2' }] } }), true)
})

test('a drawing with no atoms and no scene is empty', () => {
  assert.equal(drawingIsEmpty({ atoms: [] }), true)
})

for (const kind of ['caption', 'graphic', 'image']) {
  test(`a ${kind} is ink, so the drawing is not empty`, () => {
    assert.equal(drawingIsEmpty({ atoms: [], scene: { objects: [{ kind, id: 's1' }] } }), false)
  })
}

test('an atom is ink, so the drawing is not empty', () => {
  assert.equal(drawingIsEmpty({ atoms: [{ id: 'a1' }], scene: { objects: [] } }), false)
})

// Preset, orientation, lengths and counts: each edit sends the whole setup

test('a size is landscape exactly when its width is greater than its height', () => {
  assert.equal(orientationOf(A4_LANDSCAPE), 'landscape')
  assert.equal(orientationOf(A4_PORTRAIT), 'portrait')
  assert.equal(orientationOf({ width: 100, height: 100 }), 'portrait')
})

for (const [name, current, orientation, size] of [
  ['portrait becomes landscape', A4_PORTRAIT, 'landscape', A4_LANDSCAPE],
  ['landscape becomes portrait', A4_LANDSCAPE, 'portrait', A4_PORTRAIT],
  ['portrait stays portrait', A4_PORTRAIT, 'portrait', A4_PORTRAIT],
  ['landscape stays landscape', A4_LANDSCAPE, 'landscape', A4_LANDSCAPE],
]) {
  test(`an orientation edit swaps the sides only when it differs: ${name}`, () => {
    assert.deepEqual(withOrientation({ ...setupFixture(), size_pt: { ...current } }, orientation), { ...setupFixture(), size_pt: size })
  })
}

for (const [name, current, preset, size] of [
  ['A4 portrait to Letter', A4_PORTRAIT, 'letter', { width: 612, height: 792 }],
  ['A4 landscape to Letter', A4_LANDSCAPE, 'letter', { width: 792, height: 612 }],
  ['Letter portrait to A4', { width: 612, height: 792 }, 'a4', A4_PORTRAIT],
  ['Letter landscape to A4', { width: 792, height: 612 }, 'a4', A4_LANDSCAPE],
]) {
  test(`a paper preset takes its size in the orientation of the setup: ${name}`, () => {
    assert.deepEqual(withPreset({ ...setupFixture(), size_pt: { ...current } }, preset), { ...setupFixture(), preset, size_pt: size })
  })
}

test('choosing Custom keeps the size and sets only the preset', () => {
  assert.deepEqual(withPreset({ ...setupFixture(), size_pt: { ...A4_LANDSCAPE } }, 'custom'), { ...setupFixture(), preset: 'custom', size_pt: A4_LANDSCAPE })
})

for (const [field, pt, change] of [
  ['width', 500, { size_pt: { width: 500, height: 841.8898 } }],
  ['height', 700, { size_pt: { width: 595.2756, height: 700 } }],
  ['top', 20, { margins_pt: { top: 20, right: 36, bottom: 36, left: 36 } }],
  ['right', 20, { margins_pt: { top: 36, right: 20, bottom: 36, left: 36 } }],
  ['bottom', 20, { margins_pt: { top: 36, right: 36, bottom: 20, left: 36 } }],
  ['left', 20, { margins_pt: { top: 36, right: 36, bottom: 36, left: 20 } }],
]) {
  test(`a length edit sets the ${field} and nothing else`, () => {
    assert.deepEqual(withLength(setupFixture(), field, pt), { ...setupFixture(), ...change })
  })
}

for (const [field, value, change] of [
  ['columns', 3, { columns: 3 }],
  ['rows', 2, { rows: 2 }],
]) {
  test(`a count edit sets the ${field} and nothing else`, () => {
    assert.deepEqual(withCount(setupFixture(), field, value), { ...setupFixture(), ...change })
  })
}

for (const [orientation, size] of [['portrait', A4_PORTRAIT], ['landscape', A4_LANDSCAPE]]) {
  test(`the set_page_setup input of a ${orientation} setup has its sizes and no orientation`, () => {
    const view = { ...setupFixture(), size_pt: { ...size }, orientation }
    assert.deepEqual(pageSetupInput(view), { ...setupFixture(), size_pt: size })
  })
}

// Typed values: the display unit converts, and the shown value is no change

for (const [name, text, current, unit, expected] of [
  ['the shown value is no change', '210', 595.2756, 'mm', { kind: 'unchanged' }],
  ['the same shown digits are no change even when the stored size differs in the last digit', '210', 595.28, 'mm', { kind: 'unchanged' }],
  ['millimetres convert to pt', '200', 595.2756, 'mm', { kind: 'set', pt: 566.9291 }],
  ['inches convert to pt', '9', 612, 'in', { kind: 'set', pt: 648 }],
  ['centimetres convert to pt', '5.08', 72, 'cm', { kind: 'set', pt: 144 }],
  ['a negative value is not range-checked here', '-5', 36, 'pt', { kind: 'set', pt: -5 }],
]) {
  test(`typed length: ${name}`, () => {
    assert.deepEqual(typedLength(text, current, unit), expected)
  })
}

for (const text of ['abc', '', '   ', 'Infinity']) {
  test(`typed length ${JSON.stringify(text)} is invalid`, () => {
    assert.deepEqual(typedLength(text, 36, 'pt'), { kind: 'invalid' })
  })
}

for (const [name, text, current, expected] of [
  ['a new count is set', '2', 1, { kind: 'set', value: 2 }],
  ['the shown count is no change', '1', 1, { kind: 'unchanged' }],
  ['a fraction is invalid', '1.5', 1, { kind: 'invalid' }],
  ['text is invalid', 'x', 1, { kind: 'invalid' }],
  ['a blank field is invalid', '', 1, { kind: 'invalid' }],
]) {
  test(`typed count: ${name}`, () => {
    assert.deepEqual(typedCount(text, current), expected)
  })
}

// Page labels, the status line and the refusal sentences

for (const [page, label] of [
  [{ index: 0, column: 0, row: 0 }, 'Page 1 (row 1, column 1)'],
  [{ index: 2, column: 0, row: 1 }, 'Page 3 (row 2, column 1)'],
  [{ index: 3, column: 1, row: 1 }, 'Page 4 (row 2, column 2)'],
]) {
  test(`the page list labels cell ${page.index} from 1 as "${label}"`, () => {
    assert.equal(pageCellLabel(page), label)
  })
}

for (const [name, pages, expected] of [
  ['a crossing item and off-grid items', grid([cell(0, 0, 0, [objectUnit('g1')]), cell(1, 1, 0)], [objectUnit('g2'), objectUnit('g3')]),
    'Page 1 (row 1, column 1): 1 item crosses the printable area. 2 items lie outside every page.'],
  ['two crossing items on one page', grid([cell(0, 0, 0), cell(1, 1, 0, [objectUnit('g1'), objectUnit('g2')])]),
    'Page 2 (row 1, column 2): 2 items cross the printable area.'],
  ['a crossing item on each of two pages', grid([cell(0, 0, 0, [objectUnit('g1')]), cell(1, 1, 0), cell(2, 0, 1), cell(3, 1, 1, [objectUnit('g2')])]),
    'Page 1 (row 1, column 1): 1 item crosses the printable area. Page 4 (row 2, column 2): 1 item crosses the printable area.'],
  ['one item off the grid', grid([cell(0, 0, 0)], [objectUnit('g1')]), '1 item lies outside every page.'],
  ['nothing to report', grid([cell(0, 0, 0), cell(1, 1, 0)]), null],
]) {
  test(`the grid status line for ${name}`, () => {
    assert.equal(pageGridStatus(pages), expected)
  })
}

const twoPages = grid([cell(0, 0, 0), cell(1, 1, 0)])
const crossingAtTo = grid([cell(0, 0, 0), cell(1, 1, 0, [objectUnit('g2')])])
const crossingAtBoth = grid([cell(0, 0, 0, [objectUnit('g1')]), cell(1, 1, 0, [objectUnit('g2')])])
const crossingAtFrom = grid([cell(0, 0, 0, [objectUnit('g1')]), cell(1, 1, 0)])
const refused = (stateReason, message = 'The service refused the edit.') => ({ code: 'invalid_command', message, stateReason })

for (const kind of ['move', 'duplicate']) {
  for (const [name, error, from, to, pages, expected] of [
    ['a stale revision says to try again', { code: 'revision_conflict', message: 'The document is at revision 5.' }, 0, 1, twoPages,
      'The drawing changed after this plan. Try again.'],
    ['a drawing without a page setup', refused('page_setup_missing'), 0, 1, null, 'The drawing has no page setup. Turn pages on first.'],
    ['a page outside the grid', refused('page_index_out_of_range'), 0, 5, twoPages, 'That page is not in the grid. Choose pages from the list.'],
    ['the same page twice', refused('page_same_cell'), 1, 1, twoPages, 'Choose two different pages.'],
    ['the coordinate limit', refused('page_coordinate_limit'), 0, 1, twoPages,
      'The move would put items beyond the document coordinate limit (100,000 pt).'],
    ['a target that is not empty names the target', refused('page_target_not_empty'), 0, 1, twoPages,
      'Page 2 (row 1, column 2) is not empty. Duplicate into an empty page.'],
    ['a reason without a sentence of its own shows the service message',
      { code: 'invalid_command', message: 'The clipboard holds more than one placement.', stateReason: 'clipboard_destination_instances' }, 0, 1, twoPages,
      'The clipboard holds more than one placement.'],
    ['another code shows the service message', { code: 'document_not_found', message: 'No such document.' }, 0, 1, twoPages, 'No such document.'],
  ]) {
    test(`a ${kind} refused for ${name}`, () => {
      assert.equal(pageEditRefusalSentence(kind, error, from, to, pages), expected)
    })
  }
}

for (const [kind, description, pages, expected] of [
  ['move', 'only the target page crosses', crossingAtTo,
    'Page 2 (row 1, column 2) has an item that crosses its printable area. Move it inside the dashed rectangle first.'],
  ['move', 'both pages cross', crossingAtBoth,
    'Page 1 (row 1, column 1) has an item that crosses its printable area. Move it inside the dashed rectangle first.'],
  ['duplicate', 'the source page crosses', crossingAtFrom,
    'Page 1 (row 1, column 1) has an item that crosses its printable area. Move it inside the dashed rectangle first.'],
  ['duplicate', 'only the target page crosses, and a duplicate checks its source', crossingAtTo,
    'Page 1 (row 1, column 1) has an item that crosses its printable area. Move it inside the dashed rectangle first.'],
]) {
  test(`a ${kind} refused for a crossing item names the page to fix when ${description}`, () => {
    assert.equal(pageEditRefusalSentence(kind, refused('page_crossing_unit'), 0, 1, pages), expected)
  })
}

// Plan and done sentences

/** A cell of a page grid that holds one unit, so a move from or to it moves that unit. */
const occupiedCell = (index, column, row) => ({ ...cell(index, column, row), members: [objectUnit(`unit-${index}`)] })
/** Two pages that both hold a unit: a move between them exchanges the units. */
const bothOccupied = grid([occupiedCell(0, 0, 0), occupiedCell(1, 1, 0)])

for (const [kind, text] of [['move', 'Nothing to move.'], ['duplicate', 'Nothing to copy.']]) {
  test(`a ${kind} plan that changes nothing reads "${text}"`, () => {
    assert.equal(pageEditPlanText({ kind, unchanged: true, delta: { dx: 200, dy: 0 }, input: inputOf(0, 1) }, 'pt', twoPages), text)
  })
}

test('a move plan states each page offset in the display unit and asks for confirmation', () => {
  assert.equal(pageEditPlanText({ kind: 'move', unchanged: false, delta: { dx: 595.2756, dy: 0 }, input: inputOf(0, 1) }, 'pt', bothOccupied),
    `Page 1 and page 2 exchange their content: page 1's moves by 595.28 pt across and 0 pt down, page 2's by the opposite. Confirm to apply it as one edit.`)
})

test('a move onto an empty page says that the occupied page moves onto it', () => {
  assert.equal(pageEditPlanText({ kind: 'move', unchanged: false, delta: { dx: 595.2756, dy: 0 }, input: inputOf(0, 1) }, 'pt', grid([occupiedCell(0, 0, 0), cell(1, 1, 0)])),
    `Page 1's content moves by 595.28 pt across and 0 pt down onto empty page 2. Confirm to apply it as one edit.`)
})

test('a move from an empty page moves the target page content onto it by the inverse offset', () => {
  assert.equal(pageEditPlanText({ kind: 'move', unchanged: false, delta: { dx: 595.2756, dy: 0 }, input: inputOf(0, 1) }, 'pt', grid([cell(0, 0, 0), occupiedCell(1, 1, 0)])),
    `Page 2's content moves by -595.28 pt across and 0 pt down onto empty page 1. Confirm to apply it as one edit.`)
})

test('a move from an empty page shows the vertical inverse offset with its sign and a zero offset as 0', () => {
  assert.equal(pageEditPlanText({ kind: 'move', unchanged: false, delta: { dx: 0, dy: 100 }, input: inputOf(0, 1) }, 'mm', grid([cell(0, 0, 0), occupiedCell(1, 0, 1)])),
    `Page 2's content moves by 0 mm across and -35.28 mm down onto empty page 1. Confirm to apply it as one edit.`)
})

test('a duplicate plan states the target page and the offset in the display unit', () => {
  assert.equal(pageEditPlanText({ kind: 'duplicate', unchanged: false, delta: { dx: 0, dy: 100 }, input: inputOf(0, 2) }, 'mm', grid([cell(0, 0, 0), cell(1, 1, 0), cell(2, 0, 1)])),
    `Page 1's content is copied onto page 3, offset by 0 mm across and 35.28 mm down. Confirm to add the copies as one edit.`)
})

for (const [kind, unchanged, text] of [
  ['move', false, 'Moved as one edit. Undo restores the pages.'],
  ['duplicate', false, 'Copied as one edit; the copies are selected. Undo removes them.'],
  ['move', true, 'Nothing to move.'],
  ['duplicate', true, 'Nothing to copy.'],
]) {
  test(`the sentence after a ${kind} commit with unchanged set to ${unchanged}`, () => {
    assert.equal(pageEditDoneText(kind, unchanged), text)
  })
}

// The page plan and commit client

/** The operations of the two page edits: each has a plan and a commit. */
const EDITS = [
  { kind: 'move', plan: 'document.page_move_plan', commit: 'document.page_move' },
  { kind: 'duplicate', plan: 'document.page_duplicate_plan', commit: 'document.page_duplicate' },
]

/** The input of a page edit from cell `from` to cell `to`, planned at revision 4 with atom a1 selected. */
function inputOf(from, to) {
  return { document_id: DOCUMENT_ID, expected_revision: 4, from, to, selection_before: { objects: [], atoms: ['a1'], bonds: [] } }
}

/** The drawing of the scene-cut fixture at `revision`, with its session, in the shape a page operation result holds it. */
function resultAt(revision) {
  const source = sceneCutSource()
  return { document: { ...source.document, revision }, session: source.session, recovery: source.recovery, notes: source.notes }
}

/** A plan from cell 0 to cell 1: the source at revision 4 and the candidate after the edit at revision 5. */
function planResult() {
  return { source: resultAt(4), snapshot: resultAt(5), from: 0, to: 1, delta: { dx: 200, dy: 0 } }
}

/** A committed page edit from cell 0 to cell 1 that leaves the drawing at `revision`. */
function commitResult(revision) {
  return { snapshot: resultAt(revision), from: 0, to: 1, delta: { dx: 200, dy: 0 } }
}

/** The diagnostics of a refused page operation: one entry with its code and the facts in `details`. */
function refusal(code, details) {
  return [{ code, severity: 'error', path: null, message: 'The page edit was refused.', details }]
}

/** A page operation reply as the service writes it: an ok result, or a refusal with its diagnostics. */
function operationReply(body, operation, { revision, outcome = 'ok', result = null, diagnostics = [] }) {
  return {
    envelope: 'operation_result', contract: 1, request_id: body.request_id, operation, profile: 'preserve-semantics',
    outcome, document_revision: revision, result, model_id: null, diagnostics, loss_report: [],
  }
}

/** Answers the session and operation requests; `answer(body, count)` returns the reply to the count-th operation. */
function service(t, answer) {
  const bodies = []
  t.mock.method(globalThis, 'fetch', async (path, init = {}) => {
    if (path === '/api/v1/session') return json({ header: 'x-chemifree-session', token: 'page-service' })
    assert.equal(path, '/api/v1/operations')
    assert.equal(init.method, 'POST')
    const body = JSON.parse(init.body)
    bodies.push(body)
    return json(answer(body, bodies.length))
  })
  return bodies
}

/** A validator for `assert.rejects`: the rejection is a `type` whose listed fields have the expected values. */
function rejectedWith(type, expected) {
  return (error) => {
    assert.ok(error instanceof type, `expected a ${type.name}, got ${error}`)
    assert.deepEqual(Object.fromEntries(Object.keys(expected).map((key) => [key, error[key]])), expected)
    return true
  }
}

/** Replies that a plan must refuse: each changes a fresh ok plan reply for the edit `edit` (its plan and commit names). */
const PLAN_DEFECTS = [
  ['a from cell that is not echoed', (reply) => { reply.result.from = 1 }],
  ['a to cell that is not echoed', (reply) => { reply.result.to = 2 }],
  ['a source at another revision', (reply) => { reply.result.source = resultAt(3) }],
  ['a source of another document', (reply) => { reply.result.source.document.id = 'other' }],
  ['no source', (reply) => { delete reply.result.source }],
  ['a candidate two revisions on', (reply) => { reply.result.snapshot = resultAt(6) }],
  ['a candidate of another document', (reply) => { reply.result.snapshot.document.id = 'other' }],
  ['a delta whose dx is a string', (reply) => { reply.result.delta.dx = '200' }],
  ['a delta without dy', (reply) => { delete reply.result.delta.dy }],
  ['an envelope at another revision', (reply) => { reply.document_revision = 5 }],
  ['losses on an ok reply', (reply) => { reply.loss_report = [LOSS] }],
  ['a partial outcome with losses', (reply) => { reply.outcome = 'partial'; reply.loss_report = [LOSS] }],
  ['the reply of the commit operation', (reply, edit) => { reply.operation = edit.commit }],
  ['another request id', (reply) => { reply.request_id = 'other' }],
]

/** Replies that a commit must refuse, with the same fresh ok commit reply as the base. */
const COMMIT_DEFECTS = [
  ['a source', (reply) => { reply.result.source = resultAt(4) }],
  ['an envelope at the revision before its snapshot', (reply) => { reply.document_revision = 4 }],
  ['a candidate two revisions on', (reply) => { reply.result.snapshot = resultAt(6) }],
  ['a from cell that is not echoed', (reply) => { reply.result.from = 1 }],
  ['a delta whose dx is a string', (reply) => { reply.result.delta.dx = '200' }],
  ['losses on an ok reply', (reply) => { reply.loss_report = [LOSS] }],
  ['a partial outcome with losses', (reply) => { reply.outcome = 'partial'; reply.loss_report = [LOSS] }],
  ['the reply of the plan operation', (reply, edit) => { reply.operation = edit.plan }],
]

for (const { kind, plan, commit } of EDITS) {
  test(`${kind}: the plan sends ${plan} with its input and reads the candidate after the edit`, async (t) => {
    const input = inputOf(0, 1)
    const bodies = service(t, (body) => operationReply(body, plan, { revision: 4, result: planResult() }))
    const result = await new DocumentClient().planPageEdit(kind, input)
    assert.equal(bodies.length, 1)
    assert.equal(typeof bodies[0].request_id, 'string')
    assert.deepEqual({ ...bodies[0], request_id: 'fixed' }, {
      contract: 1, request_id: 'fixed', profile: 'preserve-semantics', operation: plan, parameters: input,
    })
    assert.equal(result.kind, kind)
    assert.deepEqual(result.input, input)
    assert.equal(result.source.document.revision, 4)
    assert.equal(result.snapshot.document.revision, 5)
    assert.deepEqual(result.delta, { dx: 200, dy: 0 })
    assert.equal(result.unchanged, false)
  })

  test(`${kind}: a plan whose candidate keeps the source revision is unchanged`, async (t) => {
    service(t, (body) => operationReply(body, plan, { revision: 4, result: { ...planResult(), snapshot: resultAt(4) } }))
    const result = await new DocumentClient().planPageEdit(kind, inputOf(0, 1))
    assert.equal(result.unchanged, true)
    assert.equal(result.snapshot.document.revision, 4)
  })

  for (const [name, code, revision, details, expected] of [
    ['a crossing item', 'invalid_command', 4, { reason: 'page_crossing_unit', current_revision: 4 },
      { code: 'invalid_command', stateReason: 'page_crossing_unit', currentRevision: 4 }],
    ['a stale revision', 'revision_conflict', 5, { current_revision: 5 }, { code: 'revision_conflict', currentRevision: 5 }],
  ]) {
    test(`${kind}: a plan refused for ${name} rejects with its code, reason and revision`, async (t) => {
      service(t, (body) => operationReply(body, plan, { revision, outcome: 'error', diagnostics: refusal(code, details) }))
      await assert.rejects(new DocumentClient().planPageEdit(kind, inputOf(0, 1)), rejectedWith(ApiError, expected))
    })
  }

  for (const [name, defect] of PLAN_DEFECTS) {
    test(`${kind}: a plan reply with ${name} rejects as an incompatible response`, async (t) => {
      service(t, (body) => {
        const reply = operationReply(body, plan, { revision: 4, result: planResult() })
        defect(reply, { plan, commit })
        return reply
      })
      await assert.rejects(new DocumentClient().planPageEdit(kind, inputOf(0, 1)), rejectedWith(ApiError, { code: 'incompatible_response' }))
    })
  }

  test(`${kind}: the commit sends ${commit} with the plan's input and resolves the new snapshot`, async (t) => {
    const input = inputOf(0, 1)
    const bodies = service(t, (body) => operationReply(body, commit, { revision: 5, result: commitResult(5) }))
    const result = await new DocumentClient().commitPageEdit(kind, input)
    assert.equal(bodies.length, 1)
    assert.equal(typeof bodies[0].request_id, 'string')
    assert.deepEqual({ ...bodies[0], request_id: 'fixed' }, {
      contract: 1, request_id: 'fixed', profile: 'preserve-semantics', operation: commit, parameters: input,
    })
    assert.equal(result.kind, kind)
    assert.deepEqual(result.input, input)
    assert.equal(result.snapshot.document.revision, 5)
    assert.deepEqual(result.delta, { dx: 200, dy: 0 })
    assert.equal(result.unchanged, false)
  })

  test(`${kind}: a commit that changed nothing resolves unchanged at the same revision`, async (t) => {
    service(t, (body) => operationReply(body, commit, { revision: 4, result: commitResult(4) }))
    const result = await new DocumentClient().commitPageEdit(kind, inputOf(0, 1))
    assert.equal(result.unchanged, true)
    assert.equal(result.snapshot.document.revision, 4)
  })

  test(`${kind}: a commit refused for a stale revision rejects with revision_conflict and the current revision`, async (t) => {
    service(t, (body) => operationReply(body, commit, { revision: 5, outcome: 'error', diagnostics: refusal('revision_conflict', { current_revision: 5 }) }))
    await assert.rejects(new DocumentClient().commitPageEdit(kind, inputOf(0, 1)), rejectedWith(ApiError, { code: 'revision_conflict', currentRevision: 5 }))
  })

  for (const [name, defect] of COMMIT_DEFECTS) {
    test(`${kind}: a commit reply with ${name} rejects as an incompatible response`, async (t) => {
      service(t, (body) => {
        const reply = operationReply(body, commit, { revision: 5, result: commitResult(5) })
        defect(reply, { plan, commit })
        return reply
      })
      await assert.rejects(new DocumentClient().commitPageEdit(kind, inputOf(0, 1)), rejectedWith(ApiError, { code: 'incompatible_response' }))
    })
  }
}
