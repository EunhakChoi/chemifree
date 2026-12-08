// Focused operation-boundary checks for the web PDF document export (P40 S4b): the request, the strict reader of the
// S4a reply, the local refusals before any request, loss consent, the service refusals, and the bytes and page-text
// helpers of apps/web/src/lib/pdf-export.ts. Expected values are written out here, never derived from the modules.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { ApiError, ConsentRequired, DocumentClient } = await import('../apps/web/src/lib/document-contract.ts')
const { pdfBlob, pdfPageText } = await import('../apps/web/src/lib/pdf-export.ts')

const consentDigest = 'b'.repeat(64)
/** A PDF in canonical base64. Its first bytes are the PDF signature, which the client checks. */
const pdfContent = Buffer.from('%PDF-1.7\n%chemifree\n').toString('base64')
const chemicalGraphLoss = {
  feature: 'chemical_graph', source_path: 'document', disposition: 'dropped',
  reason: 'The PDF carries no machine-readable chemical graph.', semantic_impact: 'chemistry',
}
const pageCrossingLoss = {
  feature: 'pdf_page_crossing', source_path: 'document.page_setup.cells[0]', disposition: 'dropped',
  reason: 'These units cross the printable area of their page cell, so their ink may be cut at the page edge.',
  semantic_impact: 'rendering',
}
const snapshot = () => ({
  document: { id: 'drawing', title: 'Drawing', revision: 3, atoms: [], bonds: [], stereo: { atoms: [], bonds: [], groups: [] } },
  session: { saved_revision: 3, unsaved_changes: false, undo_depth: 0, redo_depth: 0, draft_revision: null },
  recovery: null,
})
/** A valid S4a result: two pages, no view box, and unknown fields that the reader must not copy. Each call returns fresh objects. */
const pdfResult = (overrides = {}) => ({
  content: pdfContent, media_type: 'application/pdf', page_count: 2,
  pages: [
    { index: 0, width_pt: 595.2756, height_pt: 841.8898, extra: true },
    { index: 1, width_pt: 841.8898, height_pt: 595.2756 },
  ],
  font_bundle: 'chemifree-raster-fonts-1', unknown_field: 1, snapshot: snapshot(), ...overrides,
})
/** A partial reply from model chemifree-pdf-1 with the chemical graph loss. */
const pdfReply = (request, overrides = {}) => ({
  envelope: 'operation_result', contract: 1, request_id: request.request_id,
  operation: 'document.export', profile: 'preserve-semantics', document_revision: 3,
  outcome: 'partial', diagnostics: [], model_id: 'chemifree-pdf-1',
  loss_report: [chemicalGraphLoss], result: pdfResult(), ...overrides,
})
/** A refused reply of the drawing export: no result and no revision, only the given diagnostics. */
const refusedReply = (request, outcome, diagnostics) => ({
  envelope: 'operation_result', contract: 1, request_id: request.request_id,
  operation: 'document.export', profile: 'preserve-semantics', document_revision: null,
  outcome, diagnostics, loss_report: [], result: null,
})
/** The export that a valid pdfReply() must yield. */
const pdfExpected = () => ({
  content: pdfContent, media_type: 'application/pdf', page_count: 2,
  pages: [
    { index: 0, width_pt: 595.2756, height_pt: 841.8898 },
    { index: 1, width_pt: 841.8898, height_pt: 595.2756 },
  ],
  font_bundle: 'chemifree-raster-fonts-1', model: 'chemifree-pdf-1', snapshot: snapshot().document,
  losses: [chemicalGraphLoss],
})

/** HTTP alone is replaced; the real client validates every response and request. */
function scripted(t, reply) {
  const requests = []
  t.mock.method(globalThis, 'fetch', async (url, init = {}) => {
    const json = (body, status = 200) => new Response(JSON.stringify(body), {
      status, headers: { 'content-type': 'application/json' },
    })
    if (url === '/api/v1/session') return json({ header: 'x-chemifree-session', token: 'test-session' })
    assert.equal(url, '/api/v1/operations')
    assert.equal(init.method, 'POST')
    assert.equal(init.headers['x-chemifree-session'], 'test-session')
    const request = JSON.parse(init.body)
    requests.push(request)
    return json(reply(request))
  })
  return requests
}

test('PDF export sends only the drawing selector and format before any consent', async (t) => {
  const requests = scripted(t, (request) => pdfReply(request))
  await new DocumentClient().exportPdf('drawing')
  assert.equal(requests.length, 1)
  assert.equal(requests[0].operation, 'document.export')
  assert.equal(requests[0].profile, 'preserve-semantics')
  assert.deepEqual(requests[0].parameters, { format: 'pdf', document_id: 'drawing' })
})

test('PDF export adds accepted_losses only when a consent digest is given', async (t) => {
  const requests = scripted(t, (request) => pdfReply(request))
  await new DocumentClient().exportPdf('drawing', 'a'.repeat(64))
  assert.equal(requests.length, 1)
  assert.deepEqual(requests[0].parameters, { format: 'pdf', document_id: 'drawing', accepted_losses: 'a'.repeat(64) })
})

test('PDF export reads a partial reply without a view box into the documented fields only', async (t) => {
  scripted(t, (request) => pdfReply(request))
  assert.deepEqual(await new DocumentClient().exportPdf('drawing'), pdfExpected())
})

