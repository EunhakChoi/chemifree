// Client check for the Place orbital helpers (P37 S4b): the role gating of a selection in click order with its exact reasons, the
// Place card condition, the place_orbital payload and the press-time snapshot, the quarter turns of the offset, the shaded rule by
// kind, and the place_orbital references and restart rule. Expected values are written out here, not computed by the code under
// test. The checks read no clock, random source or network.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { geometryAddVisible } = await import('../apps/web/src/editor/geometry-creation.ts')
const { stillApplicable } = await import('../apps/web/src/editor/commands.ts')
const { orbitalPlaceCommands, orbitalPlacePlan, orbitalPlacePress, orbitalPlaceReason, turnedOffset } = await import('../apps/web/src/editor/orbital-place.ts')
const { RESTART_REFUSED_OPS } = await import('../apps/web/src/hooks/restart-refused-ops.ts')
const { ORBITAL_KINDS } = await import('../apps/web/src/lib/document-contract/model.ts')
const { sceneCutSource } = await import('./lib/scene-cut-fixture.mjs')

/** The refusal texts the Place card shows, written out as orbital-place.ts has them (CONTRACT.md "Orbital placement (P37 S4a)"). */
const REASONS = {
  empty: 'Select an atom or a point object.',
  tooMany: 'Select one or two items: the position, then an optional direction.',
  duplicate: 'Select each item only once.',
  measurement: 'A measurement cannot place an orbital.',
  other: 'Select only atoms and geometry objects.',
  plane: 'A plane cannot place an orbital.',
  normal: 'A normal cannot place an orbital.',
  lineAt: 'The first item must be an atom or a point object; a line can only give the direction.',
  noPlacement: 'Choose a placement for the selected atoms.',
  offset: 'Enter the offset as a finite number of degrees.',
}

/** The kinds that take a shaded fill (CONTRACT.md "Orbitals (P36 S4a)"): a shaded press is sent for these only. */
const SHADING_KINDS = ['s', 'oval', 'lobe', 'p']
/** The kinds that refuse a shaded fill. */
const NO_SHADING_KINDS = ['hybrid_plus', 'hybrid_minus', 'dz2_plus', 'dz2_minus', 'dxy']

/** The basis entry of atom `atom` in placement s1, as the orbital builders write it. */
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

/** The geometry objects of the fixture, fresh on each call: a centroid g1, a point at a distance g2, lines L1 and L2, planes P1 and P2, and a normal N1. */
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

/** The point at a fraction g3 between a1 and a2, at the fraction 0.5. */
function fractionObject() {
  return { kind: 'geometry', id: 'g3', parent: null, geometry: 'point_at_fraction', basis: [inS1('a1'), inS1('a2')], value: 0.5, color: null }
}

