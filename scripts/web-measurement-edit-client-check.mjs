// Client check for the measurement editing helpers (P37 S3c): the add builders behind the Measurement card, the update builders
// behind the measurement form, the reader of measurement inspection replies, value and state text, the inspection view, and the
// hit, marquee, scene and selection rules that treat measurement objects. Expected values are written out here, not computed by
// the code under test. The checks read no clock, random source or network.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { geometryAddVisible } = await import('../apps/web/src/editor/geometry-creation.ts')
const { measurementAddCommands, measurementAddPress, measurementAddReason, measurementBasisPlan } = await import('../apps/web/src/editor/measurement-creation.ts')
const { measurementEditCommands, measurementUpdateCommand, parseLabelOffset } = await import('../apps/web/src/editor/measurement-edit.ts')
const { INSPECTION_CHECKING_TEXT } = await import('../apps/web/src/editor/geometry-display.ts')
const { formatMeasurementValue, measurementInspectionView, measurementRowText, measurementSpaceText } = await import('../apps/web/src/editor/measurement-display.ts')
const { labelBoxTouchesBox, measurementTouchesBox } = await import('../apps/web/src/editor/measurement-hit.ts')
const { marqueeSelection, selectionGeometry, selectionMove } = await import('../apps/web/src/editor/selection-geometry.ts')
const { sceneGeometry, sceneGeometryCommands } = await import('../apps/web/src/editor/scene-geometry.ts')
const { GEOMETRY_MODEL, measurementUnit, readMeasurementInspectionItems } = await import('../apps/web/src/lib/document-contract/geometry-inspection.ts')
const { RESTART_REFUSED_OPS } = await import('../apps/web/src/hooks/restart-refused-ops.ts')
const { sceneCutSource } = await import('./lib/scene-cut-fixture.mjs')

const DOCUMENT_GENERATION = 7
const SERVICE_MESSAGE = 'Service stopped'

/** The refusal texts the add card shows, written out as the card copy has them. */
const REASONS = {
  empty: 'Select atoms or geometry objects.',
  duplicate: 'Select each basis only once.',
  measurement: 'A measurement cannot be a basis.',
  other: 'Select only atoms and geometry objects.',
  normal: 'A normal cannot be a basis.',
  noPlacement: 'Choose a placement for the selected atoms.',
  distance: 'Needs 2 points, or a point and a line or plane.',
  angle: 'Needs 3 points (the second is the vertex), or 2 lines or planes.',
  dihedral: 'Needs exactly 4 points.',
}

/** The basis entry of atom `atom` in placement s1, as the add builders write it. */
function inS1(atom) {
  return { instance: 's1', atom }
}

/** Fixture atom a`index`: a carbon at x = 40 * (index - 1) on the y = 0 line. */
function atomAt(index) {
  return {
    id: `a${index}`, element: 'C', kind: 'element', query: null, charge: 0, isotope: null, hydrogens: { mode: 'inferred' },
    radical: 'none', attachment_points: [], position: { x: 40 * (index - 1), y: 0 },
  }
}

/** The placement entry of atom a`index` at its fixture position. */
function placedAt(index) {
  return { atom: `a${index}`, x: 40 * (index - 1), y: 0 }
}

/** The geometry objects of the drawing, fresh on each call: a centroid g1, a point at a distance g2, lines L1 and L2, planes P1 and P2, and a normal N1. */
function geometryObjects() {
  return [
    { kind: 'geometry', id: 'g1', parent: null, geometry: 'centroid', basis: [inS1('a1'), inS1('a2')], value: null, color: null },
    { kind: 'geometry', id: 'g2', parent: null, geometry: 'point_at_distance', basis: [inS1('a1'), inS1('a2')], value: 1.523, color: null },
    { kind: 'geometry', id: 'L1', parent: null, geometry: 'line', basis: [inS1('a1'), inS1('a2')], value: null, color: null },
    { kind: 'geometry', id: 'L2', parent: null, geometry: 'line', basis: [inS1('a2'), inS1('a3')], value: null, color: null },
    { kind: 'geometry', id: 'P1', parent: null, geometry: 'plane', basis: [inS1('a1'), inS1('a2'), inS1('a3')], value: null, color: null },
    { kind: 'geometry', id: 'P2', parent: null, geometry: 'plane', basis: [inS1('a3'), inS1('a4'), inS1('a5')], value: null, color: null },
    { kind: 'geometry', id: 'N1', parent: null, geometry: 'normal', basis: [inS1('a1'), { object: 'P1' }], value: null, color: null },
  ]
}

/** A measurement scene object with its label at the default position. */
function measurementObject(id, measurement, basis, color = null) {
  return { kind: 'measurement', id, parent: null, measurement, basis, label_offset: { dx: 0, dy: 0 }, color }
}

