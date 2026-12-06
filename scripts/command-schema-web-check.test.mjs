// Tests for the rules of command-schema-web-check.mjs: how a case's web verdict is read, which problems
// are reported, which diagnostics count as a refusal, and whether the real corpus agrees with the web
// Command type. Fixtures are inline; the first test reads the real corpus.

import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'

import {
  TEMP_PREFIX,
  WEB_COMMAND_PREAMBLE,
  checkWebCorpus,
  readWebCompilerOptions,
} from './command-schema-web-check.mjs'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const CORPUS = path.join(ROOT, 'crates', 'application', 'tests', 'data', 'command-schema', 'corpus.json')

const compiler = readWebCompilerOptions()

const FIXTURE_PREAMBLE = "type Command = { op: 'move'; dx: number } | { op: 'pick'; index: number }"
// Does not parse, so compiling it always reports a diagnostic. A check that compiled before it
// validated the corpus would add a problem to every test that passes it.
const BROKEN_PREAMBLE = 'export const broken: = ;'
const UNRELATED_PREAMBLE = `${FIXTURE_PREAMBLE}\nexport const unrelated: number = 'not a number'`
// Two accepts, and two refusals made by the literal itself: a missing property, and an excess
// property, which only a fresh object literal is checked for.
const AGREEING = [
  { name: 'move accept', command: { op: 'move', dx: 1 }, serde: 'accept' },
  { name: 'move missing dx', command: { op: 'move' }, serde: 'reject' },
  { name: 'pick accept', command: { op: 'pick', index: 0 }, serde: 'accept' },
  { name: 'pick extra field', command: { op: 'pick', index: 0, extra: true }, serde: 'reject' },
]
// A move the web type accepts and serde refuses.
const LOOSE_MOVE = { name: 'loose move', command: { op: 'move', dx: 1 }, serde: 'reject' }

/** Checks the given cases with a preamble (the fixture's by default) and the web's compiler options. */
function check(cases, preamble = FIXTURE_PREAMBLE) {
  return checkWebCorpus({ cases, preamble, options: compiler.options })
}

/** Reads and parses the real corpus file. */
function readCorpus() {
  return JSON.parse(readFileSync(CORPUS, 'utf8'))
}

/** Whether an optional corpus field is set; a field given as null is absent. */
function isSet(value) {
  return value !== undefined && value !== null
}

/**
 * The counts a correct check reports for a corpus, derived from its fields: a set raw excludes a
 * case, and a set web is an override. The expected values are computed here, not by the checker.
 */
function countsOf(cases) {
  const excluded = cases.filter((item) => isSet(item.raw)).length
  const overrides = cases.filter((item) => isSet(item.web)).length
  return { cases: cases.length, checked: cases.length - excluded, excluded, overrides }
}

/** The one summary line the command prints for a set of counts. */
function summaryLine({ checked, excluded, overrides }) {
  return `command web types: ${checked} cases checked, ${excluded} raw cases excluded, ${overrides} web overrides`
}

/** Asserts the problems are exactly these messages, in order. Each expected message is a pattern. */
function assertProblems(problems, messages) {
  assert.equal(problems.length, messages.length, `problems: ${JSON.stringify(problems)}`)
  messages.forEach((message, index) => assert.match(problems[index], message))
}

/** Runs fn with os.tmpdir() set to dir, which the check reads each time it makes its temporary directory. */
function withTmpdir(dir, fn) {
  const saved = process.env.TMPDIR
  process.env.TMPDIR = dir
  try {
    return fn()
  } finally {
    if (saved === undefined) {
      delete process.env.TMPDIR
    } else {
      process.env.TMPDIR = saved
    }
  }
}

test('real corpus and web Command type: no problems, and counts match the file', () => {
  assert.equal(compiler.problem, undefined)
  const cases = readCorpus()
  const { problems, counts } = checkWebCorpus({ cases, preamble: WEB_COMMAND_PREAMBLE, options: compiler.options })
  assert.deepEqual(problems, [])
  assert.deepEqual(counts, countsOf(cases))
  assert.ok(counts.excluded > 0, 'the corpus has raw cases, which the check must exclude')
  assert.ok(counts.overrides > 0, 'the corpus has web overrides, which the check must count')
})

