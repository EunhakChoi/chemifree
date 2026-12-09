// Client checks for the export region (P40 S5): the `region` parameter that the SVG, PNG and PDF exports send, the local
// refusals before any request, the region each reply must echo back, and the Export card helpers of
// apps/web/src/lib/export-region.ts. Expected values are written out here, never derived from the modules.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { ApiError, DocumentClient } = await import('../apps/web/src/lib/document-contract.ts')
const { availableRegionChoice, regionOptions, requestRegion, selectionIsEmpty } = await import('../apps/web/src/lib/export-region.ts')

const digest = 'a'.repeat(64)
const svgContent = '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80"/>'
/** A 1x1 PNG in canonical base64. The client checks its signature; the pixel sizes are separate reply fields. */
const pngContent = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg=='
const pdfContent = Buffer.from('%PDF-1.7\n%chemifree\n').toString('base64')
const snapshot = () => ({
  document: { id: 'drawing', title: 'Picture', revision: 3, atoms: [], bonds: [], stereo: { atoms: [], bonds: [], groups: [] } },
  session: { saved_revision: 3, unsaved_changes: false, undo_depth: 0, redo_depth: 0, draft_revision: null },
  recovery: null,
})
const viewBox = () => ({ x: 0, y: 0, width: 120, height: 80 })
const pdfPages = () => [
  { index: 0, width_pt: 595.2756, height_pt: 841.8898 },
  { index: 1, width_pt: 841.8898, height_pt: 595.2756 },
]
const pageRegion = () => ({ kind: 'page', index: 2 })
const selectionRegion = () => ({ kind: 'selection', selection: { objects: ['s3'], atoms: ['a1'], bonds: [] } })
const wholeDrawing = () => ({ kind: 'drawing' })

/**
 * The three picture exports that take a region. `parameters` is the request of an export with no region and no consent,
 * `run` calls the client as the Export card does, `fields` is a valid reply result without a region echo, and `expected`
 * is the export that such a reply yields with no losses.
 */
const FORMATS = [
  {
    name: 'SVG',
    parameters: { format: 'svg', document_id: 'drawing' },
    model: 'chemifree-svg-11',
    run: (client, region, accepted) => client.exportSvg('drawing', accepted, region),
    fields: () => ({
      content: svgContent, media_type: 'image/svg+xml', view_box: viewBox(), font_table: 'chemifree-label-advance-1', snapshot: snapshot(),
    }),
    expected: () => ({
      content: svgContent, media_type: 'image/svg+xml', view_box: viewBox(), font_table: 'chemifree-label-advance-1',
      model: 'chemifree-svg-11', snapshot: snapshot().document, losses: [],
    }),
  },
  {
    name: 'PNG',
    parameters: { format: 'png', document_id: 'drawing', dpi: 96, background: 'white' },
    model: 'chemifree-png-1',
    run: (client, region, accepted) => client.exportPng('drawing', { dpi: 96, background: 'white' }, accepted, region),
    fields: () => ({
      content: pngContent, media_type: 'image/png', view_box: viewBox(), font_table: 'chemifree-label-advance-1', width_px: 240,
      height_px: 160, dpi: 96, background: 'white', font_bundle: 'chemifree-raster-fonts-1', snapshot: snapshot(),
    }),
    expected: () => ({
      content: pngContent, media_type: 'image/png', view_box: viewBox(), font_table: 'chemifree-label-advance-1', width_px: 240,
      height_px: 160, dpi: 96, background: 'white', font_bundle: 'chemifree-raster-fonts-1', model: 'chemifree-png-1',
      snapshot: snapshot().document, losses: [],
    }),
  },
  {
    name: 'PDF',
    parameters: { format: 'pdf', document_id: 'drawing' },
    model: 'chemifree-pdf-1',
    run: (client, region, accepted) => client.exportPdf('drawing', accepted, region),
    fields: () => ({
      content: pdfContent, media_type: 'application/pdf', page_count: 2, pages: pdfPages(), font_bundle: 'chemifree-raster-fonts-1',
      snapshot: snapshot(),
    }),
    expected: () => ({
      content: pdfContent, media_type: 'application/pdf', page_count: 2, pages: pdfPages(), font_bundle: 'chemifree-raster-fonts-1',
      model: 'chemifree-pdf-1', snapshot: snapshot().document, losses: [],
    }),
  },
]

/** Requests that the local refusals must stop before any fetch. Each region is refused as invalid_request. */
const INVALID_REGIONS = [
  ['a page index of -1', { kind: 'page', index: -1 }],
  ['a page index of 1.5', { kind: 'page', index: 1.5 }],
  ['a page index of NaN', { kind: 'page', index: Number.NaN }],
  ['a page index that is the string "1"', { kind: 'page', index: '1' }],
  ['a selection with numeric atoms and no other lists', { kind: 'selection', selection: { atoms: [1] } }],
  ['a selection without bonds', { kind: 'selection', selection: { objects: ['s3'], atoms: ['a1'] } }],
  ['a selection that repeats an atom', { kind: 'selection', selection: { objects: [], atoms: ['a1', 'a1'], bonds: [] } }],
  ['a region kind of pages', { kind: 'pages' }],
]