/** The fixture drawing at revision 3 with the scene objects `extra` appended to its scene objects. */
function drawingWith(extra) {
  const base = sceneCutSource().document
  const atoms = Array.from({ length: 9 }, (_, index) => atomAt(index + 1))
  const s1 = { id: 's1', page: 'p1', molecule: 'm1', positions: [1, 2, 3, 4, 5].map(placedAt) }
  const s2 = { id: 's2', page: 'p1', molecule: 'm1', positions: [placedAt(9)] }
  const graphics = [
    { kind: 'graphic', id: 'G1', parent: null, shape: 'line', points: [{ x: 200, y: 200 }, { x: 260, y: 200 }] },
    { kind: 'graphic', id: 'G2', parent: null, shape: 'rectangle', points: [{ x: 200, y: 260 }, { x: 260, y: 300 }] },
  ]
  const objects = [...base.scene.objects, ...geometryObjects(), measurementObject('m1', 'distance', [inS1('a1'), inS1('a2')]), ...graphics, ...extra]
  return {
    ...base,
    atoms,
    scene: {
      ...base.scene,
      instances: [s1, s2],
      roots: objects.filter((object) => object.parent === null).map((object) => object.id),
      objects,
    },
  }
}

/** The fixture drawing: atoms a1 to a9, placement s1 of a1 to a5, placement s2 of a9, the geometry objects, the measurement m1 and two graphics. */
function drawing() {
  return drawingWith([])
}

/** The scene object `id` of a drawing, as the drawing holds it. */
function objectOf(document, id) {
  return document.scene.objects.find((object) => object.id === id)
}

/** The drawing with atom `atom` removed from its atoms and from every placement. */
function withoutAtom(document, atom) {
  const instances = document.scene.instances.map((item) => ({ ...item, positions: item.positions.filter((position) => position.atom !== atom) }))
  return { ...document, atoms: document.atoms.filter((item) => item.id !== atom), scene: { ...document.scene, instances } }
}

/** The drawing with atom `atom` moved out of placement `instance`. */
function outOfPlacement(document, instance, atom) {
  const instances = document.scene.instances.map((item) => (item.id === instance ? { ...item, positions: item.positions.filter((position) => position.atom !== atom) } : item))
  return { ...document, scene: { ...document.scene, instances } }
}

/** The drawing with the label offset of scene object `id` replaced. */
function withLabelOffset(document, id, labelOffset) {
  const objects = document.scene.objects.map((object) => (object.id === id ? { ...object, label_offset: labelOffset } : object))
  return { ...document, scene: { ...document.scene, objects } }
}

/** The drawing without scene object `id`. */
function withoutObject(document, id) {
  return { ...document, scene: { ...document.scene, objects: document.scene.objects.filter((object) => object.id !== id) } }
}

/** The measurement m1 as the fixture holds it, with `color` stored. */
function m1Object(color = null) {
  return measurementObject('m1', 'distance', [inS1('a1'), inS1('a2')], color)
}

// Add: the basis each kind takes from a selection, the refusal reasons, the card condition and the add_measurement payload (D1).

