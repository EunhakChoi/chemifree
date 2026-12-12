// Client check for the web's stored 3D coordinates (P37 S1c): the snapshot reader's optional xyz on atoms[] and on the
// first placement's positions[] (CONTRACT.md "Stored 3D coordinates (P37 S1a)"), the status line, the single-atom form's
// field parser and commands (editor/coordinates-3d-edit.ts), the single-atom predicate, and the restart rule.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'
import { sceneCutSource } from './lib/scene-cut-fixture.mjs'
register('./lib/web-alias-hooks.mjs', import.meta.url)
const { isDocumentResponse } = await import('../apps/web/src/lib/document-contract.ts')
const { withStates } = await import('../apps/web/src/lib/document-contract/responses.ts')
const {
  COORDINATE_3D_AXES,
  COORDINATES_3D_DESCRIPTION,
  COORDINATES_3D_MESSAGE,
  coordinates3dCommands,
  coordinates3dEdit,
  coordinates3dEqual,
  coordinates3dFromTexts,
  coordinates3dStatus,
  coordinates3dTexts,
  parseCoordinate3d,
} = await import('../apps/web/src/editor/coordinates-3d-edit.ts')
const { soleSelectedAtom } = await import('../apps/web/src/editor/sole-selection.ts')
const { RESTART_REFUSED_OPS } = await import('../apps/web/src/hooks/restart-refused-ops.ts')

/** Stored values for a1 and a2; a2 sits on both bounds. */
const STORED = {
  a1: { x: 1, y: 2, z: 3 },
  a2: { x: -10000, y: 10000, z: 0 },
}

/** The found item, or an error when nothing matched, so a missing fixture never reads as undefined. */
function required(found, what) {
  if (found === undefined) throw new Error(`missing ${what}`)
  return found
}
const placementOf = (document, id) => required(document.scene.instances.find((item) => item.id === id), `placement ${id}`)
const atomOf = (document, id) => required(document.atoms.find((atom) => atom.id === id), `atom ${id}`)
const positionOf = (document, instance, atom) =>
  required(placementOf(document, instance).positions.find((item) => item.atom === atom), `${atom} in ${instance}`)

/**
 * The sceneCutSource reply with stored values on `instance`. The first placement (s1) also sets atoms[].xyz, which repeats
 * it; any other placement sets only its own positions.
 */
function withXyz(stored, instance = 's1') {
  const reply = structuredClone(sceneCutSource())
  for (const [atom, xyz] of Object.entries(stored)) {
    positionOf(reply.document, instance, atom).xyz = { ...xyz }
    if (instance === 's1') atomOf(reply.document, atom).xyz = { ...xyz }
  }
  return reply
}

/** Sets one atom's value on atoms[] and on the first placement, as a valid reply repeats it, to any value. */
function setFirstXyz(reply, atom, value) {
  atomOf(reply.document, atom).xyz = structuredClone(value)
  positionOf(reply.document, 's1', atom).xyz = structuredClone(value)
}

const allReply = () => withXyz(STORED)
const drawing = () => withStates(sceneCutSource()).document
/** a1 stored at 1, 2, 3 on atoms[] and on s1; a2 has none. */
const partialDrawing = () => withStates(withXyz({ a1: STORED.a1 })).document

