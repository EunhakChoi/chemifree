// Client check for the geometry editing helpers (P37 S2b): the add and update builders behind the Geometry card and the geometry
// form, value parsing and limits, press-time rules, the text of a geometry_inspect reply, the canvas mark helpers, and the scene,
// selection and restart rules that treat geometry objects. Expected values are written out here, not computed by the code under
// test. The checks read no clock, random source or network.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { DEFAULT_GEOMETRY_VALUE_TEXT, GEOMETRY_KIND_LABELS, GEOMETRY_VALUE_MESSAGES, geometryAddCommands, geometryAddPress, geometryAddReason, geometryAddVisible, geometryBasisPlan, parseGeometryValue } = await import('../apps/web/src/editor/geometry-creation.ts')
const { geometryEditCommands, geometryUpdateCommand } = await import('../apps/web/src/editor/geometry-edit.ts')
const { geometryBasisText, geometryInspectionView, geometryRowText, geometrySpaceText, geometryStateLabel } = await import('../apps/web/src/editor/geometry-display.ts')
const { geometryHitWidth, geometryMarkPoints, geometryMarksTouchBox } = await import('../apps/web/src/editor/geometry-marks.ts')
const { marqueeSelection } = await import('../apps/web/src/editor/selection-geometry.ts')
const { sceneGeometry, sceneGeometryCommands } = await import('../apps/web/src/editor/scene-geometry.ts')
const { soleSelectedObject } = await import('../apps/web/src/editor/sole-selection.ts')
const { GEOMETRY_MODEL, readGeometryInspectionItems } = await import('../apps/web/src/lib/document-contract/geometry-inspection.ts')
const { GEOMETRY_STATES } = await import('../apps/web/src/lib/document-contract/render-scene.ts')
const { RESTART_REFUSED_OPS } = await import('../apps/web/src/hooks/restart-refused-ops.ts')
const { sceneCutSource } = await import('./lib/scene-cut-fixture.mjs')

const DOCUMENT_GENERATION = 7
const BOX = { left: 0, top: 0, right: 10, bottom: 10 }
const MARQUEE_START = { x: 500, y: 500 }
const MARQUEE_END = { x: 600, y: 600 }
const CROSSING_LAYOUTS = new Map([
  ['s10', { marks: [{ shape: 'line', x1: 550, y1: 450, x2: 550, y2: 650 }] }],
  ['s12', { marks: [{ shape: 'line', x1: 0, y1: 0, x2: 10, y2: 0 }] }],
])

/** The basis entry of atom `atom` in placement s1, as the add builders write it. */
function inS1(atom) {
  return { instance: 's1', atom }
}

/** The atom ids a`first` to a`last`, in order. */
function atomIds(first, last) {
  return Array.from({ length: last - first + 1 }, (_, index) => `a${first + index}`)
}

/** Fixture atom a`index`: a carbon in placement s1 at x = 40 * (index - 1) on the y = 0 line. */
function atomAt(index) {
  return {
    id: `a${index}`, element: 'C', kind: 'element', query: null, charge: 0, isotope: null, hydrogens: { mode: 'inferred' },
    radical: 'none', attachment_points: [], position: { x: 40 * (index - 1), y: 0 },
  }
}

/** The geometry objects of the drawing, fresh on each call: a centroid, two point_at kinds, a line, a plane and a normal. */
function geometryObjects() {
  return [
    { kind: 'geometry', id: 's10', parent: null, geometry: 'centroid', basis: [inS1('a1'), inS1('a2')], value: null, color: null },
    { kind: 'geometry', id: 's11', parent: null, geometry: 'point_at_distance', basis: [inS1('a1'), inS1('a2')], value: 1.523, color: null },
    { kind: 'geometry', id: 's12', parent: null, geometry: 'point_at_fraction', basis: [inS1('a1'), inS1('a2')], value: 0.5, color: null },
    { kind: 'geometry', id: 's13', parent: null, geometry: 'line', basis: [inS1('a1'), inS1('a2')], value: null, color: null },
    { kind: 'geometry', id: 's14', parent: null, geometry: 'plane', basis: [inS1('a1'), inS1('a2'), inS1('a3')], value: null, color: null },
    { kind: 'geometry', id: 's15', parent: null, geometry: 'normal', basis: [inS1('a1'), { object: 's14' }], value: null, color: null },
  ]
}

/**
 * The drawing of these checks, fresh on each call at revision 3: atoms a1 to a66 (a1 with stored 3D coordinates), bond b1,
 * placement s1 of all 66 atoms and placement s2 of a1 and a2 only, the scene-cut groups and graphics, the geometry objects,
 * and the graphics s20 (a line) and s21 (a rectangle) that lie away from the marquee box.
 */