/** A distance measurement scene object with its label at the default position. */
function measurementObject(id, basis) {
  return { kind: 'measurement', id, parent: null, measurement: 'distance', basis, label_offset: { dx: 0, dy: 0 }, color: null }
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
  const objects = [...base.scene.objects, ...geometryObjects(), measurementObject('m1', [inS1('a1'), inS1('a2')]), ...graphics, ...extra]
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

/** The fixture drawing: atoms a1 to a9, placement s1 of a1 to a5, placement s2 of a9, the geometry objects with the point at a fraction g3, the measurement m1 and two graphics. */
function drawing() {
  return drawingWith([fractionObject()])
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

/** The drawing without scene object `id`. */
function withoutObject(document, id) {
  return { ...document, scene: { ...document.scene, objects: document.scene.objects.filter((object) => object.id !== id) } }
}

/** A press choice: the open p orbital at offset 0. Never mutated; tests copy it with a spread. */
const OPEN_P = { orbital: 'p', fill: 'open', offset: 0 }

// Roles: the position and the optional direction of a selection in click order, and the reason a selection gives none (D1).

/** Role rows: a label, the selected ids in click order, the active placement, and the plan or the reason that selection gives. */
const ROLE_ROWS = [
  ['one atom is the position', ['a1'], 's1', { at: inS1('a1') }],
  ['two atoms, the first clicked is the position', ['a2', 'a1'], 's1', { at: inS1('a2'), direction: inS1('a1') }],
  ['a centroid then a line', ['g1', 'L1'], 's1', { at: { object: 'g1' }, direction: { object: 'L1' } }],
  ['two point objects, in click order', ['g2', 'g1'], 's1', { at: { object: 'g2' }, direction: { object: 'g1' } }],
  ['a point at a fraction then an atom', ['g3', 'a1'], 's1', { at: { object: 'g3' }, direction: inS1('a1') }],
  ['an atom then a point object', ['a1', 'g2'], 's1', { at: inS1('a1'), direction: { object: 'g2' } }],
  ['a point object needs no placement', ['g1'], null, { at: { object: 'g1' } }],
  ['no selection', [], 's1', { reason: REASONS.empty }],
  ['three atoms are too many', ['a1', 'a2', 'a3'], 's1', { reason: REASONS.tooMany }],
  ['two valid items do not rescue a third', ['g1', 'a1', 'L1'], 's1', { reason: REASONS.tooMany }],
  ['the same atom twice', ['a1', 'a1'], 's1', { reason: REASONS.duplicate }],
  ['a measurement alone', ['m1'], 's1', { reason: REASONS.measurement }],
  ['a measurement beside an atom', ['a1', 'm1'], 's1', { reason: REASONS.measurement }],
  ['a graphic', ['G1'], 's1', { reason: REASONS.other }],
  ['a bond', ['a1', 'b1'], 's1', { reason: REASONS.other }],
  ['a plane alone', ['P1'], 's1', { reason: REASONS.plane }],
  ['a plane beside an atom', ['a1', 'P1'], 's1', { reason: REASONS.plane }],
  ['a normal', ['N1'], 's1', { reason: REASONS.normal }],
  ['a line alone cannot be the position', ['L1'], 's1', { reason: REASONS.lineAt }],
  ['a line before an atom cannot be the position', ['L1', 'a1'], 's1', { reason: REASONS.lineAt }],
  ['an atom outside the active placement', ['a9'], 's1', { reason: 'Atom a9 is not in the active placement.' }],
  ['atoms without a placement', ['a1'], null, { reason: REASONS.noPlacement }],
]

for (const [label, ids, instance, expected] of ROLE_ROWS) {
  test(`orbital placement roles: ${label}`, () => {
    assert.deepStrictEqual(orbitalPlacePlan(drawing(), ids, instance), expected)
  })
}

test('orbital placement roles: a single item plan has no direction key', () => {
  assert.equal('direction' in orbitalPlacePlan(drawing(), ['a1'], 's1'), false)
})

// Reasons: Place is enabled only when the roles and the offset are both valid, and the role reason comes first (D1, D2).

/** Reason rows: the reason Place is refused for a selection and an offset, or null when it is enabled. */
const REASON_ROWS = [
  ['valid roles and offset 0 are enabled', ['a1', 'a2'], 's1', 0, null],
  ['valid roles and a 90 degree offset are enabled', ['a1', 'a2'], 's1', 90, null],
  ['valid roles and a null offset give the offset reason', ['a1', 'a2'], 's1', null, REASONS.offset],
  ['valid roles and a NaN offset give the offset reason', ['a1', 'a2'], 's1', Number.NaN, REASONS.offset],
  ['valid roles and an infinite offset give the offset reason', ['a1', 'a2'], 's1', Number.POSITIVE_INFINITY, REASONS.offset],
  ['a plane with a null offset gives the role reason first', ['P1'], 's1', null, REASONS.plane],
]

for (const [label, ids, instance, offset, reason] of REASON_ROWS) {
  test(`orbital place reason: ${label}`, () => {
    assert.equal(orbitalPlaceReason(drawing(), ids, instance, offset), reason)
  })
}

// Card: the Place card is shown under the Geometry card's condition, so a plane alone still shows it with its reason (D1).

/** Card rows: whether the Place card is shown for a selection. */
const CARD_ROWS = [
  ['shown for an atom', ['a1'], true],
  ['shown for a plane alone, with its reason', ['P1'], true],
  ['shown for three atoms, with the too-many reason', ['a1', 'a2', 'a3'], true],
  ['hidden for a measurement alone', ['m1'], false],
  ['hidden for an empty selection', [], false],
]

for (const [label, selected, visible] of CARD_ROWS) {
  test(`orbital place card: ${label}`, () => {
    assert.equal(geometryAddVisible(drawing(), selected), visible)
  })
}

// Payload: the one place_orbital a press sends, with exactly the contract keys, and the press-time snapshot (D3).

test('orbital payload: two items send at, direction, offset and fill in contract key order', () => {
  const document = drawing()
  const press = orbitalPlacePress(document, ['a1', 'a2'], 's1', { orbital: 'p', fill: 'open', offset: 90 })
  assert.notEqual(press, null)
  const commands = orbitalPlaceCommands(document, press)
  assert.deepStrictEqual(commands, [{ op: 'place_orbital', orbital: 'p', at: inS1('a1'), direction: inS1('a2'), offset_deg: 90, fill: 'open' }])
  assert.deepStrictEqual(Object.keys(commands[0]), ['op', 'orbital', 'at', 'direction', 'offset_deg', 'fill'])
})

test('orbital payload: one item sends no direction key, not even null, and the offset as given', () => {
  const document = drawing()
  const press = orbitalPlacePress(document, ['g1'], null, { orbital: 'dxy', fill: 'filled', offset: -90 })
  assert.notEqual(press, null)
  const commands = orbitalPlaceCommands(document, press)
  assert.deepStrictEqual(commands, [{ op: 'place_orbital', orbital: 'dxy', at: { object: 'g1' }, offset_deg: -90, fill: 'filled' }])
  assert.deepStrictEqual(Object.keys(commands[0]), ['op', 'orbital', 'at', 'offset_deg', 'fill'])
  assert.equal('direction' in commands[0], false)
})

/** Refused press rows: a press takes nothing when the roles are refused or the offset is not finite. */
const PRESS_REFUSED_ROWS = [
  ['the roles refuse a plane', ['P1'], 's1', OPEN_P],
  ['the offset is NaN', ['a1', 'a2'], 's1', { ...OPEN_P, offset: Number.NaN }],
  ['the offset is infinite', ['a1', 'a2'], 's1', { ...OPEN_P, offset: Number.POSITIVE_INFINITY }],
]

for (const [label, ids, instance, choice] of PRESS_REFUSED_ROWS) {
  test(`orbital press takes nothing when ${label}`, () => {
    assert.equal(orbitalPlacePress(drawing(), ids, instance, choice), null)
  })
}

/** Moved-on rows: a press taken from the drawing sends nothing once the drawing has moved on in one of these ways. */
const MOVED_ON_ROWS = [
  ['the revision moved on', (document) => ({ ...document, revision: document.revision + 1 })],
  ['another document answers', (document) => ({ ...document, id: 'other' })],
  ['the at atom was removed', (document) => withoutAtom(document, 'a1')],
  ['the direction atom was removed', (document) => withoutAtom(document, 'a2')],
  ['the at atom left the active placement', (document) => outOfPlacement(document, 's1', 'a1')],
]

for (const [label, change] of MOVED_ON_ROWS) {
  test(`orbital press sends nothing when ${label}`, () => {
    const press = orbitalPlacePress(drawing(), ['a1', 'a2'], 's1', OPEN_P)
    assert.notEqual(press, null)
    assert.equal(orbitalPlaceCommands(change(drawing()), press), null)
  })
}

test('orbital press over objects sends nothing when a direction object was deleted', () => {
  const press = orbitalPlacePress(drawing(), ['g1', 'L1'], null, OPEN_P)
  assert.notEqual(press, null)
  assert.equal(orbitalPlaceCommands(withoutObject(drawing(), 'L1'), press), null)
})

// Offset: a quarter turn of -90 or +90 degrees, normalised to [0, 360) (D2). assert.equal is strict and compares with Object.is,
// so a negative zero result fails the rows that expect 0.

/** Turn rows: the offset, the quarter turn and the offset after it. */
const TURN_ROWS = [
  ['from 0 a quarter turn forward is 90', 0, 90, 90],
  ['from 0 a quarter turn back wraps to 270', 0, -90, 270],
  ['a quarter turn forward from 270 is 0', 270, 90, 0],
  ['a quarter turn back from 90 is 0', 90, -90, 0],
  ['300 plus a quarter turn is 30', 300, 90, 30],
  ['450 plus a quarter turn is 180', 450, 90, 180],
  ['-450 minus a quarter turn is 180', -450, -90, 180],
  ['359.5 plus a quarter turn is 89.5', 359.5, 90, 89.5],
]

for (const [label, offset, quarter, expected] of TURN_ROWS) {
  test(`orbital offset turn: ${label}`, () => {
    assert.equal(turnedOffset(offset, quarter), expected)
  })
}

// Fill: shaded is sent only for the kinds that take it (D2); open and filled are sent for every kind.

test('orbital fill: the shading lists are the nine kinds of the contract', () => {
  assert.deepStrictEqual([...SHADING_KINDS, ...NO_SHADING_KINDS].sort(), [...ORBITAL_KINDS].sort())
})

for (const kind of SHADING_KINDS) {
  test(`orbital fill: a shaded press is sent for ${kind}`, () => {
    assert.notEqual(orbitalPlacePress(drawing(), ['a1'], 's1', { orbital: kind, fill: 'shaded', offset: 0 }), null)
  })
}

for (const kind of NO_SHADING_KINDS) {
  test(`orbital fill: a shaded press for ${kind} is sent as filled`, () => {
    const document = drawing()
    const press = orbitalPlacePress(document, ['a1'], 's1', { orbital: kind, fill: 'shaded', offset: 0 })
    assert.notEqual(press, null)
    assert.equal(orbitalPlaceCommands(document, press)[0].fill, 'filled')
  })
}

for (const fill of ['open', 'filled']) {
  for (const kind of ORBITAL_KINDS) {
    test(`orbital fill: a ${fill} press is sent for ${kind}`, () => {
      assert.notEqual(orbitalPlacePress(drawing(), ['a1'], 's1', { orbital: kind, fill, offset: 0 }), null)
    })
  }
}

test('orbital fill: a hand-built shaded press for dxy is sent as filled at the command level', () => {
  const document = drawing()
  const press = { documentId: document.id, revision: document.revision, ids: ['a1'], instance: 's1', choice: { orbital: 'dxy', fill: 'shaded', offset: 0 }, plan: { at: inS1('a1') } }
  assert.equal(orbitalPlaceCommands(document, press)[0].fill, 'filled')
})