/** Edits to the all-atoms reply that the snapshot reader must refuse: null, malformed, out-of-range or mismatched xyz. */
const REFUSED = [
  ['null on an atom', (reply) => { atomOf(reply.document, 'a1').xyz = null }],
  ['a malformed string axis on the second placement', (reply) => { positionOf(reply.document, 's2', 'a1').xyz = { x: '1', y: 0, z: 0 } }],
  ['null on the second placement', (reply) => { positionOf(reply.document, 's2', 'a1').xyz = null }],
  ['a missing z', (reply) => setFirstXyz(reply, 'a1', { x: 1, y: 2 })],
  ['a string axis', (reply) => setFirstXyz(reply, 'a1', { x: '1', y: 2, z: 3 })],
  ['an infinite axis', (reply) => setFirstXyz(reply, 'a1', { x: Infinity, y: 2, z: 3 })],
  ['z just above 10000', (reply) => setFirstXyz(reply, 'a1', { x: 1, y: 2, z: 10000.0001 })],
  ['x just below -10000', (reply) => setFirstXyz(reply, 'a1', { x: -10000.0001, y: 2, z: 3 })],
  ['an array', (reply) => setFirstXyz(reply, 'a1', [1, 2, 3])],
  ['a number', (reply) => setFirstXyz(reply, 'a1', 5)],
  ['atoms[] xyz without first-placement xyz', (reply) => { delete positionOf(reply.document, 's1', 'a1').xyz }],
  ['first-placement xyz without atoms[] xyz', (reply) => { delete atomOf(reply.document, 'a1').xyz }],
  ['a first-placement value that differs from atoms[]', (reply) => { positionOf(reply.document, 's1', 'a1').xyz.z = 4 }],
]

for (const [name, corrupt] of REFUSED) {
  test(`the snapshot reader refuses ${name}`, () => {
    const reply = allReply()
    corrupt(reply)
    assert.equal(isDocumentResponse(reply), false)
  })
}

/** Stored values the snapshot reader accepts: absent, on the bounds, partial, on the second placement only, extra keys. */
const ACCEPTED = [
  ['no stored xyz on any atom or placement', () => sceneCutSource()],
  ['xyz on every atom and the first placement, bounds inclusive', () => allReply()],
  ['xyz on one atom and the first placement only', () => withXyz({ a1: STORED.a1 })],
  ['xyz on the second placement only', () => withXyz(STORED, 's2')],
  ['an extra key beside x, y and z', () => withXyz({ a1: { ...STORED.a1, w: 9 }, a2: STORED.a2 })],
]

for (const [name, build] of ACCEPTED) {
  test(`the snapshot reader accepts ${name}`, () => {
    assert.equal(isDocumentResponse(build()), true)
  })
}

test('withStates keeps the stored values on atoms[] and on the first placement', () => {
  const { document } = withStates(allReply())
  assert.deepEqual(atomOf(document, 'a1').xyz, { x: 1, y: 2, z: 3 })
  assert.deepEqual(positionOf(document, 's1', 'a1').xyz, { x: 1, y: 2, z: 3 })
})

test('the field texts of a stored atom are its values as strings', () => {
  const { document } = withStates(allReply())
  assert.deepEqual(coordinates3dTexts(atomOf(document, 'a1').xyz), ['1', '2', '3'])
})

/** The status line counts atoms[] only, which is the first placement. */
const STATUS = [
  ['every atom stored', () => allReply(), '3D coordinates: all 2 atoms'],
  ['one of two atoms stored', () => withXyz({ a1: STORED.a1 }), '3D coordinates: 1 of 2 atoms'],
  ['no atom stored', () => sceneCutSource(), '3D coordinates: none'],
  ['only the second placement stored', () => withXyz(STORED, 's2'), '3D coordinates: none'],
]

for (const [name, build, text] of STATUS) {
  test(`the status line for ${name}`, () => {
    assert.equal(coordinates3dStatus(withStates(build()).document), text)
  })
}

test('the status line is absent when the drawing has no atoms', () => {
  assert.equal(coordinates3dStatus({ atoms: [] }), null)
})

/** Field texts the parser accepts, with the value each one gives. */
const PARSED = [
  ['10000', 10000],
  ['-10000', -10000],
  [' 1.5 ', 1.5],
  ['-.5', -0.5],
  ['+2', 2],
  ['1e3', 1000],
  ['0', 0],
]

for (const [text, value] of PARSED) {
  test(`parses ${JSON.stringify(text)} to ${value}`, () => {
    assert.equal(parseCoordinate3d(text), value)
  })
}

/** Field texts the parser refuses: blank, out of range, non-decimal, non-finite, or with a stray character. */
const REFUSED_TEXT = ['', '   ', '10000.0001', '-10000.0001', '1e5', '0x10', '0b1', 'Infinity', 'NaN', '1,5', '1a', '1e400']