function drawing() {
  const base = sceneCutSource().document
  const atoms = Array.from({ length: 66 }, (_, index) => atomAt(index + 1))
  atoms[0].xyz = { x: 0, y: 0, z: 0 }
  const s1 = { id: 's1', page: 'p1', molecule: 'm1', positions: atoms.map((atom) => ({ atom: atom.id, x: atom.position.x, y: 0 })) }
  const s2 = { id: 's2', page: 'p1', molecule: 'm1', positions: [{ atom: 'a1', x: 100, y: 0 }, { atom: 'a2', x: 140, y: 0 }] }
  const graphics = [
    { kind: 'graphic', id: 's20', parent: null, shape: 'line', points: [{ x: 200, y: 200 }, { x: 260, y: 200 }] },
    { kind: 'graphic', id: 's21', parent: null, shape: 'rectangle', points: [{ x: 200, y: 260 }, { x: 260, y: 300 }] },
  ]
  return {
    ...base,
    atoms,
    scene: {
      ...base.scene,
      instances: [s1, s2],
      roots: ['s1', 's2', 's3', 's10', 's11', 's12', 's13', 's14', 's15', 's20', 's21'],
      objects: [...base.scene.objects, ...geometryObjects(), ...graphics],
    },
  }
}

/** A fresh drawing with `edit` applied to it first. */
function editedDrawing(edit) {
  const document = drawing()
  edit(document)
  return document
}

/** The geometry object `id` of a drawing, as the drawing holds it. */
function geometryOf(document, id) {
  return document.scene.objects.find((object) => object.id === id)
}

/** One press of the geometry form against `document`: the object as shown, with the typed value and colour. */
function updatePress(document, id, value, color) {
  return { documentId: document.id, revision: document.revision, object: geometryOf(document, id), value, color }
}

// Add: enabling by kind, basis order, value text and the add_geometry shape (A1, A2, A5, C6, C12).

/** The value each kind takes from the add card: a distance, a fraction, or none. */
const VALUE_OF_KIND = { centroid: null, point_at_distance: 1.523, point_at_fraction: 0.5, line: null, plane: null, normal: null }

/** Enabling rows: a label, the kind, the selected ids in selection order, the active placement, and the plan that selection gives. */
const ENABLING_ROWS = [
  ['one atom is too few for a centroid', 'centroid', ['a1'], 's1', { reason: 'Needs 2 to 64 points.' }],
  ['two atoms make a centroid', 'centroid', ['a1', 'a2'], 's1', { basis: [inS1('a1'), inS1('a2')] }],
  ['64 atoms make a centroid', 'centroid', atomIds(1, 64), 's1', { basis: atomIds(1, 64).map((atom) => inS1(atom)) }],
  ['65 atoms are too many for a centroid', 'centroid', atomIds(1, 65), 's1', { reason: 'Needs 2 to 64 points.' }],
  ['two atoms make a line', 'line', ['a1', 'a2'], 's1', { basis: [inS1('a1'), inS1('a2')] }],
  ['two atoms are too few for a plane', 'plane', ['a1', 'a2'], 's1', { reason: 'Needs 3 to 64 points.' }],
  ['three atoms make a plane', 'plane', ['a1', 'a2', 'a3'], 's1', { basis: [inS1('a1'), inS1('a2'), inS1('a3')] }],
  ['two atoms make a point at distance', 'point_at_distance', ['a1', 'a2'], 's1', { basis: [inS1('a1'), inS1('a2')] }],
  ['three atoms are too many for a point at fraction', 'point_at_fraction', ['a1', 'a2', 'a3'], 's1', { reason: 'Needs exactly 2 points.' }],
  ['a plane and a point make a normal, point first', 'normal', ['s14', 'a3'], 's1', { basis: [inS1('a3'), { object: 's14' }] }],
  ['two atoms are not a normal', 'normal', ['a1', 'a2'], 's1', { reason: 'Needs one point and one plane.' }],
  ['geometry objects and an atom make a centroid', 'centroid', ['s10', 's11', 'a3'], 's1', { basis: [{ object: 's10' }, { object: 's11' }, inS1('a3')] }],
  ['a line is no basis', 'centroid', ['s13', 'a1'], 's1', { reason: 'Lines and normals cannot be bases.' }],
  ['a normal is no basis', 'centroid', ['s15', 'a1'], 's1', { reason: 'Lines and normals cannot be bases.' }],
  ['a plane is only a basis of a normal', 'centroid', ['s14', 'a1', 'a2'], 's1', { reason: 'A plane can only be a basis of a normal.' }],
  ['a bond is not a basis', 'centroid', ['a1', 'b1'], 's1', { reason: 'Select only atoms and geometry objects.' }],
  ['a graphic is not a basis', 'centroid', ['a1', 's20'], 's1', { reason: 'Select only atoms and geometry objects.' }],
  ['an empty selection', 'centroid', [], 's1', { reason: 'Select atoms or geometry objects.' }],
  ['atoms without a placement', 'centroid', ['a1', 'a2'], null, { reason: 'Choose a placement for the selected atoms.' }],
  ['an atom outside the placement', 'centroid', ['a1', 'a3'], 's2', { reason: 'Atom a3 is not in the active placement.' }],
]

