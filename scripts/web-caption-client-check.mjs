import assert from 'node:assert/strict'
import { after, before, describe, test } from 'node:test'
import { fileURLToPath } from 'node:url'

import { ringSource } from './lib/ring-fixture.mjs'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'

const { parseCaptionSize } = await import('../apps/web/src/lib/caption-input.ts')
const { validCaptionRuns, isDocumentResponse } = await import('../apps/web/src/lib/document-contract.ts')
const { selectionMove, selectionTransform } = await import('../apps/web/src/editor/selection-geometry.ts')
const { sceneGeometryCommands } = await import('../apps/web/src/editor/scene-geometry.ts')
const { stillApplicable } = await import('../apps/web/src/editor/commands.ts')
const { createElement } = await import('react')
const { renderToStaticMarkup } = await import('react-dom/server')

const runs = () => [{ text: '한글 e\u0301 👩‍🔬 H', script: 'baseline', weight: 'normal', style: 'normal' }, { text: '2', script: 'subscript', weight: 'normal', style: 'italic' }, { text: '+', script: 'superscript', weight: 'bold', style: 'italic' }]
function source() {
  const result = ringSource()
  result.document.scene.roots.push('s8')
  result.document.scene.objects.push({ kind: 'caption', id: 's8', parent: null, anchor: { x: 100, y: 40 }, alignment: 'left', runs: runs() })
  return result
}

test('Unicode captions preserve code points, run boundaries and the native White_Space policy', () => {
  assert.equal(isDocumentResponse(source()), true)
  const feff = source()
  feff.document.scene.objects.at(-1).runs = [{ text: '\ufeff', script: 'baseline', weight: 'normal', style: 'normal' }]
  assert.equal(isDocumentResponse(feff), true)
  assert.equal(validCaptionRuns([{ text: '\ufeff', script: 'baseline', weight: 'normal', style: 'normal' }]), true)
  assert.equal(validCaptionRuns([{ text: '\u2003', script: 'baseline', weight: 'normal', style: 'normal' }]), false)
  assert.equal(validCaptionRuns([{ text: '한'.repeat(5461), script: 'baseline', weight: 'normal', style: 'normal' }]), true)
  assert.equal(validCaptionRuns([{ text: '한'.repeat(5462), script: 'baseline', weight: 'normal', style: 'normal' }]), false)
  assert.equal(validCaptionRuns(Array.from({ length: 32 }, () => ({ text: 'A', script: 'baseline', weight: 'normal', style: 'normal' }))), true)
  assert.equal(validCaptionRuns(Array.from({ length: 33 }, () => ({ text: 'A', script: 'baseline', weight: 'normal', style: 'normal' }))), false)
})

for (const [name, run] of [
  ['array script', { text: 'H', script: ['baseline'], weight: 'normal', style: 'normal' }],
  ['object script', { text: 'H', script: {}, weight: 'normal', style: 'normal' }],
  ['unknown script', { text: 'H', script: 'auto', weight: 'normal', style: 'normal' }],
  ['missing script', { text: 'H', weight: 'normal', style: 'normal' }],
  ['empty run', { text: '', script: 'baseline', weight: 'normal', style: 'normal' }],
  ['newline', { text: 'a\nb', script: 'baseline', weight: 'normal', style: 'normal' }],
  ['control', { text: 'a\u0085b', script: 'baseline', weight: 'normal', style: 'normal' }],
  ['line separator', { text: 'a\u2028b', script: 'baseline', weight: 'normal', style: 'normal' }],
  ['unpaired UTF-16', { text: '\ud800', script: 'baseline', weight: 'normal', style: 'normal' }],
]) test(`caption response refuses ${name} instead of accepting a malformed whole snapshot`, () => {
  const result = source()
  result.document.scene.objects.at(-1).runs = [run]
  assert.equal(validCaptionRuns([run]), false)
  assert.equal(isDocumentResponse(result), false)
})