test('fixture: fresh literals are checked for missing and excess properties', () => {
  assert.deepEqual(check(AGREEING), { problems: [], counts: { cases: 4, checked: 4, excluded: 0, overrides: 0 } })
})

const MISMATCHES = [
  {
    kind: 'the web refuses what serde accepts',
    item: { name: 'bad move', command: { op: 'move' }, serde: 'accept' },
    message: /^case "bad move": the web type says reject, expected accept; first error: TS\d+ /,
  },
  {
    kind: 'the web accepts what serde refuses',
    item: LOOSE_MOVE,
    message: /^case "loose move": the web type says accept, expected reject$/,
  },
]

for (const { kind, item, message } of MISMATCHES) {
  test(`a mismatch is one problem that names the case: ${kind}`, () => {
    assertProblems(check([...AGREEING, item]).problems, [message])
  })
}

const OVERRIDES = [
  {
    kind: 'an override replaces the serde verdict',
    item: {
      name: 'web says accept',
      command: { op: 'move', dx: 1 },
      serde: 'reject',
      web: { verdict: 'accept', why: 'x' },
    },
    overrides: 1,
  },
  {
    kind: 'a null web is absent, so serde decides',
    item: { name: 'null web', command: { op: 'move', dx: 1 }, serde: 'accept', web: null },
    overrides: 0,
  },
]

for (const { kind, item, overrides } of OVERRIDES) {
  test(`the expected verdict is the web override when present, else serde: ${kind}`, () => {
    assert.deepEqual(check([...AGREEING, item]), {
      problems: [],
      counts: { cases: 5, checked: 5, excluded: 0, overrides },
    })
  })
}

const BAD_VERDICTS = [
  {
    kind: 'serde is not a verdict',
    item: { name: 'v', command: { op: 'move', dx: 1 }, serde: 'maybe' },
    message: /^case "v": serde is "maybe", not "accept" or "reject"$/,
  },
  {
    kind: 'serde is missing',
    item: { name: 'v', command: { op: 'move', dx: 1 } },
    message: /^case "v": serde is undefined, not "accept" or "reject"$/,
  },
  {
    kind: 'web.verdict is not a verdict',
    item: { name: 'v', command: { op: 'move', dx: 1 }, serde: 'accept', web: { verdict: 'maybe', why: 'x' } },
    message: /^case "v": web\.verdict is "maybe", not "accept" or "reject"$/,
  },
  {
    kind: 'web.verdict is missing',
    item: { name: 'v', command: { op: 'move', dx: 1 }, serde: 'accept', web: { why: 'x' } },
    message: /^case "v": web\.verdict is undefined, not "accept" or "reject"$/,
  },
]

for (const { kind, item, message } of BAD_VERDICTS) {
  test(`a verdict that is neither accept nor reject is one problem: ${kind}`, () => {
    assertProblems(check([...AGREEING, item]).problems, [message])
  })
}

test('raw cases are excluded and counted, and never compiled', () => {
  // serde refuses a move that the web type would accept, so a compile of the raw text would show as a
  // mismatch.
  const raw = { name: 'raw move', raw: '{"op":"move","dx":1}', serde: 'reject' }
  const nullCommand = { name: 'raw plus null command', command: null, raw: '{}', serde: 'reject' }
  assert.deepEqual(check([...AGREEING, raw, nullCommand]), {
    problems: [],
    counts: { cases: 6, checked: 4, excluded: 2, overrides: 0 },
  })
})

test('a raw case with a web override is one problem, because the override is never used', () => {
  const item = { name: 'raw w', raw: '{}', serde: 'reject', web: { verdict: 'accept', why: 'x' } }
  assertProblems(check([...AGREEING, item]).problems, [
    /^case "raw w": a raw case is not checked by the web types, so its web override is never used$/,
  ])
})