for (const [label, kind, ids, instance, plan] of ENABLING_ROWS) {
  test(`geometry add: enabling per kind: ${label}`, () => {
    const document = drawing()
    assert.deepStrictEqual(geometryBasisPlan(document, ids, instance, kind), plan)
    assert.equal(geometryAddReason(document, ids, instance, kind, VALUE_OF_KIND[kind]), plan.reason ?? null)
  })
}

test('geometry add: basis follows the selection order', () => {
  assert.deepStrictEqual(geometryBasisPlan(drawing(), ['a3', 'a1', 'a2'], 's1', 'centroid'), { basis: [inS1('a3'), inS1('a1'), inS1('a2')] })
})

/** Value text rows: the kind, the text typed, and the value it parses to (null when it is refused). */
const VALUE_ROWS = [
  ['point_at_distance', '1.523', 1.523],
  ['point_at_distance', ' 2 ', 2],
  ['point_at_distance', '-10000', -10000],
  ['point_at_distance', '10000', 10000],
  ['point_at_distance', '1e4', 10000],
  ['point_at_distance', '10000.01', null],
  ['point_at_distance', '', null],
  ['point_at_distance', ' ', null],
  ['point_at_distance', 'abc', null],
  ['point_at_distance', 'NaN', null],
  ['point_at_distance', 'Infinity', null],
  ['point_at_distance', '1,5', null],
  ['point_at_distance', '0x10', null],
  ['point_at_fraction', '0', 0],
  ['point_at_fraction', '100', 100],
  ['point_at_fraction', '-100', -100],
  ['point_at_fraction', '100.5', null],
  ['point_at_fraction', '', null],
]

for (const [kind, text, value] of VALUE_ROWS) {
  test(`geometry add: value text: ${kind} ${JSON.stringify(text)} parses to ${value}`, () => {
    assert.equal(parseGeometryValue(kind, text), value)
  })
}

test('geometry add: value defaults parse inside the limits', () => {
  assert.equal(parseGeometryValue('point_at_distance', DEFAULT_GEOMETRY_VALUE_TEXT.point_at_distance), 1.523)
  assert.equal(parseGeometryValue('point_at_fraction', DEFAULT_GEOMETRY_VALUE_TEXT.point_at_fraction), 0.5)
})

test('geometry add: value messages name the limits', () => {
  assert.deepStrictEqual(GEOMETRY_VALUE_MESSAGES, {
    point_at_distance: 'Enter a distance from -10000 to 10000 angstrom.',
    point_at_fraction: 'Enter a fraction from -100 to 100.',
  })
  assert.equal(geometryAddReason(drawing(), ['a1', 'a2'], 's1', 'point_at_fraction', null), 'Enter a fraction from -100 to 100.')
})

test('geometry add: centroid command has the contract shape with no value key', () => {
  const document = drawing()
  const commands = geometryAddCommands(document, geometryAddPress(document, ['a1', 'a2', 'a3'], 's1', 'centroid', null))
  assert.deepStrictEqual(commands, [{ op: 'add_geometry', geometry: 'centroid', basis: [inS1('a1'), inS1('a2'), inS1('a3')] }])
  assert.deepStrictEqual(Object.keys(commands[0]), ['op', 'geometry', 'basis'])
})

/** The point_at kinds and the value each press sends with. */
const POINT_AT_COMMAND_ROWS = [['point_at_distance', 1.523], ['point_at_fraction', 0.5]]

for (const [kind, value] of POINT_AT_COMMAND_ROWS) {
  test(`geometry add: point_at commands carry the value: ${kind}`, () => {
    const document = drawing()
    const commands = geometryAddCommands(document, geometryAddPress(document, ['a1', 'a2'], 's1', kind, value))
    assert.deepStrictEqual(commands, [{ op: 'add_geometry', geometry: kind, basis: [inS1('a1'), inS1('a2')], value }])
    assert.deepStrictEqual(Object.keys(commands[0]), ['op', 'geometry', 'basis', 'value'])
  })
}