/** Gating rows: a label, the kind, the selected ids in click order, the active placement, and the plan that selection gives. */
const GATING_ROWS = [
  ['two atoms', 'distance', ['a1', 'a2'], 's1', { basis: [inS1('a1'), inS1('a2')] }],
  ['the click order is kept', 'distance', ['a2', 'a1'], 's1', { basis: [inS1('a2'), inS1('a1')] }],
  ['a point then a line', 'distance', ['a1', 'L1'], 's1', { basis: [inS1('a1'), { object: 'L1' }] }],
  ['a line then a point puts the point first', 'distance', ['L1', 'a1'], 's1', { basis: [inS1('a1'), { object: 'L1' }] }],
  ['a plane then a point puts the point first', 'distance', ['P1', 'g1'], 's1', { basis: [{ object: 'g1' }, { object: 'P1' }] }],
  ['three atoms are too many', 'distance', ['a1', 'a2', 'a3'], 's1', { reason: REASONS.distance }],
  ['two lines are not a distance', 'distance', ['L1', 'L2'], 's1', { reason: REASONS.distance }],
  ['three atoms in click order', 'angle', ['a1', 'a2', 'a3'], 's1', { basis: [inS1('a1'), inS1('a2'), inS1('a3')] }],
  ['the middle selected atom is the vertex', 'angle', ['a3', 'a1', 'a2'], 's1', { basis: [inS1('a3'), inS1('a1'), inS1('a2')] }],
  ['two lines, in click order', 'angle', ['L1', 'L2'], 's1', { basis: [{ object: 'L1' }, { object: 'L2' }] }],
  ['a plane then a line puts the line first', 'angle', ['P1', 'L1'], 's1', { basis: [{ object: 'L1' }, { object: 'P1' }] }],
  ['a line then a plane keeps the line first', 'angle', ['L1', 'P1'], 's1', { basis: [{ object: 'L1' }, { object: 'P1' }] }],
  ['two planes, in click order', 'angle', ['P1', 'P2'], 's1', { basis: [{ object: 'P1' }, { object: 'P2' }] }],
  ['two atoms are too few', 'angle', ['a1', 'a2'], 's1', { reason: REASONS.angle }],
  ['an atom and a line are too few', 'angle', ['a1', 'L1'], 's1', { reason: REASONS.angle }],
  ['four atoms in click order', 'dihedral', ['a1', 'a2', 'a3', 'a4'], 's1', { basis: [inS1('a1'), inS1('a2'), inS1('a3'), inS1('a4')] }],
  ['three atoms are too few', 'dihedral', ['a1', 'a2', 'a3'], 's1', { reason: REASONS.dihedral }],
  ['a line is no dihedral point', 'dihedral', ['a1', 'a2', 'a3', 'L1'], 's1', { reason: REASONS.dihedral }],
  ['a normal is refused before the placement', 'distance', ['a9', 'N1'], 's1', { reason: REASONS.normal }],
  ['a normal in an angle', 'angle', ['a1', 'a2', 'N1'], 's1', { reason: REASONS.normal }],
  ['a normal in a dihedral', 'dihedral', ['a1', 'a2', 'a3', 'N1'], 's1', { reason: REASONS.normal }],
  ['a measurement is no basis', 'distance', ['a1', 'm1'], 's1', { reason: REASONS.measurement }],
  ['a graphic is no basis', 'distance', ['a1', 'G1'], 's1', { reason: REASONS.other }],
  ['a bond is no basis', 'distance', ['a1', 'b1'], 's1', { reason: REASONS.other }],
  ['the same item twice', 'distance', ['a1', 'a1'], 's1', { reason: REASONS.duplicate }],
  ['an empty selection', 'distance', [], 's1', { reason: REASONS.empty }],
  ['an atom outside the active placement', 'distance', ['a1', 'a9'], 's1', { reason: 'Atom a9 is not in the active placement.' }],
  ['atoms without a placement', 'distance', ['a1', 'a2'], null, { reason: REASONS.noPlacement }],
  ['geometry objects need no placement', 'distance', ['g1', 'g2'], null, { basis: [{ object: 'g1' }, { object: 'g2' }] }],
]

for (const [label, kind, ids, instance, expected] of GATING_ROWS) {
  test(`measurement gating: ${kind} (${ids.join(',')}): ${label}`, () => {
    assert.deepStrictEqual(measurementBasisPlan(drawing(), ids, instance, kind), expected)
  })
}

/** Reason rows: whether the add of each kind is enabled, or the reason it is refused. */
const ADD_REASON_ROWS = [
  ['distance (a1,a2) is enabled', 'distance', ['a1', 'a2'], null],
  ['distance (a1,a2,a3) is refused', 'distance', ['a1', 'a2', 'a3'], REASONS.distance],
  ['angle (a1,a2,a3) is enabled', 'angle', ['a1', 'a2', 'a3'], null],
  ['angle (a1,a2) is refused', 'angle', ['a1', 'a2'], REASONS.angle],
  ['dihedral (a1,a2,a3,a4) is enabled', 'dihedral', ['a1', 'a2', 'a3', 'a4'], null],
  ['dihedral (a1,a2,a3) is refused', 'dihedral', ['a1', 'a2', 'a3'], REASONS.dihedral],
]

for (const [label, kind, ids, reason] of ADD_REASON_ROWS) {
  test(`measurement add reason: ${label}`, () => {
    assert.equal(measurementAddReason(drawing(), ids, 's1', kind), reason)
  })
}

/** Card rows: the Measurement card is shown when the selection holds an atom or a geometry object (the Geometry card's condition). */
const CARD_ROWS = [
  ['shown for an atom', ['a1'], true],
  ['shown for a geometry object', ['g1'], true],
  ['hidden for a measurement alone', ['m1'], false],
  ['shown for a measurement with an atom', ['m1', 'a1'], true],
]

for (const [label, selected, visible] of CARD_ROWS) {
  test(`measurement card: ${label}`, () => {
    assert.equal(geometryAddVisible(drawing(), selected), visible)
  })
}