test('a null raw is absent, so the case is checked', () => {
  const item = { name: 'null raw', command: { op: 'move', dx: 1 }, raw: null, serde: 'accept' }
  assert.deepEqual(check([...AGREEING, item]), {
    problems: [],
    counts: { cases: 5, checked: 5, excluded: 0, overrides: 0 },
  })
})

// The fifth case, numbered from one, comes after the four AGREEING cases.
const SHAPES = [
  {
    kind: 'a case without a name',
    item: { command: { op: 'move', dx: 1 }, serde: 'accept' },
    message: /^case #5: no string name$/,
  },
  {
    kind: 'a case that is not an object',
    item: 'move',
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
    // The Rust corpus test reads command as an Option, so a null command is no command.
    kind: 'a null command and no raw',
    item: { name: 'null command', command: null, serde: 'reject' },
    message: /^case "null command": needs exactly one of command and raw$/,
  },
]

for (const { kind, item, message } of SHAPES) {
  test(`case shape: ${kind} is one problem`, () => {
    assertProblems(check([...AGREEING, item]).problems, [message])
  })
}

const NOT_NON_EMPTY_ARRAYS = [
  { kind: 'an empty array', cases: [] },
  { kind: 'an object', cases: {} },
  { kind: 'null', cases: null },
]

for (const { kind, cases } of NOT_NON_EMPTY_ARRAYS) {
  test(`a corpus that is ${kind} is one problem, and nothing is compiled`, () => {
    const { problems, counts } = check(cases, BROKEN_PREAMBLE)
    assertProblems(problems, [/^the corpus is not a non-empty array$/])
    assert.deepEqual(counts, { cases: 0, checked: 0, excluded: 0, overrides: 0 })
  })
}

test('a corpus with no checked case is one problem, and nothing is compiled', () => {
  const { problems, counts } = check([{ name: 'only raw', raw: '{}', serde: 'reject' }], BROKEN_PREAMBLE)
  assertProblems(problems, [/^no case is checked by the web types$/])
  assert.deepEqual(counts, { cases: 1, checked: 0, excluded: 1, overrides: 0 })
})

test('an unrelated error is not a refusal, and is a problem of its own', () => {
  assertProblems(check([...AGREEING, LOOSE_MOVE], UNRELATED_PREAMBLE).problems, [
    /^case "loose move": the web type says accept, expected reject$/,
    /^generated source line 2: TS2322 /,
  ])
})

test('an unrelated error fails a run whose cases all agree', () => {
  assertProblems(check(AGREEING, UNRELATED_PREAMBLE).problems, [/^generated source line 2: TS2322 /])
})

test('an error on the type annotation is not a refusal', () => {
  // With Command unresolved, the annotation's error is outside every case's name and value.
  assertProblems(check([LOOSE_MOVE], "export type Other = { op: 'move' }").problems, [
    /^case "loose move": the web type says accept, expected reject$/,
    /^generated source line 2: TS2304 /,
  ])
})

test('the temporary directory is removed before the check returns', () => {
  // The check makes its temporary directory under os.tmpdir(), so the test points that at a scratch
  // directory of its own: no other run can add to the listing.
  const scratch = mkdtempSync(path.join(os.tmpdir(), 'command-web-scratch-'))
  try {
    const { problems } = withTmpdir(scratch, () => check(AGREEING))
    assert.deepEqual(problems, [])
    assert.deepEqual(readdirSync(scratch).filter((name) => name.startsWith(TEMP_PREFIX)), [])
  } finally {
    rmSync(scratch, { recursive: true, force: true })
  }
})

test('the CLI prints one summary line and exits 0 on the real corpus', () => {
  const script = path.join(ROOT, 'scripts', 'command-schema-web-check.mjs')
  const result = spawnSync(process.execPath, [script], { encoding: 'utf8' })
  assert.equal(result.status, 0)
  assert.equal(result.stderr, '')
  const lines = result.stdout.trimEnd().split('\n')
  assert.equal(lines.length, 1)
  assert.equal(lines[0], summaryLine(countsOf(readCorpus())))
})