test('geometry add: a press is refused for a value on a centroid, no value on a point_at, and a reason', () => {
  const document = drawing()
  assert.equal(geometryAddPress(document, ['a1', 'a2'], 's1', 'centroid', 2), null)
  assert.equal(geometryAddPress(document, ['a1', 'a2'], 's1', 'point_at_distance', null), null)
  assert.equal(geometryAddPress(document, ['a1'], 's1', 'centroid', null), null)
})

/** Presses that the drawing has moved past: a label, the selection pressed, and the drawing now on screen. */
const MOVED_ON_ADD_ROWS = [
  ['a later revision', ['a1', 'a2', 'a3'], () => ({ ...drawing(), revision: 4 })],
  ['another drawing', ['a1', 'a2', 'a3'], () => ({ ...drawing(), id: 'other' })],
  ['a2 removed from the atoms and from placement s1', ['a1', 'a2', 'a3'], () => editedDrawing((document) => {
    document.atoms = document.atoms.filter((atom) => atom.id !== 'a2')
    const s1 = document.scene.instances.find((instance) => instance.id === 's1')
    s1.positions = s1.positions.filter((position) => position.atom !== 'a2')
  })],
  ['s10 removed from the scene', ['s10', 'a3'], () => editedDrawing((document) => {
    document.scene.objects = document.scene.objects.filter((object) => object.id !== 's10')
  })],
]

for (const [label, ids, latest] of MOVED_ON_ADD_ROWS) {
  test(`geometry add: a press sends nothing after ${label}`, () => {
    const press = geometryAddPress(drawing(), ids, 's1', 'centroid', null)
    assert.notEqual(press, null, 'the press is planned from the drawing on screen')
    assert.equal(geometryAddCommands(latest(), press), null)
  })
}

test('geometry add: an unchanged drawing sends the press as one add_geometry', () => {
  const press = geometryAddPress(drawing(), ['a1', 'a2', 'a3'], 's1', 'centroid', null)
  assert.deepStrictEqual(geometryAddCommands(drawing(), press), [{ op: 'add_geometry', geometry: 'centroid', basis: [inS1('a1'), inS1('a2'), inS1('a3')] }])
})

// Update: changed keys only, invalid input, press-time rules and restart refusal (A6, C8, G9).

/** Changed-key rows on the drawing: a label, the object, the value and colour typed, and the one command expected. */
const CHANGED_ROWS = [
  ['a new distance only', 's11', 2, null, { op: 'update_geometry', object: 's11', value: 2 }],
  ['a new colour only', 's11', 1.523, '#FF0000', { op: 'update_geometry', object: 's11', color: '#FF0000' }],
  ['a new distance and colour', 's11', 2, '#FF0000', { op: 'update_geometry', object: 's11', value: 2, color: '#FF0000' }],
  ['a new fraction only', 's12', 0.25, null, { op: 'update_geometry', object: 's12', value: 0.25 }],
]

for (const [label, id, value, color, command] of CHANGED_ROWS) {
  test(`geometry update: only the changed keys: ${label}`, () => {
    assert.deepStrictEqual(geometryUpdateCommand(geometryOf(drawing(), id), value, color), command)
  })
}

test('geometry update: only the changed keys: a cleared colour is sent as null', () => {
  const document = editedDrawing((edited) => {
    geometryOf(edited, 's10').color = '#00FF00'
  })
  assert.deepStrictEqual(geometryUpdateCommand(geometryOf(document, 's10'), null, null), { op: 'update_geometry', object: 's10', color: null })
})

/** Rows that send nothing: unchanged, an invalid colour, a value out of range or missing, or a value on a kind that takes none. */
const REFUSED_UPDATE_ROWS = [
  ['an unchanged distance and colour', 's11', 1.523, null],
  ['a lowercase colour', 's11', 1.523, '#ff0000'],
  ['an empty colour', 's11', 1.523, ''],
  ['a distance beyond the limit', 's11', 10001, null],
  ['no distance', 's11', null, null],
  ['a distance on a centroid', 's10', 5, null],
]

for (const [label, id, value, color] of REFUSED_UPDATE_ROWS) {
  test(`geometry update: invalid or unchanged input sends nothing: ${label}`, () => {
    assert.equal(geometryUpdateCommand(geometryOf(drawing(), id), value, color), null)
  })
}

/** Presses on s11 that the drawing has moved past: a label and the drawing now on screen. */
const MOVED_ON_UPDATE_ROWS = [
  ['a later revision', () => ({ ...drawing(), revision: 4 })],
  ['another drawing', () => ({ ...drawing(), id: 'other' })],
  ['s11 removed from the scene', () => editedDrawing((document) => {
    document.scene.objects = document.scene.objects.filter((object) => object.id !== 's11')
  })],
  ['s11 changed to another distance', () => editedDrawing((document) => {
    geometryOf(document, 's11').value = 2
  })],
]