/** Payload rows: the add_measurement each enabled kind sends, with exactly the keys of the contract. */
const ADD_PAYLOAD_ROWS = [
  ['distance', 'distance', ['a1', 'a2'], [inS1('a1'), inS1('a2')]],
  ['angle', 'angle', ['a1', 'a2', 'a3'], [inS1('a1'), inS1('a2'), inS1('a3')]],
  ['dihedral', 'dihedral', ['a1', 'a2', 'a3', 'a4'], [inS1('a1'), inS1('a2'), inS1('a3'), inS1('a4')]],
]

for (const [label, kind, ids, basis] of ADD_PAYLOAD_ROWS) {
  test(`measurement add payload: ${label} carries only op, measurement and basis`, () => {
    const document = drawing()
    const commands = measurementAddCommands(document, measurementAddPress(document, ids, 's1', kind))
    assert.deepStrictEqual(commands, [{ op: 'add_measurement', measurement: kind, basis }])
    assert.deepStrictEqual(Object.keys(commands[0]), ['op', 'measurement', 'basis'])
  })
}

test('measurement add press is null for a disabled selection', () => {
  assert.equal(measurementAddPress(drawing(), ['a1'], 's1', 'distance'), null)
})

/** Moved rows: a press taken from the drawing sends nothing once the drawing has moved on in one of these ways. */
const MOVED_ON_ADD_ROWS = [
  ['the revision moved on', (document) => ({ ...document, revision: document.revision + 1 })],
  ['another document answers', (document) => ({ ...document, id: 'other' })],
  ['a basis atom was removed', (document) => withoutAtom(document, 'a2')],
  ['a basis atom left the placement', (document) => outOfPlacement(document, 's1', 'a1')],
]

for (const [label, change] of MOVED_ON_ADD_ROWS) {
  test(`measurement add sends nothing when ${label}`, () => {
    const press = measurementAddPress(drawing(), ['a1', 'a2'], 's1', 'distance')
    assert.notEqual(press, null)
    assert.equal(measurementAddCommands(change(drawing()), press), null)
  })
}

// Update: the one update_measurement a form Apply sends, the refusals, and the press-time rules (D2).

/** Update rows: the object as stored, the offset and colour the form holds, and the one command that names only the changed keys (null when nothing changes). */
const UPDATE_ROWS = [
  ['a colour alone is sent alone', m1Object(), { dx: 0, dy: 0 }, '#1F77B4', { op: 'update_measurement', object: 'm1', color: '#1F77B4' }],
  ['a blank colour clears a stored colour', m1Object('#1F77B4'), { dx: 0, dy: 0 }, null, { op: 'update_measurement', object: 'm1', color: null }],
  ['a dy change sends the whole offset', m1Object(), { dx: 0, dy: -20 }, null, { op: 'update_measurement', object: 'm1', label_offset: { dx: 0, dy: -20 } }],
  ['a dx change sends the whole offset', m1Object(), { dx: 15, dy: 0 }, null, { op: 'update_measurement', object: 'm1', label_offset: { dx: 15, dy: 0 } }],
  ['the limit 1000 is accepted', m1Object(), { dx: 1000, dy: -1000 }, null, { op: 'update_measurement', object: 'm1', label_offset: { dx: 1000, dy: -1000 } }],
  ['an offset and a colour both change', m1Object(), { dx: 5, dy: -20 }, '#1F77B4', { op: 'update_measurement', object: 'm1', label_offset: { dx: 5, dy: -20 }, color: '#1F77B4' }],
  ['nothing changes', m1Object(), { dx: 0, dy: 0 }, null, null],
  ['a negative zero offset is the stored zero', m1Object(), { dx: -0, dy: 0 }, null, null],
  ['an unchanged colour sends nothing', m1Object('#1F77B4'), { dx: 0, dy: 0 }, '#1F77B4', null],
]

for (const [label, object, labelOffset, color, expected] of UPDATE_ROWS) {
  test(`measurement update: ${label}`, () => {
    assert.deepStrictEqual(measurementUpdateCommand(object, labelOffset, color), expected)
  })
}

/** Refused rows: an offset outside the limit or not finite, or a colour that is not #RRGGBB, is refused even when the rest would change. */
const REFUSED_UPDATE_ROWS = [
  ['an offset of 1000.5 is refused', m1Object(), { dx: 1000.5, dy: 0 }, null],
  ['an offset of -1000.5 is refused', m1Object(), { dx: 0, dy: -1000.5 }, null],
  ['a NaN offset is refused', m1Object(), { dx: Number.NaN, dy: 0 }, null],
  ['an infinite offset is refused', m1Object(), { dx: 0, dy: Number.POSITIVE_INFINITY }, null],
  ['a lower-case colour is refused', m1Object(), { dx: 5, dy: 0 }, '#1f77b4'],
  ['a three-digit colour is refused', m1Object(), { dx: 5, dy: 0 }, '#ABC'],
  ['a colour name is refused', m1Object(), { dx: 5, dy: 0 }, 'red'],
]