test('caption-only moves retain the captured object and stale edits lapse', () => {
  const { document } = source()
  assert.deepEqual(selectionMove(document, new Set(['s8']), null, { x: 5, y: 7 }), [{
    op: 'move_selection', selection: { objects: ['s8'], atoms: [], bonds: [] }, delta: { x: 5, y: 7 },
  }])
  const edit = [{ op: 'update_caption', object: 's8', anchor: { x: 0, y: 0 }, alignment: 'left', runs: runs() }]
  assert.deepEqual(stillApplicable(edit, document), edit)
  document.scene.objects.pop()
  document.scene.roots.pop()
  assert.equal(stillApplicable(edit, document), null)
})

test('caption-containing groups refuse complete arrange/transform actions without shrinking the union', () => {
  const { document } = source()
  document.scene.roots = document.scene.roots.filter((id) => id !== 's8')
  document.scene.objects.at(-1).parent = 's3'
  document.scene.objects.find((object) => object.id === 's3').children.push('s8')
  assert.equal(selectionTransform(document, new Set(['s3', 'a1']), 's1', { type: 'rotate', degrees: 90 }), null)
  assert.equal(sceneGeometryCommands(document, new Set(['s3', 's1']), { kind: 'arrange', mode: 'align_left' }), null)
  assert.deepEqual(selectionMove(document, new Set(['s3', 's8']), null, { x: 3, y: 4 })[0].selection.objects, ['s3', 's8'])
})

test('an empty group does not become movable because it references an outside caption', () => {
  const result = source()
  const { document } = result
  document.scene.roots.push('s9')
  document.scene.objects.push({ kind: 'group', id: 's9', parent: null, children: [] })
  document.scene.references.push({ source: 's9', target: { kind: 'object', id: 's8' } })
  assert.equal(isDocumentResponse(result), true)
  assert.equal(selectionMove(document, new Set(['s9']), null, { x: 3, y: 4 }), null)
})

test('a group containing only a caption still has a movable anchor', () => {
  const result = source()
  const { document } = result
  const caption = document.scene.objects.pop()
  document.scene.roots = document.scene.roots.filter((id) => id !== 's8')
  document.scene.roots.push('s9')
  document.scene.objects.push({ kind: 'group', id: 's9', parent: null, children: ['s8'] }, { ...caption, parent: 's9' })
  assert.equal(isDocumentResponse(result), true)
  assert.deepEqual(selectionMove(document, new Set(['s9']), null, { x: 3, y: 4 }), [{
    op: 'move_selection', selection: { objects: ['s9'], atoms: [], bonds: [] }, delta: { x: 3, y: 4 },
  }])
})

for (const [field, value] of [['weight', 'heavy'], ['weight', 700], ['weight', null], ['style', 'oblique'], ['style', null], ['style', undefined]]) {
  test(`caption response rejects ${field}=${String(value)}`, () => {
    const result = source()
    result.document.scene.objects.at(-1).runs[0][field] = value
    assert.equal(isDocumentResponse(result), false)
  })
}

for (const alignment of ['left', 'center', 'right']) test(`caption response accepts ${alignment}`, () => {
  const result = source()
  result.document.scene.objects.at(-1).alignment = alignment
  assert.equal(isDocumentResponse(result), true)
})
for (const alignment of [undefined, null, 'start', 'middle', 0, ['left']]) test(`caption response rejects alignment ${String(alignment)}`, () => {
  const result = source()
  result.document.scene.objects.at(-1).alignment = alignment
  assert.equal(isDocumentResponse(result), false)
})

for (const font of [undefined, null, 'sans-serif', 'serif', 'monospace']) test(`caption generic font accepts ${font ?? 'inherit'}`, () => {
  const value = source()
  value.document.scene.objects.at(-1).runs[0].font = font
  assert.equal(isDocumentResponse(value), true)
})
for (const font of ['Arial', 'inherit', '', 4, false, [], {}]) test(`caption generic font rejects ${JSON.stringify(font)}`, () => {
  const value = source()
  value.document.scene.objects.at(-1).runs[0].font = font
  assert.equal(isDocumentResponse(value), false)
})