for (const [label, latest] of MOVED_ON_UPDATE_ROWS) {
  test(`geometry update: a press sends nothing once the drawing or object moved on: ${label}`, () => {
    assert.equal(geometryEditCommands(latest(), updatePress(drawing(), 's11', 2, null)), null)
  })
}

test('geometry update: an unchanged drawing sends the press as one update_geometry', () => {
  assert.deepStrictEqual(geometryEditCommands(drawing(), updatePress(drawing(), 's11', 2, null)), [{ op: 'update_geometry', object: 's11', value: 2 }])
})

test('restart: update_geometry is refused after a restart', () => {
  assert.equal(RESTART_REFUSED_OPS.has('update_geometry'), true)
})

test('restart: add_geometry is not refused after a restart', () => {
  assert.equal(RESTART_REFUSED_OPS.has('add_geometry'), false)
})

// Inspection reply: the reader, the acceptance rule of the view, and the text of the rows (C11, N3, A7, A8).

/** The reply items of a geometry_inspect for s10, s13, s14 and s15, in reply order; the s10 item carries a field the reader ignores. */
function wellFormedItems() {
  return [
    { id: 's10', geometry: 'centroid', d2: { state: 'ok', value: { x: 120, y: 100 } }, d3: { state: 'ok', value: { x: 0.75, y: 0, z: -0.0001 } }, note: 'an unknown field' },
    { id: 's13', geometry: 'line', d2: { state: 'ok', value: { origin: { x: 1, y: 2 }, direction: { x: 0, y: 1 } } }, d3: { state: 'ok', value: { origin: { x: 1, y: 2, z: 3 }, direction: { x: 0, y: 0, z: 1 } } } },
    { id: 's14', geometry: 'plane', d2: { state: 'not_applicable' }, d3: { state: 'ok', value: { origin: { x: 0.5, y: 0.5, z: 0 }, normal: { x: 0, y: 0, z: 1 } } } },
    { id: 's15', geometry: 'normal', d2: { state: 'not_applicable' }, d3: { state: 'needs_3d' } },
  ]
}

/** The accepted item of s10: a centroid at (120, 100) pt in 2D and at (0.75, 0, -0.0001) angstrom in 3D. */
function s10Item() {
  return { id: 's10', geometry: 'centroid', d2: { state: 'ok', value: { x: 120, y: 100 } }, d3: { state: 'ok', value: { x: 0.75, y: 0, z: -0.0001 } } }
}

/** The items that `wellFormedItems` reads to: the unknown field is gone, and a value the reply leaves out is null. */
function readItems() {
  return [
    s10Item(),
    { id: 's13', geometry: 'line', d2: { state: 'ok', value: { origin: { x: 1, y: 2 }, direction: { x: 0, y: 1 } } }, d3: { state: 'ok', value: { origin: { x: 1, y: 2, z: 3 }, direction: { x: 0, y: 0, z: 1 } } } },
    { id: 's14', geometry: 'plane', d2: { state: 'not_applicable', value: null }, d3: { state: 'ok', value: { origin: { x: 0.5, y: 0.5, z: 0 }, normal: { x: 0, y: 0, z: 1 } } } },
    { id: 's15', geometry: 'normal', d2: { state: 'not_applicable', value: null }, d3: { state: 'needs_3d', value: null } },
  ]
}

/** Fresh reply items with `edit` applied to them first. */
function editedItems(edit) {
  const items = wellFormedItems()
  edit(items)
  return items
}

/** Replies the reader must refuse whole: a label and the objects argument it receives. */
const REFUSALS = [
  ['objects that are not a list', () => ({ length: 0 })],
  ['an item that is not a record', () => editedItems((items) => { items[0] = 's10' })],
  ['an id that is not a string', () => editedItems((items) => { items[0].id = 7 })],
  ['a repeated id', () => editedItems((items) => { items.push(structuredClone(items[0])) })],
  ['an id the snapshot does not hold', () => editedItems((items) => { items[0].id = 's99' })],
  ['the id of a graphic', () => editedItems((items) => { items[0].id = 's20' })],
  ['a kind other than the object kind', () => editedItems((items) => { items[0].geometry = 'plane' })],
  ['an unknown kind', () => editedItems((items) => { items[0].geometry = 'sphere' })],
  ['an unknown state', () => editedItems((items) => { items[0].d2.state = 'odd' })],
  ['an ok state without a value', () => editedItems((items) => { delete items[0].d2.value })],
  ['a value on a needs_3d state', () => editedItems((items) => { items[3].d3.value = { x: 1, y: 2, z: 3 } })],
  ['a z on a 2D point', () => editedItems((items) => { items[0].d2.value.z = 0 })],
  ['a 3D point without z', () => editedItems((items) => { delete items[0].d3.value.z })],
  ['a non-finite coordinate', () => editedItems((items) => { items[0].d2.value.x = Number.POSITIVE_INFINITY })],
  ['a coordinate that is text', () => editedItems((items) => { items[0].d2.value.x = '1' })],
  ['a line value shaped as a plane', () => editedItems((items) => { items[1].d2.value = { origin: { x: 1, y: 2 }, normal: { x: 0, y: 1 } } })],
  ['a plane whose 2D state is ok with a point value', () => editedItems((items) => { items[2].d2 = { state: 'ok', value: { x: 1, y: 2 } } })],
  ['a plane whose 2D state is ok with a 2D plane value', () => editedItems((items) => { items[2].d2 = { state: 'ok', value: { origin: { x: 0, y: 0 }, normal: { x: 0, y: 1 } } } })],
  ['a normal whose 2D state is ok with a 2D ray value', () => editedItems((items) => { items[3].d2 = { state: 'ok', value: { origin: { x: 0, y: 0 }, direction: { x: 0, y: 1 } } } })],
]