for (const [label, object, labelOffset, color] of REFUSED_UPDATE_ROWS) {
  test(`measurement update refused: ${label}`, () => {
    assert.equal(measurementUpdateCommand(object, labelOffset, color), null)
  })
}

/** Offset text rows: blank and non-numeric text is null, never 0; the limit is inclusive; a negative zero is kept. */
const PARSE_OFFSET_ROWS = [
  ['blank text', '', null],
  ['text that is not numeric', 'abc', null],
  ['padded text', ' 12 ', 12],
  ['the limit 1000', '1000', 1000],
  ['past the limit 1000.5', '1000.5', null],
  ['a negative zero', '-0', -0],
]

for (const [label, text, value] of PARSE_OFFSET_ROWS) {
  test(`measurement offset text: ${label}`, () => {
    assert.equal(parseLabelOffset(text), value)
  })
}

test('measurement restart: update_measurement is refused and add_measurement is not', () => {
  assert.equal(RESTART_REFUSED_OPS.has('update_measurement'), true)
  assert.equal(RESTART_REFUSED_OPS.has('add_measurement'), false)
})

/** The edit of the form against drawing `document`: the press-time document, revision and measurement m1, with a new offset. */
function editOf(document) {
  return { documentId: document.id, revision: document.revision, object: objectOf(document, 'm1'), labelOffset: { dx: 0, dy: -20 }, color: null }
}

/** Moved rows: an Apply sends nothing once the document or the measurement has changed since the press. */
const MOVED_ON_UPDATE_ROWS = [
  ['the revision moved on', (document) => ({ ...document, revision: document.revision + 1 })],
  ['another document answers', (document) => ({ ...document, id: 'other' })],
  ['the object changed its offset', (document) => withLabelOffset(document, 'm1', { dx: 5, dy: 0 })],
  ['the object was deleted', (document) => withoutObject(document, 'm1')],
]

for (const [label, change] of MOVED_ON_UPDATE_ROWS) {
  test(`measurement edit sends nothing when ${label}`, () => {
    const press = editOf(drawing())
    assert.equal(measurementEditCommands(change(drawing()), press), null)
  })
}

test('measurement edit sends one update for the same snapshot', () => {
  const document = drawing()
  assert.deepStrictEqual(measurementEditCommands(document, editOf(document)), [{ op: 'update_measurement', object: 'm1', label_offset: { dx: 0, dy: -20 } }])
})

// Inspection reader: a reply is read whole or refused whole; the unit follows the kind; a value is kept only for state ok.

/** The reader's snapshot: the fixture drawing with a distance m1 and an angle m2 and a dihedral m3. */
const READER_DRAWING = drawingWith([
  measurementObject('m2', 'angle', [inS1('a1'), inS1('a2'), inS1('a3')]),
  measurementObject('m3', 'dihedral', [inS1('a1'), inS1('a2'), inS1('a3'), inS1('a4')]),
])

/** Replies as the service sends them: a distance in angstrom, an angle and a dihedral in degree. */
const DISTANCE_ITEM = { kind: 'measurement', id: 'm1', measurement: 'distance', d2: { state: 'ok', value: 1.523, unit: 'angstrom' }, d3: { state: 'needs_3d', unit: 'angstrom' } }
const ANGLE_ITEM = { kind: 'measurement', id: 'm2', measurement: 'angle', d2: { state: 'ok', value: 109.47, unit: 'degree' }, d3: { state: 'ok', value: 109.5, unit: 'degree' } }
const DIHEDRAL_ITEM = { kind: 'measurement', id: 'm3', measurement: 'dihedral', d2: { state: 'needs_3d', unit: 'degree' }, d3: { state: 'ok', value: -60, unit: 'degree' } }

/** The same items as the reader returns them: only the known keys, and a null value for every state other than ok. */
const DISTANCE_READ = { id: 'm1', measurement: 'distance', d2: { state: 'ok', value: 1.523, unit: 'angstrom' }, d3: { state: 'needs_3d', value: null, unit: 'angstrom' } }
const ANGLE_READ = { id: 'm2', measurement: 'angle', d2: { state: 'ok', value: 109.47, unit: 'degree' }, d3: { state: 'ok', value: 109.5, unit: 'degree' } }
const DIHEDRAL_READ = { id: 'm3', measurement: 'dihedral', d2: { state: 'needs_3d', value: null, unit: 'degree' }, d3: { state: 'ok', value: -60, unit: 'degree' } }

test('measurement reader: a well-formed reply reads each item with its unit and no extra keys', () => {
  assert.deepStrictEqual(readMeasurementInspectionItems([DISTANCE_ITEM, ANGLE_ITEM, DIHEDRAL_ITEM], READER_DRAWING), [DISTANCE_READ, ANGLE_READ, DIHEDRAL_READ])
})