for (const text of REFUSED_TEXT) {
  test(`refuses the field text ${JSON.stringify(text)}`, () => {
    assert.equal(parseCoordinate3d(text), null)
  })
}

test('three field texts give x, y and z as numbers', () => {
  assert.deepEqual(coordinates3dFromTexts(['1', '2', '3']), { x: 1, y: 2, z: 3 })
})

const NOT_COORDINATES = [
  ['a blank field', ['1', '', '3']],
  ['an out-of-range field', ['1', '2', '10000.5']],
  ['two texts', ['1', '2']],
]

for (const [name, texts] of NOT_COORDINATES) {
  test(`gives no coordinates for ${name}`, () => {
    assert.equal(coordinates3dFromTexts(texts), null)
  })
}

test('an absent value gives three empty field texts', () => {
  assert.deepEqual(coordinates3dTexts(undefined), ['', '', ''])
})

test('a stored value gives its numbers as field texts', () => {
  assert.deepEqual(coordinates3dTexts({ x: 1.5, y: -2, z: 0 }), ['1.5', '-2', '0'])
})

const EQUAL = [
  ['the same values, with -0 equal to 0', { x: 0, y: 0, z: 0 }, { x: -0, y: 0, z: 0 }, true],
  ['both absent', null, null, true],
  ['one absent', null, { x: 1, y: 2, z: 3 }, false],
  ['a differing axis', { x: 1, y: 2, z: 3 }, { x: 1, y: 2, z: 4 }, false],
]

for (const [name, left, right, expected] of EQUAL) {
  test(`coordinates3dEqual for ${name} is ${expected}`, () => {
    assert.equal(coordinates3dEqual(left, right), expected)
  })
}

test('the field error message is the exact copy', () => {
  assert.equal(COORDINATES_3D_MESSAGE, 'Enter numbers between -10000 and 10000 angstrom.')
})

test('the field description is the exact copy', () => {
  assert.equal(COORDINATES_3D_DESCRIPTION, 'Stored 3D position in angstrom. Editing the 2D drawing does not change it.')
})

test('the field labels are X, Y and Z', () => {
  assert.deepEqual(COORDINATE_3D_AXES, ['X', 'Y', 'Z'])
})

test('the single selected atom is returned as the same atom in the drawing', () => {
  const doc = drawing()
  assert.equal(soleSelectedAtom(doc, ['a1']), atomOf(doc, 'a1'))
})

/** Selections that are not exactly one atom: several ids, an unknown id, a graphic, an instance, or nothing. */
const NOT_A_SOLE_ATOM = [
  ['two atoms', ['a1', 'a2']],
  ['an atom and an unknown id', ['a1', 'b1']],
  ['an atom and a graphic', ['a1', 's6']],
  ['an unknown id alone', ['b1']],
  ['an instance alone', ['s1']],
  ['an empty selection', []],
]

for (const [name, selected] of NOT_A_SOLE_ATOM) {
  test(`no atom is returned for ${name}`, () => {
    assert.equal(soleSelectedAtom(drawing(), selected), null)
  })
}

test('the press captures the first placement, the atom and its stored value', () => {
  const doc = partialDrawing()
  assert.deepEqual(coordinates3dEdit(doc, atomOf(doc, 'a2'), { x: 4, y: 5, z: 6 }), {
    documentId: 'drawing',
    revision: 3,
    instance: 's1',
    atom: 'a2',
    stored: null,
    xyz: { x: 4, y: 5, z: 6 },
  })
})

test('applying to an atom with no stored value sends one set op on the first placement', () => {
  const doc = partialDrawing()
  const edit = coordinates3dEdit(doc, atomOf(doc, 'a2'), { x: 4, y: 5, z: 6 })
  assert.deepEqual(coordinates3dCommands(doc, edit), [
    { op: 'set_atom_coordinates_3d', instance: 's1', atoms: [{ atom: 'a2', xyz: { x: 4, y: 5, z: 6 } }] },
  ])
})