/**
 * Echoes that name another region than the one sent: each row sends `sent()`, and `change` writes the echo that the
 * reply carries in its result.
 */
const MISMATCHES = [
  ['page 2 sent, reply names page 1', pageRegion, (result) => { result.region = { kind: 'page', index: 1 } }],
  ['page 2 sent, reply has no region', pageRegion, (result) => { delete result.region }],
  ['selection sent, reply names other atoms', selectionRegion, (result) => {
    result.region = { kind: 'selection', selection: { objects: ['s3'], atoms: ['a2'], bonds: [] } }
  }],
  ['selection sent, reply names the whole drawing', selectionRegion, (result) => { result.region = { kind: 'drawing' } }],
  ['whole drawing sent, reply names page 0', wholeDrawing, (result) => { result.region = { kind: 'page', index: 0 } }],
]

/**
 * Echoes that a drawing request accepts: a reply may name the whole drawing or carry no region. The request sends no
 * region for an absent region, and the whole-drawing region is also sent as no region.
 */
const DRAWING_ECHOES = [
  ['no region sent, reply names the whole drawing', () => undefined, (result) => { result.region = { kind: 'drawing' } }],
  ['no region sent, reply has no region', () => undefined, () => {}],
  ['the whole drawing sent, reply names the whole drawing', wholeDrawing, (result) => { result.region = { kind: 'drawing' } }],
  ['the whole drawing sent, reply has no region', wholeDrawing, () => {}],
]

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

/**
 * A valid reply to `request` from the format's model. Like the service, it echoes the region the request names, inside its
 * result; `change` may then alter the result.
 */
function formatReply(format, request, change = () => {}) {
  const result = format.fields()
  if (request.parameters.region !== undefined) {
    result.region = request.parameters.region
    if (format.name === 'PDF') Object.assign(result, onePagePdf(request.parameters.region))
  }
  change(result)
  return {
    envelope: 'operation_result', contract: 1, request_id: request.request_id,
    operation: 'document.export', profile: 'preserve-semantics', document_revision: 3,
    outcome: 'ok', diagnostics: [], model_id: format.model, loss_report: [], result,
  }
}

/** The page fields of a PDF of a page or selection region: one A4 portrait page carrying the cell index, or 0 for a selection. */
function onePagePdf(region) {
  return { page_count: 1, pages: [{ index: region.kind === 'page' ? region.index : 0, width_pt: 595.2756, height_pt: 841.8898 }] }
}

/** A validator for assert.rejects: the rejection is an ApiError with this code. */
function rejectsWith(code) {
  return (error) => {
    assert.ok(error instanceof ApiError)
    assert.equal(error.code, code)
    return true
  }
}

for (const format of FORMATS) {
  for (const [label, region] of [['an absent region', () => undefined], ['the whole-drawing region', wholeDrawing]]) {
    test(`${format.name} export sends no region parameter for ${label}`, async (t) => {
      const requests = scripted(t, (request) => formatReply(format, request))
      assert.deepEqual(await format.run(new DocumentClient(), region()), format.expected())
      assert.equal(requests.length, 1)
      assert.equal(requests[0].operation, 'document.export')
      assert.deepEqual(requests[0].parameters, format.parameters)
    })
  }
}

for (const format of FORMATS) {
  for (const [label, region] of [['page', pageRegion], ['selection', selectionRegion]]) {
    for (const [consent, accepted, extra] of [
      ['without consent', undefined, {}],
      ['with a consent digest', digest, { accepted_losses: digest }],
    ]) {
      test(`${format.name} export sends the ${label} region as given ${consent}`, async (t) => {
        const requests = scripted(t, (request) => formatReply(format, request))
        const expected = format.expected()
        if (format.name === 'PDF') Object.assign(expected, onePagePdf(region()))
        assert.deepEqual(await format.run(new DocumentClient(), region(), accepted), expected)
        assert.equal(requests.length, 1)
        assert.deepEqual(requests[0].parameters, { ...format.parameters, region: region(), ...extra })
      })
    }
  }
}

for (const format of FORMATS) {
  for (const [label, region, change] of DRAWING_ECHOES) {
    test(`${format.name} export accepts ${label}`, async (t) => {
      scripted(t, (request) => formatReply(format, request, change))
      assert.deepEqual(await format.run(new DocumentClient(), region()), format.expected())
    })
  }
}

for (const format of FORMATS) {
  for (const [label, sent, change] of MISMATCHES) {
    test(`${format.name} export: ${label} is incompatible_response`, async (t) => {
      scripted(t, (request) => formatReply(format, request, change))
      await assert.rejects(format.run(new DocumentClient(), sent()), rejectsWith('incompatible_response'))
    })
  }
}