for (const [name, acceptedLosses] of [
  ['an uppercase consent digest', 'A'.repeat(64)],
  ['a consent digest that is too short', 'abc'],
  ['an empty consent digest', ''],
]) {
  test(`PDF export refuses ${name} as invalid_request before any request`, async (t) => {
    let fetches = 0
    t.mock.method(globalThis, 'fetch', async () => {
      fetches += 1
      return new Response('{}', { status: 500 })
    })
    await assert.rejects(new DocumentClient().exportPdf('drawing', acceptedLosses), (error) => {
      assert.ok(error instanceof ApiError)
      assert.equal(error.code, 'invalid_request')
      return true
    })
    assert.equal(fetches, 0)
  })
}

for (const [name, change] of [
  ['content that is canonical base64 of a PNG, not a PDF', (reply) => { reply.result.content = Buffer.from('%PNG-1.7xx').toString('base64') }],
  ['content that is not canonical base64', (reply) => { reply.result.content = 'JVBERi0xLjc' }],
  ['empty content', (reply) => { reply.result.content = '' }],
  ['a media type other than application/pdf', (reply) => { reply.result.media_type = 'image/png' }],
  ['a model_id other than chemifree-pdf-1', (reply) => { reply.model_id = 'chemifree-png-1' }],
  ['a reply without model_id', (reply) => { delete reply.model_id }],
  ['a page_count of 3 for two pages', (reply) => { reply.result.page_count = 3 }],
  ['an empty page list with page_count 0', (reply) => { reply.result.page_count = 0; reply.result.pages = [] }],
  ['pages out of order (index 1 then 0)', (reply) => {
    reply.result.pages = [
      { index: 1, width_pt: 841.8898, height_pt: 595.2756 },
      { index: 0, width_pt: 595.2756, height_pt: 841.8898 },
    ]
  }],
  ['pages skipping an index (index 0 then 2)', (reply) => {
    reply.result.pages = [
      { index: 0, width_pt: 595.2756, height_pt: 841.8898 },
      { index: 2, width_pt: 841.8898, height_pt: 595.2756 },
    ]
  }],
  ['a page width of 0 pt', (reply) => { reply.result.pages[0].width_pt = 0 }],
  ['a page height of -1 pt', (reply) => { reply.result.pages[0].height_pt = -1 }],
  ['a page width that is a string', (reply) => { reply.result.pages[0].width_pt = '595' }],
  ['an empty font bundle', (reply) => { reply.result.font_bundle = '' }],
  ['a missing font bundle', (reply) => { delete reply.result.font_bundle }],
  ['a snapshot that is not a record', (reply) => { reply.result.snapshot = 'drawing' }],
  ['a snapshot of another drawing', (reply) => { reply.result.snapshot.document.id = 'other' }],
  ['a document_revision that differs from the snapshot revision', (reply) => { reply.document_revision = 4 }],
]) {
  test(`PDF export rejects ${name} as incompatible_response`, async (t) => {
    scripted(t, (request) => {
      const reply = pdfReply(request)
      change(reply)
      return reply
    })
    await assert.rejects(new DocumentClient().exportPdf('drawing'), (error) => {
      assert.ok(error instanceof ApiError)
      assert.equal(error.code, 'incompatible_response')
      return true
    })
  })
}

test('PDF export surfaces a consent refusal as ConsentRequired with its digest, features and losses', async (t) => {
  scripted(t, (request) => refusedReply(request, 'error', [{
    code: 'loss_consent_required', message: 'Review these losses.',
    details: { features: ['pdf_page_crossing'], losses: [pageCrossingLoss], loss_digest: consentDigest },
  }]))
  await assert.rejects(new DocumentClient().exportPdf('drawing'), (error) => {
    assert.ok(error instanceof ConsentRequired)
    assert.equal(error.code, 'loss_consent_required')
    assert.equal(error.digest, consentDigest)
    assert.deepEqual(error.features, ['pdf_page_crossing'])
    assert.deepEqual(error.losses, [pageCrossingLoss])
    return true
  })
})

for (const [code, outcome, message] of [
  ['pdf_too_large', 'error', 'The page would be 20000 x 100 pt; at most 14400 pt a side is written.'],
  ['pdf_empty_drawing', 'error', 'The drawing is empty and has no page setup: there is nothing to write.'],
  ['pdf_writer_unavailable', 'unsupported', 'No PDF writer is connected. No PDF was written.'],
]) {
  test(`PDF export passes the service refusal ${code} through as an ApiError with its message`, async (t) => {
    scripted(t, (request) => refusedReply(request, outcome, [{ code, message }]))
    await assert.rejects(new DocumentClient().exportPdf('drawing'), (error) => {
      assert.ok(error instanceof ApiError)
      assert.ok(!(error instanceof ConsentRequired), 'a refusal is not a consent request')
      assert.equal(error.code, code)
      assert.equal(error.message, message)
      return true
    })
  })
}

test('pdfBlob holds the decoded PDF bytes as an application/pdf Blob', async () => {
  const blob = pdfBlob(pdfContent)
  assert.equal(blob.type, 'application/pdf')
  const bytes = Buffer.from(await blob.arrayBuffer())
  assert.equal(bytes.toString('latin1'), '%PDF-1.7\n%chemifree\n')
  assert.equal(bytes.toString('latin1', 0, 5), '%PDF-')
})

for (const [page, unit, expected] of [
  [{ index: 0, width_pt: 595.2756, height_pt: 841.8898 }, 'pt', 'Page 1: 595.28 pt × 841.89 pt'],
  [{ index: 1, width_pt: 841.8898, height_pt: 595.2756 }, 'mm', 'Page 2: 297 mm × 210 mm'],
  [{ index: 0, width_pt: 612, height_pt: 792 }, 'in', 'Page 1: 8.5 in × 11 in'],
]) {
  test(`pdfPageText gives ${JSON.stringify(expected)} for a page shown in ${unit}`, () => {
    assert.equal(pdfPageText(page, unit), expected)
  })
}