test('applying a changed value sends one set op with the new value', () => {
  const doc = partialDrawing()
  const edit = coordinates3dEdit(doc, atomOf(doc, 'a1'), { x: 1, y: 2, z: 7 })
  assert.deepEqual(coordinates3dCommands(doc, edit), [
    { op: 'set_atom_coordinates_3d', instance: 's1', atoms: [{ atom: 'a1', xyz: { x: 1, y: 2, z: 7 } }] },
  ])
})

test('applying the stored values unchanged sends nothing', () => {
  const doc = partialDrawing()
  assert.equal(coordinates3dCommands(doc, coordinates3dEdit(doc, atomOf(doc, 'a1'), { x: 1, y: 2, z: 3 })), null)
})

test('clearing a stored value sends xyz as an explicit null', () => {
  const doc = partialDrawing()
  const commands = coordinates3dCommands(doc, coordinates3dEdit(doc, atomOf(doc, 'a1'), null))
  assert.deepEqual(commands, [{ op: 'set_atom_coordinates_3d', instance: 's1', atoms: [{ atom: 'a1', xyz: null }] }])
  assert.equal(JSON.stringify(commands), '[{"op":"set_atom_coordinates_3d","instance":"s1","atoms":[{"atom":"a1","xyz":null}]}]')
})

test('clearing an atom with no stored value sends nothing', () => {
  const doc = partialDrawing()
  assert.equal(coordinates3dCommands(doc, coordinates3dEdit(doc, atomOf(doc, 'a2'), null)), null)
})

test('applying the inclusive bounds sends the values', () => {
  const doc = partialDrawing()
  assert.deepEqual(coordinates3dCommands(doc, coordinates3dEdit(doc, atomOf(doc, 'a1'), { x: -10000, y: 10000, z: 0 })), [
    { op: 'set_atom_coordinates_3d', instance: 's1', atoms: [{ atom: 'a1', xyz: { x: -10000, y: 10000, z: 0 } }] },
  ])
})

const INVALID = [
  ['an axis above 10000', { x: 10000.5, y: 0, z: 0 }],
  ['a NaN axis', { x: NaN, y: 0, z: 0 }],
  ['an infinite axis', { x: 0, y: Infinity, z: 0 }],
]

for (const [name, xyz] of INVALID) {
  test(`applying ${name} sends nothing`, () => {
    const doc = partialDrawing()
    assert.equal(coordinates3dCommands(doc, coordinates3dEdit(doc, atomOf(doc, 'a1'), xyz)), null)
  })
}

/** Changes made after the press; each one must make the captured edit send nothing. */
const LAPSED = [
  ['a stale revision', (next) => { next.revision += 1 }],
  ['a different document id', (next) => { next.id = 'other' }],
  ['a deleted atom', (next) => {
    next.atoms = next.atoms.filter((atom) => atom.id !== 'a1')
    for (const placement of next.scene.instances) placement.positions = placement.positions.filter((item) => item.atom !== 'a1')
  }],
  ['a deleted instance', (next) => {
    next.scene.instances = next.scene.instances.filter((item) => item.id !== 's1')
    next.scene.objects = next.scene.objects.filter((item) => item.id !== 's1')
    next.scene.roots = next.scene.roots.filter((id) => id !== 's1')
  }],
  ['a changed stored value', (next) => { positionOf(next, 's1', 'a1').xyz.z = 9 }],
]

for (const [name, change] of LAPSED) {
  test(`refuses the send after ${name}`, () => {
    const doc = partialDrawing()
    const captured = coordinates3dEdit(doc, atomOf(doc, 'a1'), { x: 1, y: 2, z: 7 })
    const next = structuredClone(doc)
    change(next)
    assert.equal(coordinates3dCommands(next, captured), null, name)
  })
}

test('the press is refused when the drawing has no scene', () => {
  const doc = partialDrawing()
  const noScene = structuredClone(doc)
  delete noScene.scene
  assert.equal(coordinates3dEdit(noScene, atomOf(noScene, 'a1'), { x: 1, y: 2, z: 7 }), null)
})

test('set_atom_coordinates_3d is refused on restart', () => {
  assert.equal(RESTART_REFUSED_OPS.has('set_atom_coordinates_3d'), true)
})