for (const format of FORMATS) {
  for (const [label, region] of INVALID_REGIONS) {
    test(`${format.name} export refuses ${label} as invalid_request before any request`, async (t) => {
      let fetches = 0
      t.mock.method(globalThis, 'fetch', async () => {
        fetches += 1
        return new Response('{}', { status: 500 })
      })
      await assert.rejects(format.run(new DocumentClient(), region), rejectsWith('invalid_request'))
      assert.equal(fetches, 0)
    })
  }
}

// A page or selection region PDF holds one page, which carries the chosen cell's index (0 for a selection) rather than
// its position in a page list.
const ONE_PAGE_MISMATCHES = [
  ['page 2 with its page numbered 0', pageRegion, (result) => { result.pages[0].index = 0 }],
  ['page 2 with two pages', pageRegion, (result) => {
    result.page_count = 2
    result.pages = [{ index: 2, width_pt: 595.2756, height_pt: 841.8898 }, { index: 3, width_pt: 595.2756, height_pt: 841.8898 }]
  }],
  ['page 2 with its index as text', pageRegion, (result) => { result.pages[0].index = '2' }],
  ['a selection with its page numbered 1', selectionRegion, (result) => { result.pages[0].index = 1 }],
]

for (const [label, region, change] of ONE_PAGE_MISMATCHES) {
  test(`PDF export of ${label} is incompatible_response`, async (t) => {
    const pdf = FORMATS.find((format) => format.name === 'PDF')
    scripted(t, (request) => formatReply(pdf, request, change))
    await assert.rejects(pdf.run(new DocumentClient(), region()), rejectsWith('incompatible_response'))
  })
}

const withoutPages = { page_setup: null }
const twoByTwo = { page_setup: { columns: 2, rows: 2 } }

test('regionOptions without a page setup offers the whole drawing and a disabled Selection while the selection is empty', () => {
  assert.deepEqual(regionOptions(withoutPages, true), [
    { value: 'drawing', label: 'Whole drawing', disabled: false },
    { value: 'selection', label: 'Selection', disabled: true },
  ])
})

test('regionOptions lists each page cell by its 1-based row and column, then an enabled Selection', () => {
  assert.deepEqual(regionOptions(twoByTwo, false), [
    { value: 'drawing', label: 'Whole drawing', disabled: false },
    { value: 'page-0', label: 'Page 1 (row 1, column 1)', disabled: false },
    { value: 'page-1', label: 'Page 2 (row 1, column 2)', disabled: false },
    { value: 'page-2', label: 'Page 3 (row 2, column 1)', disabled: false },
    { value: 'page-3', label: 'Page 4 (row 2, column 2)', disabled: false },
    { value: 'selection', label: 'Selection', disabled: false },
  ])
})

for (const [choice, setup, setupLabel, expected] of [
  ['page-3', twoByTwo, 'a 2 x 2 page setup', 'page-3'],
  ['page-0', twoByTwo, 'a 2 x 2 page setup', 'page-0'],
  ['page-4', twoByTwo, 'a 2 x 2 page setup', 'drawing'],
  ['page-0', withoutPages, 'no page setup', 'drawing'],
  ['page-01', twoByTwo, 'a 2 x 2 page setup', 'drawing'],
  ['selection', withoutPages, 'no page setup', 'selection'],
  ['bogus', twoByTwo, 'a 2 x 2 page setup', 'drawing'],
]) {
  test(`availableRegionChoice(${JSON.stringify(choice)}) with ${setupLabel} gives ${JSON.stringify(expected)}`, () => {
    assert.equal(availableRegionChoice(choice, setup), expected)
  })
}

test('requestRegion sends the whole drawing as the drawing region', () => {
  assert.deepEqual(requestRegion('drawing', { objects: ['s3'], atoms: ['a1'], bonds: [] }), { kind: 'drawing' })
})

test('requestRegion names the page cell index of a page choice', () => {
  assert.deepEqual(requestRegion('page-2', { objects: ['s3'], atoms: ['a1'], bonds: [] }), { kind: 'page', index: 2 })
})

test('requestRegion copies the frozen selection, so later changes to it do not reach the region', () => {
  const selection = { objects: ['s3'], atoms: ['a1'], bonds: [] }
  const region = requestRegion('selection', selection)
  assert.deepEqual(region, { kind: 'selection', selection: { objects: ['s3'], atoms: ['a1'], bonds: [] } })
  selection.objects.push('s4')
  selection.atoms.length = 0
  selection.bonds.push('b1')
  assert.deepEqual(region, { kind: 'selection', selection: { objects: ['s3'], atoms: ['a1'], bonds: [] } })
})

for (const [selection, expected] of [
  [{ objects: [], atoms: [], bonds: [] }, true],
  [{ objects: ['s3'], atoms: [], bonds: [] }, false],
  [{ objects: [], atoms: ['a1'], bonds: [] }, false],
  [{ objects: [], atoms: [], bonds: ['b1'] }, false],
]) {
  test(`selectionIsEmpty(${JSON.stringify(selection)}) is ${expected}`, () => {
    assert.equal(selectionIsEmpty(selection), expected)
  })
}
