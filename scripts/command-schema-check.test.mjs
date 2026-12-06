// Tests for the rules of command-schema-check.mjs: how a case's verdict is read, which problems are
// reported, which formats compile, and which commands are covered. Fixtures are inline; the first
// test reads the real corpus and schema.

import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'

import { SCHEMA_FORMATS, checkCorpus, compileSchema } from './command-schema-check.mjs'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const DATA = path.join(ROOT, 'crates', 'application', 'tests', 'data', 'command-schema')

const FIXTURE_SCHEMA = {
  $schema: 'https://json-schema.org/draft/2020-12/schema',
  oneOf: [
    {
      type: 'object',
      properties: { op: { type: 'string', const: 'move' }, dx: { type: 'number', format: 'double' } },
      required: ['op', 'dx'],
      additionalProperties: false,
    },
    {
      type: 'object',
      properties: { op: { type: 'string', const: 'pick' }, index: { type: 'integer', format: 'uint', minimum: 0 } },
      required: ['op', 'index'],
      additionalProperties: false,
    },
  ],
}

const DROP_VARIANT = {
  type: 'object',
  properties: { op: { type: 'string', const: 'drop' } },
  required: ['op'],
  additionalProperties: false,
}

// One accept and one reject for each command of FIXTURE_SCHEMA, none with a schema override.
const COVERING = [
  { name: 'move accept', command: { op: 'move', dx: 1 }, serde: 'accept' },
  { name: 'move reject', command: { op: 'move' }, serde: 'reject' },
  { name: 'pick accept', command: { op: 'pick', index: 0 }, serde: 'accept' },
  { name: 'pick reject', command: { op: 'pick' }, serde: 'reject' },
]

/** Checks COVERING followed by the extra cases against FIXTURE_SCHEMA. */
function checkCovering(extraCases) {
  return checkCorpus({ schema: FIXTURE_SCHEMA, cases: [...COVERING, ...extraCases] })
}

test('real corpus and schema: no problems, and counts match the files', () => {
  const schema = JSON.parse(readFileSync(path.join(DATA, 'commands.schema.json'), 'utf8'))
  const cases = JSON.parse(readFileSync(path.join(DATA, 'corpus.json'), 'utf8'))
  const { problems, counts } = checkCorpus({ schema, cases })
  assert.deepEqual(problems, [])
  assert.equal(counts.cases, cases.length)
  assert.equal(counts.commands, schema.oneOf.length)
  // The checker counts a null schema as no override, as the Rust corpus test does.
  assert.equal(counts.overrides, cases.filter((item) => item.schema !== undefined && item.schema !== null).length)
})

test('fixture with an accept and a reject per command: no problems and exact counts', () => {
  assert.deepEqual(checkCovering([]), { problems: [], counts: { cases: 4, commands: 2, overrides: 0 } })
})