test('geometry inspection reader names the chemifree-geometry-1 model', () => {
  assert.equal(GEOMETRY_MODEL, 'chemifree-geometry-1')
})

test('geometry inspection reader keeps the well-formed items in reply order with known keys', () => {
  assert.deepStrictEqual(readGeometryInspectionItems(wellFormedItems(), drawing()), readItems())
})

for (const [label, build] of REFUSALS) {
  test(`geometry inspection reader refuses ${label}`, () => {
    assert.equal(readGeometryInspectionItems(build(), drawing()), null)
  })
}

/** An accepted reply for object s10 at DOCUMENT_GENERATION, whose snapshot is `snapshot`. */
function okOutcome(snapshot) {
  return { kind: 'ok', generation: DOCUMENT_GENERATION, objectId: 's10', inspection: { model: GEOMETRY_MODEL, snapshot, objects: [s10Item()] } }
}

/** A failed reply for object s10 at DOCUMENT_GENERATION, about the drawing at `revision`. */
function failedOutcome(revision) {
  return { kind: 'failed', generation: DOCUMENT_GENERATION, objectId: 's10', documentId: 'drawing', revision, message: 'The service stopped.' }
}

test('geometry inspection view: shows the reply for its object, service process and drawing', () => {
  assert.deepStrictEqual(geometryInspectionView(drawing(), 's10', DOCUMENT_GENERATION, okOutcome(drawing())), { kind: 'ready', item: s10Item() })
})

test('geometry inspection view: checks while the reply is from another service process', () => {
  assert.deepStrictEqual(geometryInspectionView(drawing(), 's10', DOCUMENT_GENERATION + 1, okOutcome(drawing())), { kind: 'checking' })
})

test('geometry inspection view: checks while the reply is for another object', () => {
  assert.deepStrictEqual(geometryInspectionView(drawing(), 's11', DOCUMENT_GENERATION, okOutcome(drawing())), { kind: 'checking' })
})

test('geometry inspection view: checks when the reply snapshot is another revision', () => {
  assert.deepStrictEqual(geometryInspectionView(drawing(), 's10', DOCUMENT_GENERATION, okOutcome({ ...drawing(), revision: 4 })), { kind: 'checking' })
})

test('geometry inspection view: checks when the reply snapshot has the same revision but a changed atom position', () => {
  const changed = editedDrawing((document) => {
    document.atoms[0].xyz.x = 0.5
  })
  assert.deepStrictEqual(geometryInspectionView(drawing(), 's10', DOCUMENT_GENERATION, okOutcome(changed)), { kind: 'checking' })
})

test('geometry inspection view: shows a failure of this drawing', () => {
  assert.deepStrictEqual(geometryInspectionView(drawing(), 's10', DOCUMENT_GENERATION, failedOutcome(3)), { kind: 'failed', message: 'The service stopped.' })
})

test('geometry inspection view: checks after a failure of an older drawing', () => {
  assert.deepStrictEqual(geometryInspectionView(drawing(), 's10', DOCUMENT_GENERATION, failedOutcome(2)), { kind: 'checking' })
})

test('geometry inspection view: checks with no reply', () => {
  assert.deepStrictEqual(geometryInspectionView(drawing(), 's10', DOCUMENT_GENERATION, null), { kind: 'checking' })
})

/** Each state code with its readable label. */
const STATE_LABELS = [
  ['ok', 'OK'],
  ['coincident_points', 'Coincident points'],
  ['collinear_points', 'Collinear points'],
  ['needs_3d', 'Needs 3D coordinates'],
  ['mixed_instances', 'Bases in different placements'],
  ['not_applicable', 'Not applicable'],
  ['basis_degenerate', 'Degenerate basis'],
]

