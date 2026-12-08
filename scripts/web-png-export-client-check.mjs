// Focused operation-boundary checks for the web PNG picture export (P39 S2): the request, the strict reader of the
// reply, the local refusals before any request, loss consent, the service refusals, and the settings and bytes
// helpers of apps/web/src/lib/png-export.ts. Expected values are written out here, never derived from the modules.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { ApiError, ConsentRequired, DocumentClient } = await import('../apps/web/src/lib/document-contract.ts')
const { DEFAULT_PNG_DPI, PNG_BACKGROUNDS, parsePngBackground, parsePngDpi, pngBlob } = await import('../apps/web/src/lib/png-export.ts')

const digest = 'a'.repeat(64)
const consentDigest = 'b'.repeat(64)
/** A 1x1 PNG in canonical base64. The client checks its signature; the pixel sizes are separate reply fields. */
const pngContent = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg=='
const pngSettings = { dpi: 144, background: 'white' }
const chemicalGraphLoss = {
  feature: 'chemical_graph', source_path: 'document', disposition: 'dropped',
  reason: 'The picture carries no machine-readable chemical graph.', semantic_impact: 'chemistry',
}
const rasterFontLoss = {
  feature: 'raster_font_substituted', source_path: 'document.settings', disposition: 'normalized',
  reason: 'The bundled raster font stands in for the label font.', semantic_impact: 'rendering',
}
const rasterGlyphLoss = {
  feature: 'raster_glyph_missing', source_path: 'document.atoms[a1]', disposition: 'dropped',
  reason: 'The bundled raster font has no glyph for a label character.', semantic_impact: 'rendering',
}
const snapshot = () => ({
  document: { id: 'drawing', title: 'Picture', revision: 3, atoms: [], bonds: [], stereo: { atoms: [], bonds: [], groups: [] } },
  session: { saved_revision: 3, unsaved_changes: false, undo_depth: 0, redo_depth: 0, draft_revision: null },
  recovery: null,
})
/** A valid PNG result for pngSettings. Each call returns fresh objects, so a test may change its own copy. */
const pngResult = (overrides = {}) => ({
  content: pngContent, media_type: 'image/png', view_box: { x: 0, y: 0, width: 120, height: 80 },
  font_table: 'chemifree-label-advance-1', width_px: 240, height_px: 160, dpi: 144, background: 'white',
  font_bundle: 'chemifree-raster-fonts-1', snapshot: snapshot(), ...overrides,
})
/** A partial reply from model chemifree-png-1 with the chemical graph and raster font losses. */
const pngReply = (request, overrides = {}) => ({
  envelope: 'operation_result', contract: 1, request_id: request.request_id,
  operation: 'document.export', profile: 'preserve-semantics', document_revision: 3,
  outcome: 'partial', diagnostics: [], model_id: 'chemifree-png-1',
  loss_report: [chemicalGraphLoss, rasterFontLoss], result: pngResult(), ...overrides,
})
/** A refused reply of the drawing export: no result and no revision, only the given diagnostics. */
const refusedReply = (request, outcome, diagnostics) => ({
  envelope: 'operation_result', contract: 1, request_id: request.request_id,
  operation: 'document.export', profile: 'preserve-semantics', document_revision: null,
  outcome, diagnostics, loss_report: [], result: null,
})
/** The export that a valid pngReply() must yield for pngSettings, with the given losses. */
const pngExpected = (losses) => ({
  content: pngContent, media_type: 'image/png', view_box: { x: 0, y: 0, width: 120, height: 80 },
  font_table: 'chemifree-label-advance-1', width_px: 240, height_px: 160, dpi: 144, background: 'white',
  font_bundle: 'chemifree-raster-fonts-1', model: 'chemifree-png-1', snapshot: snapshot().document, losses,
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

test('PNG export sends only the drawing selector, format, dpi and background before any consent', async (t) => {
  const requests = scripted(t, (request) => pngReply(request))
  await new DocumentClient().exportPng('drawing', pngSettings)
  assert.equal(requests[0].operation, 'document.export')
  assert.equal(requests[0].profile, 'preserve-semantics')
  assert.deepEqual(requests[0].parameters, { format: 'png', document_id: 'drawing', dpi: 144, background: 'white' })
})

test('PNG export adds accepted_losses only when a consent digest is given', async (t) => {
  const requests = scripted(t, (request) => pngReply(request))
  await new DocumentClient().exportPng('drawing', pngSettings, digest)
  assert.deepEqual(requests[0].parameters, {
    format: 'png', document_id: 'drawing', dpi: 144, background: 'white', accepted_losses: digest,
  })
})

test('PNG export returns the picture, view box, size, dpi, background, font bundle, model, snapshot and losses of a partial reply', async (t) => {
  scripted(t, (request) => pngReply(request))
  assert.deepEqual(
    await new DocumentClient().exportPng('drawing', pngSettings),
    pngExpected([chemicalGraphLoss, rasterFontLoss]),
  )
})

test('PNG export ignores an unknown result field and does not copy it into the export', async (t) => {
  scripted(t, (request) => pngReply(request, { result: pngResult({ unknown_result_field: 'ignored' }) }))
  assert.deepEqual(
    await new DocumentClient().exportPng('drawing', pngSettings),
    pngExpected([chemicalGraphLoss, rasterFontLoss]),
  )
})

for (const dpi of [72, 150.5, 600]) {
  test(`PNG export accepts ${dpi} dpi, which is in the range 72 to 600`, async (t) => {
    scripted(t, (request) => pngReply(request, { result: pngResult({ dpi }) }))
    assert.deepEqual(
      await new DocumentClient().exportPng('drawing', { dpi, background: 'white' }),
      { ...pngExpected([chemicalGraphLoss, rasterFontLoss]), dpi },
    )
  })
}

for (const [name, change] of [
  ['a media type other than image/png', (reply) => { reply.result.media_type = 'image/svg+xml' }],
  ['a model_id other than chemifree-png-1', (reply) => { reply.model_id = 'chemifree-png-2' }],
  ['a reply without model_id', (reply) => { delete reply.model_id }],
  ['empty content', (reply) => { reply.result.content = '' }],
  ['content that is not canonical base64', (reply) => { reply.result.content = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg' }],
  ['canonical base64 that is not a PNG', (reply) => { reply.result.content = 'PHN2ZyB4bWxucz0iIi8+' }],
  ['a width of 0 px', (reply) => { reply.result.width_px = 0 }],
  ['a height that is not a whole number of px', (reply) => { reply.result.height_px = 1.5 }],
  ['a width above 16384 px', (reply) => { reply.result.width_px = 16385 }],
  ['a height above 16384 px', (reply) => { reply.result.height_px = 16385 }],
  ['a width that is a string', (reply) => { reply.result.width_px = '240' }],
  ['a dpi other than the one requested', (reply) => { reply.result.dpi = 96 }],
  ['a background other than the one requested', (reply) => { reply.result.background = 'transparent' }],
  ['an empty font bundle', (reply) => { reply.result.font_bundle = '' }],
  ['a missing font table', (reply) => { delete reply.result.font_table }],
  ['a view box of negative width', (reply) => { reply.result.view_box = { x: 0, y: 0, width: -1, height: 80 } }],
  ['a snapshot of another drawing', (reply) => { reply.result.snapshot.document.id = 'other' }],
  ['a document_revision that differs from the snapshot revision', (reply) => { reply.document_revision = 4 }],
]) {
  test(`PNG export rejects ${name} as incompatible_response`, async (t) => {
    scripted(t, (request) => {
      const reply = pngReply(request)
      change(reply)
      return reply
    })
    await assert.rejects(new DocumentClient().exportPng('drawing', pngSettings), { code: 'incompatible_response' })
  })
}

for (const [name, settings, acceptedLosses] of [
  ['a dpi below 72', { dpi: 71, background: 'white' }, undefined],
  ['a dpi above 600', { dpi: 600.5, background: 'white' }, undefined],
  ['a NaN dpi', { dpi: Number.NaN, background: 'white' }, undefined],
  ['an infinite dpi', { dpi: Number.POSITIVE_INFINITY, background: 'white' }, undefined],
  ['a background other than transparent or white', { dpi: 144, background: 'black' }, undefined],
  ['a consent digest that is not hex', pngSettings, 'xyz'],
  ['an uppercase consent digest', pngSettings, 'A'.repeat(64)],
  ['a consent digest that is too short', pngSettings, 'a'.repeat(63)],
]) {
  test(`PNG export refuses ${name} as invalid_request before sending a request`, async (t) => {
    let fetches = 0
    t.mock.method(globalThis, 'fetch', async () => {
      fetches += 1
      return new Response('{}', { status: 500 })
    })
    await assert.rejects(new DocumentClient().exportPng('drawing', settings, acceptedLosses), { code: 'invalid_request' })
    assert.equal(fetches, 0)
  })
}

test('PNG export surfaces a consent refusal as ConsentRequired with its digest, features and losses', async (t) => {
  scripted(t, (request) => refusedReply(request, 'error', [{
    code: 'loss_consent_required', message: 'Review these losses.',
    details: { features: ['raster_glyph_missing'], losses: [rasterGlyphLoss], loss_digest: consentDigest },
  }]))
  await assert.rejects(new DocumentClient().exportPng('drawing', pngSettings), (error) => {
    assert.ok(error instanceof ConsentRequired)
    assert.equal(error.digest, consentDigest)
    assert.deepEqual(error.features, ['raster_glyph_missing'])
    assert.deepEqual(error.losses, [rasterGlyphLoss])
    return true
  })
})

for (const [code, outcome, message] of [
  ['png_too_large', 'error', 'The picture would be 20000 x 100 px; at most 16384 px a side and 67108864 px in all are drawn.'],
  ['png_empty_drawing', 'error', 'The drawing is empty: there is nothing to rasterize.'],
  ['png_rasterizer_unavailable', 'unsupported', 'No PNG rasterizer is connected. No picture was drawn.'],
]) {
  test(`PNG export passes the service refusal ${code} through as an ApiError with its message`, async (t) => {
    scripted(t, (request) => refusedReply(request, outcome, [{ code, message }]))
    await assert.rejects(new DocumentClient().exportPng('drawing', pngSettings), (error) => {
      assert.ok(error instanceof ApiError)
      assert.ok(!(error instanceof ConsentRequired), 'a refusal is not a consent request')
      assert.equal(error.code, code)
      assert.equal(error.message, message)
      return true
    })
  })
}

test('the PNG dpi default is the service default of 96 dpi', () => {
  assert.equal(DEFAULT_PNG_DPI, 96)
})

for (const [text, expected] of [
  ['96', 96], ['72', 72], ['600', 600], ['150.5', 150.5], [' 96 ', 96],
  ['71', null], ['600.01', null], ['', null], ['1e2', null], ['0x60', null], ['+96', null], ['-96', null], ['abc', null],
]) {
  test(`parsePngDpi(${JSON.stringify(text)}) gives ${JSON.stringify(expected)}`, () => {
    assert.equal(parsePngDpi(text), expected)
  })
}

test('the PNG background choices are transparent first, then white', () => {
  assert.deepEqual(PNG_BACKGROUNDS.map((background) => background.id), ['transparent', 'white'])
  assert.deepEqual(PNG_BACKGROUNDS.map((background) => background.label), ['Transparent', 'White'])
})

for (const [text, expected] of [
  ['transparent', 'transparent'], ['white', 'white'], ['White', null], ['black', null], ['', null],
]) {
  test(`parsePngBackground(${JSON.stringify(text)}) gives ${JSON.stringify(expected)}`, () => {
    assert.equal(parsePngBackground(text), expected)
  })
}

test('pngBlob holds the decoded PNG bytes as an image/png Blob', async () => {
  const blob = pngBlob(pngContent)
  assert.equal(blob.type, 'image/png')
  assert.deepEqual(new Uint8Array(await blob.arrayBuffer()), new Uint8Array(Buffer.from(pngContent, 'base64')))
})