test('measurement reader: unknown keys are ignored', () => {
  const extended = { ...DISTANCE_ITEM, note: 'unused', d2: { ...DISTANCE_ITEM.d2, label: 'unused' } }
  assert.deepStrictEqual(readMeasurementInspectionItems([extended], READER_DRAWING), [DISTANCE_READ])
})

/** Item rows: one bad item refuses the whole reply, alone and beside the valid dihedral m3. */
const REFUSED_ITEM_ROWS = [
  ['a kind other than measurement', { ...DISTANCE_ITEM, kind: 'geometry' }],
  ['a measurement kind that differs from the snapshot', { ...DISTANCE_ITEM, measurement: 'angle' }],
  ['an id that names a geometry object', { ...DISTANCE_ITEM, id: 'L1' }],
  ['a distance in degrees', { ...DISTANCE_ITEM, d2: { state: 'ok', value: 1.523, unit: 'degree' } }],
  ['an angle in angstrom', { ...ANGLE_ITEM, d2: { state: 'ok', value: 109.47, unit: 'angstrom' } }],
  ['ok without a value', { ...DISTANCE_ITEM, d2: { state: 'ok', unit: 'angstrom' } }],
  ['ok with a non-finite value', { ...DISTANCE_ITEM, d2: { state: 'ok', value: Number.NaN, unit: 'angstrom' } }],
  ['a value for a state other than ok', { ...DISTANCE_ITEM, d3: { state: 'needs_3d', value: 1.5, unit: 'angstrom' } }],
  ['an unknown state', { ...DISTANCE_ITEM, d2: { state: 'mystery', unit: 'angstrom' } }],
  ['a missing unit', { ...DISTANCE_ITEM, d2: { state: 'ok', value: 1.523 } }],
  ['a missing 3D space', { id: 'm1', kind: 'measurement', measurement: 'distance', d2: DISTANCE_ITEM.d2 }],
]

for (const [label, entry] of REFUSED_ITEM_ROWS) {
  test(`measurement reader refuses the reply: ${label}`, () => {
    assert.equal(readMeasurementInspectionItems([entry], READER_DRAWING), null)
    assert.equal(readMeasurementInspectionItems([DIHEDRAL_ITEM, entry], READER_DRAWING), null)
  })
}

for (const [label, reply] of [['a reply that is an object', {}], ['a reply that is one item', DISTANCE_ITEM], ['a reply that is null', null]]) {
  test(`measurement reader refuses the reply: ${label}`, () => {
    assert.equal(readMeasurementInspectionItems(reply, READER_DRAWING), null)
  })
}

test('measurement reader refuses the reply: a repeated id', () => {
  assert.equal(readMeasurementInspectionItems([DISTANCE_ITEM, DISTANCE_ITEM], READER_DRAWING), null)
  assert.equal(readMeasurementInspectionItems([DIHEDRAL_ITEM, DISTANCE_ITEM, DISTANCE_ITEM], READER_DRAWING), null)
})

/** The unit each kind reports in (CONTRACT, Measurements). */
const UNIT_ROWS = [['distance', 'angstrom'], ['angle', 'degree'], ['dihedral', 'degree']]

for (const [kind, unit] of UNIT_ROWS) {
  test(`measurement unit: ${kind} reports in ${unit}`, () => {
    assert.equal(measurementUnit(kind), unit)
  })
}

// Text and inspection view: values and states as the row shows them, and which reply the inspector accepts (S3c).

/** Value rows: a distance to two decimals with " Å", an angle or dihedral to one decimal with "°"; negative zero is unsigned. */
const FORMAT_ROWS = [
  ['a distance rounds to two decimals', 1.523, 'angstrom', '1.52 Å'],
  ['a tiny negative distance reads 0.00', -0.001, 'angstrom', '0.00 Å'],
  ['a negative distance keeps its sign', -1.5, 'angstrom', '-1.50 Å'],
  ['an angle rounds to one decimal', 109.47, 'degree', '109.5°'],
  ['a tiny negative angle reads 0.0', -0.04, 'degree', '0.0°'],
  ['a negative dihedral keeps its sign', -60, 'degree', '-60.0°'],
]

for (const [label, value, unit, text] of FORMAT_ROWS) {
  test(`measurement value text: ${label}`, () => {
    assert.equal(formatMeasurementValue(value, unit), text)
  })
}

test('measurement space text: state ok shows the bare value with its unit', () => {
  assert.equal(measurementSpaceText({ state: 'ok', value: 1.523, unit: 'angstrom' }), '1.52 Å')
})