for (const [state, label] of STATE_LABELS) {
  test(`geometry states: every code has a readable label: ${state}`, () => {
    assert.equal(geometryStateLabel(state), label)
  })
}

test('geometry states: the reply codes are the seven written codes', () => {
  const codes = ['ok', 'coincident_points', 'collinear_points', 'needs_3d', 'mixed_instances', 'not_applicable', 'basis_degenerate']
  assert.deepStrictEqual(GEOMETRY_STATES, codes)
  assert.deepStrictEqual(STATE_LABELS.map(([state]) => state), codes)
})

/** Space rows: a label, the space as the reply gives it, the unit, and the text shown. */
const SPACE_TEXT_ROWS = [
  ['an ok point in pt', { state: 'ok', value: { x: 120, y: 100 } }, 'pt', 'OK: (120.00, 100.00) pt'],
  ['an ok 3D point with a negative zero', { state: 'ok', value: { x: 0.75, y: 0, z: -0.0001 } }, 'angstrom', 'OK: (0.75, 0.00, 0.00) angstrom'],
  ['an ok line', { state: 'ok', value: { origin: { x: 1, y: 2, z: 3 }, direction: { x: 0, y: 0, z: 1 } } }, 'angstrom', 'OK: origin (1.00, 2.00, 3.00) angstrom, direction (0.00, 0.00, 1.00)'],
  ['an ok plane', { state: 'ok', value: { origin: { x: 0.5, y: 0.5, z: 0 }, normal: { x: 0, y: 0, z: 1 } } }, 'angstrom', 'OK: origin (0.50, 0.50, 0.00) angstrom, normal (0.00, 0.00, 1.00)'],
  ['needs 3D with a value the state does not show', { state: 'needs_3d', value: { x: 1, y: 2 } }, 'angstrom', 'Needs 3D coordinates'],
  ['not applicable', { state: 'not_applicable', value: null }, 'pt', 'Not applicable'],
]

for (const [label, space, unit, text] of SPACE_TEXT_ROWS) {
  test(`geometry values: text only in state ok: ${label}`, () => {
    assert.equal(geometrySpaceText(space, unit), text)
  })
}

/** Row rows: what the inspector shows for each view, by space. */
const ROW_TEXT_ROWS = [
  ['checking', { kind: 'checking' }, 'd2', 'Checking...'],
  ['a failure', { kind: 'failed', message: 'The service stopped.' }, 'd3', 'Unavailable'],
  ['the 2D row of the accepted item', { kind: 'ready', item: s10Item() }, 'd2', 'OK: (120.00, 100.00) pt'],
  ['the 3D row of the accepted item', { kind: 'ready', item: s10Item() }, 'd3', 'OK: (0.75, 0.00, 0.00) angstrom'],
]

for (const [label, view, space, text] of ROW_TEXT_ROWS) {
  test(`geometry values: a row shows checking, unavailable or the state with its unit: ${label}`, () => {
    assert.equal(geometryRowText(view, space), text)
  })
}

test('geometry text: a basis lists atoms with their placement and objects by id', () => {
  assert.equal(geometryBasisText([{ instance: 's1', atom: 'a2' }, { object: 's14' }]), 'a2 in s1, s14')
})

test('geometry text: kinds have their inspector names', () => {
  assert.deepStrictEqual(GEOMETRY_KIND_LABELS, {
    centroid: 'Centroid',
    point_at_distance: 'Point at distance',
    point_at_fraction: 'Point at fraction',
    line: 'Line',
    plane: 'Plane',
    normal: 'Normal',
  })
})

// Canvas marks and marquee (D3): the fit points, the hit width, the box contact, and the marquee that includes geometry by its marks.

test('geometry marks: fit points are every line end and outline vertex', () => {
  assert.deepStrictEqual(geometryMarkPoints([
    { shape: 'line', x1: 0, y1: 0, x2: 10, y2: 0 },
    { shape: 'polygon', points: [{ x: 1, y: 1 }, { x: 2, y: 1 }, { x: 2, y: 2 }] },
  ]), [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 1, y: 1 }, { x: 2, y: 1 }, { x: 2, y: 2 }])
})

test('geometry marks: hit width is 5 CSS px on each side and never thinner than the ink', () => {
  assert.equal(geometryHitWidth(0.5), 5)
  assert.equal(geometryHitWidth(0.01), 0.8)
})