const MISMATCHES = [
  {
    kind: 'accept expected, schema rejects',
    item: { name: 'bad move', command: { op: 'move' }, serde: 'accept' },
    message: /^case "bad move": the schema says reject, expected accept; first error: .*must have required property 'dx'/,
  },
  {
    kind: 'reject expected, schema accepts',
    item: { name: 'bad pick', command: { op: 'pick', index: 1 }, serde: 'reject' },
    message: /^case "bad pick": the schema says accept, expected reject$/,
  },
  {
    // ajv also reports the move variant's errors; the one shown is from the pick variant.
    kind: 'accept expected for the second command, schema rejects',
    item: { name: 'bad pick index', command: { op: 'pick', index: -1 }, serde: 'accept' },
    message: /^case "bad pick index": the schema says reject, expected accept; first error: \/index must be >= 0 \(#\/oneOf\/1\//,
  },
  {
    kind: 'a serde verdict that is neither accept nor reject',
    item: { name: 'odd verdict', command: { op: 'move', dx: 1 }, serde: 'accepted' },
    message: /^case "odd verdict": serde is "accepted", not "accept" or "reject"$/,
  },
  {
    kind: 'an override without a verdict',
    item: { name: 'odd override', command: { op: 'move', dx: 1 }, serde: 'accept', schema: { why: 'x' } },
    message: /^case "odd override": schema.verdict is undefined, not "accept" or "reject"$/,
  },
]

for (const { kind, item, message } of MISMATCHES) {
  test(`verdict mismatch is one problem naming the case: ${kind}`, () => {
    const { problems } = checkCovering([item])
    assert.equal(problems.length, 1)
    assert.match(problems[0], message)
  })
}

test('schema override is the expected verdict: an accept override passes where serde rejects', () => {
  // JSON.parse reads 1.0 as the integer 1, which the integer schema accepts.
  const item = {
    name: 'float index',
    raw: '{"op":"pick","index":1.0}',
    serde: 'reject',
    schema: { verdict: 'accept', why: 'fixture' },
  }
  const { problems, counts } = checkCovering([item])
  assert.deepEqual(problems, [])
  assert.equal(counts.overrides, 1)
})

test('schema override is the expected verdict: a reject override is a problem when the schema accepts', () => {
  const item = {
    name: 'float index',
    raw: '{"op":"pick","index":1.0}',
    serde: 'reject',
    schema: { verdict: 'reject', why: 'fixture' },
  }
  assert.deepEqual(checkCovering([item]).problems, ['case "float index": the schema says accept, expected reject'])
})

test('coverage: a schema override does not count toward its command', () => {
  // The overridden reject would be pick's only reject, so without the rule pick would be covered.
  const overridden = {
    name: 'pick override',
    command: { op: 'pick' },
    serde: 'accept',
    schema: { verdict: 'reject', why: 'fixture' },
  }
  const cases = [...COVERING.slice(0, 3), overridden]
  assert.deepEqual(checkCorpus({ schema: FIXTURE_SCHEMA, cases }).problems, [
    'command pick: no reject case without a schema override',
  ])
})

test('repeated keys in raw: the last value decides the verdict', () => {
  // JSON.parse keeps the last of repeated keys, so the earlier "x" is ignored.
  const item = { name: 'repeat', raw: '{"op":"pick","index":"x","index":2}', serde: 'accept' }
  assert.deepEqual(checkCovering([item]).problems, [])
})

test('repeated keys in raw: a last value that the schema refuses is a mismatch', () => {
  const item = { name: 'repeat', raw: '{"op":"pick","index":2,"index":"x"}', serde: 'accept' }
  const { problems } = checkCovering([item])
  assert.equal(problems.length, 1)
  assert.match(problems[0], /^case "repeat": the schema says reject, expected accept; first error: /)
})

const MALFORMED = [
  {
    // Appended after the four COVERING cases, so it is the fifth case, numbered from 1.
    kind: 'a case without a name',
    item: { command: { op: 'move', dx: 1 }, serde: 'accept' },
    message: /^case #5: no string name$/,
  },
  {
    kind: 'a case with both command and raw',
    item: { name: 'both', command: { op: 'move', dx: 1 }, raw: '{}', serde: 'accept' },
    message: /^case "both": needs exactly one of command and raw$/,
  },
  {
    kind: 'a case with neither command nor raw',
    item: { name: 'neither', serde: 'accept' },
    message: /^case "neither": needs exactly one of command and raw$/,
  },
  {
    kind: 'a raw that is not JSON',
    item: { name: 'bad raw', raw: '{', serde: 'reject' },
    message: /^case "bad raw": text is not JSON: /,
  },
  {
    // The Rust corpus test reads command as an Option, so a null command is no command there.
    kind: 'a null command and no raw',
    item: { name: 'null command', command: null, serde: 'reject' },
    message: /^case "null command": needs exactly one of command and raw$/,
  },
]

test('null fields are absent, as the Rust corpus test reads them', () => {
  const nullCommandWithRaw = { name: 'null command, raw', command: null, raw: '{"op":"move","dx":2}', serde: 'accept' }
  const nullSchema = { name: 'null schema', command: { op: 'move' }, serde: 'reject', schema: null }
  const { problems, counts } = checkCovering([nullCommandWithRaw, nullSchema])
  assert.deepEqual(problems, [])
  assert.equal(counts.overrides, 0)
})

for (const { kind, item, message } of MALFORMED) {
  test(`case shape: ${kind} is one problem`, () => {
    const { problems } = checkCovering([item])
    assert.equal(problems.length, 1)
    assert.match(problems[0], message)
  })
}

const NOT_NON_EMPTY_ARRAYS = [
  { kind: 'an empty array', cases: [] },
  { kind: 'an object', cases: {} },
  { kind: 'null', cases: null },
]

for (const { kind, cases } of NOT_NON_EMPTY_ARRAYS) {
  test(`corpus that is ${kind} is a problem`, () => {
    assert.deepEqual(checkCorpus({ schema: FIXTURE_SCHEMA, cases }).problems, [
      'the corpus is not a non-empty array',
    ])
  })
}

test('formats: the schema formats are exactly the four annotation formats', () => {
  assert.deepEqual(SCHEMA_FORMATS, ['double', 'uint', 'uint64', 'int64'])
})

for (const format of SCHEMA_FORMATS) {
  test(`formats: ${format} is annotation only, so large and negative integers pass`, () => {
    const validate = compileSchema({ type: 'integer', format })
    assert.equal(validate(3000000000), true)
    assert.equal(validate(-1), true)
  })
}

test('formats: an unknown format fails compilation', () => {
  assert.throws(() => compileSchema({ type: 'string', format: 'date-time' }), /unknown format "date-time"/)
})

test('formats: a schema that does not compile is one problem', () => {
  const schema = structuredClone(FIXTURE_SCHEMA)
  schema.oneOf[0].properties.dx.format = 'date-time'
  const { problems } = checkCorpus({ schema, cases: COVERING })
  assert.equal(problems.length, 1)
  assert.match(problems[0], /^the schema does not compile: unknown format "date-time"/)
})

test('coverage: commands come from the root oneOf, and an array value covers no command', () => {
  const schema = { ...FIXTURE_SCHEMA, oneOf: [...FIXTURE_SCHEMA.oneOf, DROP_VARIANT] }
  const item = { name: 'array value', command: ['drop'], serde: 'reject' }
  const { problems, counts } = checkCorpus({ schema, cases: [...COVERING, item] })
  assert.equal(counts.commands, 3)
  assert.deepEqual(problems, [
    'command drop: no accept case without a schema override',
    'command drop: no reject case without a schema override',
  ])
})

// A broken schema shape is reported first; the cases are still validated against it, so their
// mismatches follow it.
test('schema shape: a schema without a root oneOf has no commands and says so', () => {
  const { problems, counts } = checkCorpus({ schema: { type: 'object' }, cases: COVERING })
  assert.equal(counts.commands, 0)
  assert.equal(problems[0], 'the schema has no root oneOf array')
})

test('schema shape: a variant without a string op const is a problem and adds no command', () => {
  const schema = { ...FIXTURE_SCHEMA, oneOf: [...FIXTURE_SCHEMA.oneOf, { type: 'object', properties: { op: { type: 'string' } } }] }
  const { problems, counts } = checkCorpus({ schema, cases: COVERING })
  assert.equal(counts.commands, 2)
  assert.equal(problems[0], 'schema oneOf variant 2: no string properties.op.const')
})