/** The label of each state other than ok, as the geometry rows name them (S2b). */
const STATE_TEXT_ROWS = [
  ['coincident_points', 'Coincident points'],
  ['collinear_points', 'Collinear points'],
  ['needs_3d', 'Needs 3D coordinates'],
  ['mixed_instances', 'Bases in different placements'],
  ['not_applicable', 'Not applicable'],
  ['basis_degenerate', 'Degenerate basis'],
]

for (const [state, text] of STATE_TEXT_ROWS) {
  test(`measurement space text: state ${state} shows its label`, () => {
    assert.equal(measurementSpaceText({ state, value: null, unit: 'angstrom' }), text)
  })
}

test('measurement checking text is the ellipsis character', () => {
  assert.equal(INSPECTION_CHECKING_TEXT, 'Checking…')
})

/** The item an accepted reply carries for measurement m1. */
const MEASURED_READ = DISTANCE_READ

/** An accepted reply for object m1 at `generation`, with the snapshot `snapshot` (the drawing by default) and the `measurements` list. */
function okOutcome({ generation = DOCUMENT_GENERATION, objectId = 'm1', snapshot = drawing(), measurements = [MEASURED_READ] } = {}) {
  return { kind: 'ok', generation, objectId, inspection: { model: GEOMETRY_MODEL, snapshot, objects: [], measurements } }
}

/** A failed reply for object m1, naming the drawing it asked about by `documentId` and `revision`. */
function failedOutcome({ generation = DOCUMENT_GENERATION, documentId = 'drawing', revision = 3 } = {}) {
  return { kind: 'failed', generation, objectId: 'm1', documentId, revision, message: SERVICE_MESSAGE }
}

/** View rows: nothing is shown until a reply matches the object, the generation, and the drawing on screen. */
const VIEW_ROWS = [
  ['no reply yet', null, { kind: 'checking' }],
  ['a reply from another service process', okOutcome({ generation: DOCUMENT_GENERATION + 1 }), { kind: 'checking' }],
  ['a reply for another object', okOutcome({ objectId: 'm2' }), { kind: 'checking' }],
  ['a reply for another revision', okOutcome({ snapshot: { ...drawing(), revision: 4 } }), { kind: 'checking' }],
  ['an accepted reply without this measurement', okOutcome({ measurements: [] }), { kind: 'checking' }],
  ['an accepted reply with this measurement', okOutcome({}), { kind: 'ready', item: MEASURED_READ }],
  ['a failure for this drawing', failedOutcome(), { kind: 'failed', message: SERVICE_MESSAGE }],
  ['a failure for another revision', failedOutcome({ revision: 4 }), { kind: 'checking' }],
]

for (const [label, outcome, view] of VIEW_ROWS) {
  test(`measurement view: ${label}`, () => {
    assert.deepStrictEqual(measurementInspectionView(drawing(), 'm1', DOCUMENT_GENERATION, outcome), view)
  })
}

/** Row text rows: the placeholder while checking, Unavailable after a failure, and otherwise the value or state of the space. */
const ROW_TEXT_ROWS = [
  ['checking shows the ellipsis on d2', { kind: 'checking' }, 'd2', 'Checking…'],
  ['checking shows the ellipsis on d3', { kind: 'checking' }, 'd3', 'Checking…'],
  ['a failure reads Unavailable', { kind: 'failed', message: SERVICE_MESSAGE }, 'd3', 'Unavailable'],
  ['an accepted d2 reads its value', { kind: 'ready', item: MEASURED_READ }, 'd2', '1.52 Å'],
  ['an accepted d3 reads its state', { kind: 'ready', item: MEASURED_READ }, 'd3', 'Needs 3D coordinates'],
]

for (const [label, view, space, text] of ROW_TEXT_ROWS) {
  test(`measurement row text: ${label}`, () => {
    assert.equal(measurementRowText(view, space), text)
  })
}

// Hit, marquee, scene and selection: a measurement is hit by its connector or its label box, and alignment and move skip it (S3c).

const MARQUEE = { start: { x: 500, y: 500 }, end: { x: 600, y: 600 } }

/** A connector crossing the marquee box with both ends outside it; its label box is far away. */
const CROSSING_LAYOUT = { marks: [{ shape: 'line', x1: 550, y1: 450, x2: 550, y2: 650 }], box: { x: 700, y: 700, width: 20, height: 10 } }

/** A connector away from the boxes of these checks; its label box is at the top left, 10 pt square. */
const LABEL_LAYOUT = { marks: [{ shape: 'line', x1: 100, y1: 100, x2: 200, y2: 100 }], box: { x: 0, y: 0, width: 10, height: 10 } }

/** A connector away from the marquee box; its label box has its top left corner on the marquee box's bottom right corner. */
const CORNER_LABEL_LAYOUT = { marks: [{ shape: 'line', x1: 0, y1: 0, x2: 10, y2: 0 }], box: { x: 600, y: 600, width: 20, height: 10 } }