/** Box contact rows: a label, the marks, and whether a stroke meets the box (edges inclusive, interiors not marks). */
const TOUCH_ROWS = [
  ['a line crossing the box', [{ shape: 'line', x1: -5, y1: 5, x2: 15, y2: 5 }], true],
  ['a line outside the box', [{ shape: 'line', x1: 20, y1: 20, x2: 30, y2: 30 }], false],
  ['a line on the right edge', [{ shape: 'line', x1: 10, y1: -5, x2: 10, y2: 15 }], true],
  ['an outline with an edge crossing the box', [{ shape: 'polygon', points: [{ x: -5, y: 5 }, { x: 15, y: 5 }, { x: 15, y: -5 }] }], true],
  ['an outline enclosing the box without touching it', [{ shape: 'polygon', points: [{ x: -50, y: -50 }, { x: 50, y: -50 }, { x: 50, y: 50 }, { x: -50, y: 50 }] }], false],
]

for (const [label, marks, touches] of TOUCH_ROWS) {
  test(`geometry marks: a mark touches the box when a stroke meets it: ${label}`, () => {
    assert.equal(geometryMarksTouchBox(marks, BOX), touches)
  })
}

test('marquee: a geometry object joins when one of its marks touches the box', () => {
  assert.deepStrictEqual(marqueeSelection(drawing(), 's1', MARQUEE_START, MARQUEE_END, new Set(), false, true, CROSSING_LAYOUTS), new Set(['s10']))
})

test('marquee: a geometry object does not join without its painted marks', () => {
  assert.deepStrictEqual(marqueeSelection(drawing(), 's1', MARQUEE_START, MARQUEE_END, new Set(), false, true), new Set())
})

test('marquee: a pressed geometry object stays selected under an additive marquee', () => {
  assert.deepStrictEqual(marqueeSelection(drawing(), 's1', MARQUEE_START, MARQUEE_END, new Set(['s20']), true, true, CROSSING_LAYOUTS), new Set(['s20', 's10']))
})

// Scene and selection: geometry roots are skipped by arrangement, the sole selection and the card visibility (A6, A11, A12).

test('arrangement: a geometry root is skipped and is no empty unit', () => {
  assert.deepStrictEqual(sceneGeometry(drawing(), new Set(['s20', 's21', 's10'])), {
    objects: ['s20', 's21'],
    bounds: { left: 200, top: 200, right: 260, bottom: 300 },
    hasGraphTargets: false,
    hasEmptyUnits: false,
    hasMissingTargets: false,
    hasCaptions: false,
  })
})

test('arrangement: align arranges the two graphics beside a geometry root', () => {
  assert.deepStrictEqual(
    sceneGeometryCommands(drawing(), new Set(['s20', 's21', 's10']), { kind: 'arrange', mode: 'align_left' }),
    [{ op: 'arrange_objects', objects: ['s20', 's21'], mode: 'align_left' }],
  )
})

test('arrangement: a geometry root does not count toward the three units distribute needs', () => {
  assert.equal(sceneGeometryCommands(drawing(), new Set(['s20', 's21', 's10']), { kind: 'arrange', mode: 'distribute_horizontal' }), null)
})

test('arrangement: a geometry root does not count toward the two units align needs', () => {
  assert.equal(sceneGeometryCommands(drawing(), new Set(['s20', 's10']), { kind: 'arrange', mode: 'align_left' }), null)
})

test('arrangement: a geometry object alone has no bounds to arrange', () => {
  const document = drawing()
  assert.equal(sceneGeometry(document, new Set(['s10'])).bounds, null)
  assert.equal(sceneGeometryCommands(document, new Set(['s10']), { kind: 'arrange', mode: 'align_left' }), null)
})

test('sole selection: one geometry object is returned as the drawing holds it', () => {
  const document = drawing()
  assert.strictEqual(soleSelectedObject(document, new Set(['s10']), 'geometry'), geometryOf(document, 's10'))
})

/** Selections that are not one geometry object: a label and the selection. */
const NOT_SOLE_ROWS = [
  ['a geometry object with an atom', new Set(['s10', 'a1'])],
  ['two geometry objects', new Set(['s10', 's11'])],
  ['nothing', new Set()],
  ['a graphic', new Set(['s20'])],
]

for (const [label, selection] of NOT_SOLE_ROWS) {
  test(`sole selection: a selection that is not one geometry object gives null: ${label}`, () => {
    assert.equal(soleSelectedObject(drawing(), selection, 'geometry'), null)
  })
}

/** Card rows: whether the Geometry card is shown for a selection. */
const CARD_ROWS = [
  ['an atom', ['a1'], true],
  ['a geometry object', ['s10'], true],
  ['a graphic', ['s20'], false],
  ['an empty selection', [], false],
]

for (const [label, selected, visible] of CARD_ROWS) {
  test(`geometry card: shown for atoms and geometry objects only: ${label}`, () => {
    assert.equal(geometryAddVisible(drawing(), selected), visible)
  })
}