for (const size of [undefined, null, 4, 72, 12.5]) test(`caption size accepts ${String(size)}`, () => {
  const value = source()
  value.document.scene.objects.at(-1).runs[0].size_pt = size
  assert.equal(isDocumentResponse(value), true)
})
for (const size of [3.999, 72.001, NaN, Infinity, -Infinity, '12', '', false, [], {}]) test(`caption size rejects ${String(size)}`, () => {
  const value = source()
  value.document.scene.objects.at(-1).runs[0].size_pt = size
  assert.equal(isDocumentResponse(value), false)
})

for (const [text, expected] of [
  ['', null], ['   ', null], ['4', 4], ['72', 72], ['4.0001', 4.0001], ['71.9999', 71.9999],
  ['12.5', 12.5], ['+4.25', 4.25], ['004.5', 4.5], ['4.', 4], [' 12.5 ', 12.5],
  ['.5e1', 5], ['4e1', 40], ['72e0', 72],
]) test(`caption size input parses decimal ${JSON.stringify(text)}`, () => {
  assert.equal(parseCaptionSize(text), expected)
})
for (const text of ['0x10', '0X10', '0b100', '0B100', '0o10', '0O10', ' 0x10 ',
  '3.9999', '72.0001', '-4', 'NaN', 'Infinity', '1e309', '4e', '.', '12 pt', '4 2', '8/2']) {
  test(`caption size input rejects ${JSON.stringify(text)}`, () => {
    assert.equal(parseCaptionSize(text), undefined)
  })
}

for (const color of [undefined, null, '#000000', '#FFFFFF', '#2A7BCD']) test(`caption color accepts ${String(color)}`, () => {
  const value = source()
  value.document.scene.objects.at(-1).runs[0].color = color
  assert.equal(isDocumentResponse(value), true)
})
for (const color of ['', '#ABCDEF\n', '#ABCDEF\r', 'black', '#abc', '#abcdef', '#12345678', 'rgba(0,0,0,0)', 'var(--foreground)', 'url(javascript:alert(1))', 0, false, [], {}]) test(`caption color rejects ${JSON.stringify(color)}`, () => {
  const value = source()
  value.document.scene.objects.at(-1).runs[0].color = color
  assert.equal(isDocumentResponse(value), false)
})

for (const underline of [undefined, false, true]) test(`caption underline accepts ${String(underline)}`, () => {
  const result = source()
  result.document.scene.objects.at(-1).runs[0].underline = underline
  assert.equal(isDocumentResponse(result), true)
})
for (const underline of [null, 0, 1, 'true', 'false', [], {}]) test(`caption underline rejects ${JSON.stringify(underline)}`, () => {
  const result = source()
  result.document.scene.objects.at(-1).runs[0].underline = underline
  assert.equal(isDocumentResponse(result), false)
})

for (const outline of [undefined, false, true]) test(`caption outline accepts ${String(outline)}`, () => {
  const result = source()
  result.document.scene.objects.at(-1).runs[0].outline = outline
  assert.equal(isDocumentResponse(result), true)
})
for (const outline of [null, 0, 1, 'true', 'false', [], {}]) test(`caption outline rejects ${JSON.stringify(outline)}`, () => {
  const result = source()
  result.document.scene.objects.at(-1).runs[0].outline = outline
  assert.equal(isDocumentResponse(result), false)
})

for (const shadow of [undefined, false, true]) test(`caption shadow accepts ${String(shadow)}`, () => {
  const result = source()
  result.document.scene.objects.at(-1).runs[0].shadow = shadow
  assert.equal(isDocumentResponse(result), true)
})
for (const shadow of [null, 0, 1, 'true', 'false', [], {}]) test(`caption shadow rejects ${JSON.stringify(shadow)}`, () => {
  const result = source()
  result.document.scene.objects.at(-1).runs[0].shadow = shadow
  assert.equal(isDocumentResponse(result), false)
})