/** Touch rows for measurementTouchesBox: a connector segment or the label box touches the box, edges inclusive. */
const TOUCH_ROWS = [
  ['a box crossing a connector with no end inside touches it', CROSSING_LAYOUT, { left: 500, top: 500, right: 600, bottom: 600 }, true],
  ['a box on the label box right edge touches it', LABEL_LAYOUT, { left: 10, top: 0, right: 20, bottom: 10 }, true],
  ['a box 0.01 pt past the label box does not touch it', LABEL_LAYOUT, { left: 10.01, top: 0, right: 20, bottom: 10 }, false],
  ['a box containing nothing does not touch', LABEL_LAYOUT, { left: 300, top: 300, right: 310, bottom: 310 }, false],
]

for (const [label, layout, box, touches] of TOUCH_ROWS) {
  test(`measurement hit: ${label}`, () => {
    assert.equal(measurementTouchesBox(layout, box), touches)
  })
}

/** Label rows for labelBoxTouchesBox: the label box on its own, edges inclusive. */
const LABEL_TOUCH_ROWS = [
  ['the box starts on the label right edge', { x: 0, y: 0, width: 10, height: 10 }, { left: 10, top: 0, right: 20, bottom: 10 }, true],
  ['the box starts on the label bottom edge', { x: 0, y: 0, width: 10, height: 10 }, { left: 0, top: 10, right: 5, bottom: 20 }, true],
  ['the box starts 0.01 pt past the label right edge', { x: 0, y: 0, width: 10, height: 10 }, { left: 10.01, top: 0, right: 20, bottom: 10 }, false],
  ['the box covers the label', { x: 0, y: 0, width: 10, height: 10 }, { left: -5, top: -5, right: 5, bottom: 5 }, true],
  ['the box is far from the label', { x: 0, y: 0, width: 10, height: 10 }, { left: 300, top: 300, right: 310, bottom: 310 }, false],
]

for (const [label, labelBox, box, touches] of LABEL_TOUCH_ROWS) {
  test(`measurement label box: ${label}`, () => {
    assert.equal(labelBoxTouchesBox(labelBox, box), touches)
  })
}

/** The marquee over the fixture, with the measurement layouts `layouts` (undefined leaves the 9th argument out) and the pressed set. */
function marquee(layouts, pressed = new Set(), additive = false) {
  return marqueeSelection(drawing(), 's1', MARQUEE.start, MARQUEE.end, pressed, additive, true, undefined, layouts)
}

test('measurement marquee: a connector crossing the box selects the measurement', () => {
  assert.deepStrictEqual(marquee(new Map([['m1', CROSSING_LAYOUT]])), new Set(['m1']))
})

test('measurement marquee: a label box touching the box selects the measurement', () => {
  assert.deepStrictEqual(marquee(new Map([['m1', CORNER_LABEL_LAYOUT]])), new Set(['m1']))
})

test('measurement marquee: a measurement with no layout is not a target', () => {
  assert.deepStrictEqual(marquee(new Map()), new Set())
})

test('measurement marquee: without the layouts argument a measurement is not a target', () => {
  assert.deepStrictEqual(marqueeSelection(drawing(), 's1', MARQUEE.start, MARQUEE.end, new Set(), false, true), new Set())
})

test('measurement marquee: additive keeps the pressed set and adds the measurement', () => {
  assert.deepStrictEqual(marquee(new Map([['m1', CROSSING_LAYOUT]]), new Set(['L1']), true), new Set(['L1', 'm1']))
})

test('measurement skip: sceneGeometry does not count a measurement as a unit', () => {
  assert.deepStrictEqual(sceneGeometry(drawing(), new Set(['m1', 'G1', 'G2'])).objects, ['G1', 'G2'])
})

test('measurement skip: alignment arranges the other units and skips a measurement', () => {
  assert.deepStrictEqual(sceneGeometryCommands(drawing(), new Set(['m1', 'G1', 'G2']), { kind: 'arrange', mode: 'align_left' }), [{ op: 'arrange_objects', objects: ['G1', 'G2'], mode: 'align_left' }])
})

test('measurement skip: a move of a measurement alone sends nothing', () => {
  assert.equal(selectionMove(drawing(), new Set(['m1']), 's1', { x: 5, y: 0 }), null)
})

test('measurement skip: a measurement selects no positions or graphics', () => {
  const scope = selectionGeometry(drawing(), new Set(['m1']), 's1')
  assert.notEqual(scope, null)
  assert.deepStrictEqual(scope.positions, new Map())
  assert.deepStrictEqual(scope.graphics, new Set())
})