// Node cannot load TSX and the alias hook maps `@/` only to `.ts`, so Vite loads the component
// with the web app's own config. The component takes its caption boxes, label metrics and
// readiness from the helper under test. Both describes below share this one server.
describe('structure canvas loaded through the web app Vite config', () => {
  let vite
  let canvas
  before(async () => {
    const { createServer } = await import('vite')
    vite = await createServer({
      root: fileURLToPath(new URL('../apps/web/', import.meta.url)),
      appType: 'custom',
      logLevel: 'silent',
      server: { middlewareMode: true, hmr: false, watch: null },
    })
    canvas = await vite.ssrLoadModule('/src/editor/structure-canvas.tsx')
  })
  after(() => vite?.close())

  describe('a caption measurement follows the drawn content, not the document object', () => {
    const measurementOf = (document) => ({
      document,
      boxes: new Map([['s8', { x: 90, y: 20, width: 60, height: 30 }]]),
      labelMetrics: { runs: new Map(), chunks: new Map() },
      fontsReady: true,
      viewBox: '0 0 300 200',
    })

    test('an adopted document with the same drawn content keeps the caption measurement', () => {
      const { document } = source()
      const measurement = measurementOf(document)
      assert.equal(canvas.captionMeasurementFor(measurement, structuredClone(document)), measurement)
    })

    test('a caption that moved drops the caption measurement', () => {
      const { document } = source()
      const moved = structuredClone(document)
      moved.scene.objects.at(-1).anchor = { x: 101, y: 40 }
      assert.equal(canvas.captionMeasurementFor(measurementOf(document), moved), null)
    })

    test('the same revision number with other caption text drops the caption measurement', () => {
      const { document } = source()
      const other = structuredClone(document)
      other.scene.objects.at(-1).runs[0].text = 'Other'
      assert.equal(other.revision, document.revision)
      assert.equal(canvas.captionMeasurementFor(measurementOf(document), other), null)
    })
  })

  describe('label shadows paint with their run of instances', () => {
    const A = instance('s1')
    const B = instance('s2')
    const IMAGE = { kind: 'image', id: 'img', parent: null, mime_type: 'image/png', data_base64: 'iVBORw0KGgo=', origin: { x: -10, y: -10 }, size_pt: { x: 200, y: 200 }, pixel_width: 1, pixel_height: 1, crop: null }
    const CAPTION = { kind: 'caption', id: 'cap', parent: null, anchor: { x: 100, y: 40 }, alignment: 'left', runs: runs() }
    const GRAPHIC = { kind: 'graphic', id: 'line', parent: null, shape: 'line', points: [{ x: 1, y: 2 }, { x: 31, y: 2 }] }
    const GROUP = { kind: 'group', id: 'grp', parent: null, children: [] }

    function instance(id) {
      return { kind: 'instance', id, parent: null, molecule: 'm1' }
    }

    // Instances s1 and s2 of the scene-cut molecule draw the same atoms, so each shows the shadowed
    // label of the oxygen a2. Carbons alone have no shadowed label; a fragment display is the only
    // label that one instance can draw by itself.
    function shadowDocument(objects, { scene = true, shadow = true, carbonsOnly = false, displays = [] } = {}) {
      const { document } = sceneCutSource()
      document.settings.label_shadow = shadow
      if (carbonsOnly) document.atoms.find((atom) => atom.id === 'a2').element = 'C'
      document.fragment_displays = displays
      if (!scene) {
        document.scene = null
        return document
      }
      document.scene.objects = structuredClone(objects)
      document.scene.roots = objects.map((object) => object.id)
      document.scene.instances = document.scene.instances.filter((placement) => objects.some((object) => object.id === placement.id))
      document.scene.references = []
      return document
    }

    // React's server markup is well formed and escapes quotes and angle brackets in attribute values,
    // so one pattern finds every tag and a depth count finds the canvas's direct children.
    const TAG = /<(\/?)([A-Za-z][\w:-]*)((?:\s+[\w:-]+="[^"]*")*)\s*(\/?)>/g

    // The canvas's direct children in paint order, each as its attributes and markup.
    function topLevelElements(html) {
      const tags = [...html.matchAll(TAG)]
      const svg = tags.findIndex(([, closing, name, attributes]) => closing === '' && name === 'svg' && attributes.includes(' data-structure-canvas=""'))
      assert.notEqual(svg, -1, 'the markup has no structure canvas')
      const elements = []
      let depth = 0
      let open = null
      for (const tag of tags.slice(svg + 1)) {
        const [text, closing, , attributes, selfClosing] = tag
        if (closing === '/') {
          depth -= 1
          if (depth < 0) break
          if (depth === 0) elements.push({ attributes: open.attributes, markup: html.slice(open.start, tag.index + text.length) })
        } else if (selfClosing === '/') {
          if (depth === 0) elements.push({ attributes, markup: text })
        } else {
          if (depth === 0) open = { attributes, start: tag.index }
          depth += 1
        }
      }
      return elements
    }

    // One token per direct child: a shadow group names the ids it covers, an instance names its id,
    // and an image, caption or graphic is named by its kind.
    function tokenOf({ attributes, markup }) {
      const named = new Map([...attributes.matchAll(/([\w:-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]))
      if (named.has('data-chemical-label-shadows')) return `shadow(${named.get('data-chemical-label-shadows')})`
      if (named.has('data-instance')) return `instance(${named.get('data-instance')})`
      // An image and a caption also carry data-scene-object, so their own markers come first.
      if (named.has('data-scene-image')) return 'image'
      if (named.has('data-caption')) return 'caption'
      if (named.has('data-scene-object')) return 'graphic'
      // A drawing without an id has no data-instance; its foreground is the unmarked element holding the labels.
      if (markup.includes('data-labels=')) return 'foreground'
      throw new Error(`unexpected top-level paint element: ${markup.slice(0, 160)}`)
    }

    function paintTokens(document) {
      const html = renderToStaticMarkup(createElement(canvas.StructureCanvas, {
        document, tool: 'select', element: 'C', bondKind: 'single', selection: new Set(), activePlacement: null,
        onSelectionChange() {}, onActivePlacementChange() {}, onCommands() {}, onMark() {},
      }))
      return topLevelElements(html).map(tokenOf)
    }

    test('a shadow group paints above an image that precedes its run', () => {
      assert.deepEqual(paintTokens(shadowDocument([IMAGE, A, B])), ['image', 'shadow(s1 s2)', 'instance(s1)', 'instance(s2)'])
    })

    test('an image after a run covers the whole run', () => {
      assert.deepEqual(paintTokens(shadowDocument([A, B, IMAGE])), ['shadow(s1 s2)', 'instance(s1)', 'instance(s2)', 'image'])
    })

    test('an image between two instances starts a second run', () => {
      assert.deepEqual(paintTokens(shadowDocument([A, IMAGE, B])), ['shadow(s1)', 'instance(s1)', 'image', 'shadow(s2)', 'instance(s2)'])
    })

    test('a group object neither paints nor ends a run', () => {
      assert.deepEqual(paintTokens(shadowDocument([A, GROUP, B])), ['shadow(s1 s2)', 'instance(s1)', 'instance(s2)'])
    })

    test('a caption and a graphic end a run the same way an image does', () => {
      assert.deepEqual(paintTokens(shadowDocument([IMAGE, A, CAPTION, B, GRAPHIC])), [
        'image', 'shadow(s1)', 'instance(s1)', 'caption', 'shadow(s2)', 'instance(s2)', 'graphic',
      ])
    })

    test('a drawing without a scene paints one shadow group before its foreground', () => {
      // Without a scene the drawing has no instance id, so the group names no ids.
      assert.deepEqual(paintTokens(shadowDocument([], { scene: false })), ['shadow()', 'foreground'])
    })

    test('no shadow group paints when label_shadow is off', () => {
      assert.deepEqual(paintTokens(shadowDocument([IMAGE, A], { shadow: false })), ['image', 'instance(s1)'])
    })

    test('a group lists every drawing of its run, not only those with shadowed labels', () => {
      // A has only carbons, so none of its labels is shadowed; only B's fragment label is. The group
      // still covers the whole run [A, B], not just the drawings with shadows, and paints before A.
      const displays = [{ instance: 's2', anchor: 'a1', members: ['a1', 'a2'], text: 'CH2CH3' }]
      assert.deepEqual(paintTokens(shadowDocument([A, B], { carbonsOnly: true, displays })), ['shadow(s1 s2)', 'instance(s1)', 'instance(s2)'])
    })
  })
})
