// Runs every case of crates/application/tests/data/command-schema/corpus.json through ajv (JSON
// Schema 2020-12, strict) against commands.schema.json.
//
// What a pass establishes: each case's schema verdict equals its expected schema verdict (the
// case's schema override verdict when it has one, else its serde verdict), and every command of
// the schema's root oneOf has at least one accept case and one reject case without a schema
// override.
//
// What it does not establish: that the serde verdicts are right (the Rust test
// contract::corpus_tests checks those), that commands.schema.json is the generated schema (the
// golden test in contract::corpus_tests), semantic limits such as id forms or integer ranges
// (the formats double, uint, uint64 and int64 are annotations only: "int64 is a format only"),
// the web types (S4 PR4) or MCP (S4 PR3).
//
// Problems are reported by stage: a schema that does not compile, or a corpus that is not a
// non-empty array, ends the check before the cases are read, so case problems and coverage gaps
// appear only once those are fixed.

import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import Ajv2020 from 'ajv/dist/2020.js'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const DATA = path.join(ROOT, 'crates', 'application', 'tests', 'data', 'command-schema')
const CORPUS = path.join(DATA, 'corpus.json')
const SCHEMA = path.join(DATA, 'commands.schema.json')

/** The formats the command schema uses. Each is an annotation: ajv checks no value against it. */
export const SCHEMA_FORMATS = ['double', 'uint', 'uint64', 'int64']

/**
 * Compiles a JSON Schema 2020-12 document that uses the command schema (the schema itself, or the
 * MCP transaction tool's input schema that embeds it) with ajv in strict mode. Each of SCHEMA_FORMATS
 * is registered as an annotation. Any other format makes compilation throw, because strict mode
 * rejects an unknown format. Throws when the schema does not compile.
 */
export function compileSchema(schema) {
  const ajv = new Ajv2020({ strict: true, allErrors: false })
  for (const name of SCHEMA_FORMATS) {
    ajv.addFormat(name, true)
  }
  return ajv.compile(schema)
}

/**
 * Checks a parsed command schema and corpus without reading any file. Returns every problem as a
 * message, in the order found, and the counts of cases, commands and schema overrides. The
 * commands are the op consts of the schema's root oneOf variants.
 */
export function checkCorpus({ schema, cases }) {
  const problems = []
  const commands = commandsOf(schema, problems)
  let validate = null
  try {
    validate = compileSchema(schema)
  } catch (error) {
    problems.push(`the schema does not compile: ${error.message}`)
  }
  const hasCases = Array.isArray(cases) && cases.length > 0
  if (!hasCases) {
    problems.push('the corpus is not a non-empty array')
  }
  const caseList = Array.isArray(cases) ? cases : []
  const counts = {
    cases: caseList.length,
    commands: commands.length,
    overrides: caseList.filter((item) => isPlainObject(item) && has(item, 'schema')).length,
  }
  if (validate === null || !hasCases) {
    return { problems, counts }
  }

  const covered = new Map(commands.map((op) => [op, { accept: false, reject: false }]))
  for (const [index, item] of cases.entries()) {
    const parsed = parseCase(item, index, problems)
    if (parsed === null) {
      continue
    }
    const { label, value } = parsed
    const overridden = has(item, 'schema')
    const expected = overridden ? item.schema.verdict : item.serde
    if (expected !== 'accept' && expected !== 'reject') {
      const field = overridden ? 'schema.verdict' : 'serde'
      problems.push(`${label}: ${field} is ${JSON.stringify(expected)}, not "accept" or "reject"`)
      continue
    }
    const actual = validate(value) ? 'accept' : 'reject'
    if (actual !== expected) {
      problems.push(mismatchMessage(label, actual, expected, firstError(schema, value, validate.errors)))
    }
    if (!overridden) {
      markCovered(covered, value, expected)
    }
  }
  for (const op of commands) {
    const kinds = covered.get(op)
    if (!kinds.accept) {
      problems.push(`command ${op}: no accept case without a schema override`)
    }
    if (!kinds.reject) {
      problems.push(`command ${op}: no reject case without a schema override`)
    }
  }
  return { problems, counts }
}

/** The op const of each root oneOf variant, in schema order. Problems are pushed to `problems`. */
function commandsOf(schema, problems) {
  if (!Array.isArray(schema?.oneOf)) {
    problems.push('the schema has no root oneOf array')
    return []
  }
  const commands = []
  schema.oneOf.forEach((variant, index) => {
    const op = variant?.properties?.op?.const
    if (typeof op === 'string') {
      commands.push(op)
    } else {
      problems.push(`schema oneOf variant ${index}: no string properties.op.const`)
    }
  })
  return commands
}

/**
 * Whether a case sets an optional field. The Rust corpus test reads command, raw and schema as
 * `Option`s, so a field given as null is absent there; it is absent here too.
 */
function has(item, key) {
  return Object.hasOwn(item, key) && item[key] !== null
}

/**
 * The value a case's text parses to, or null after pushing its problem: no string name, not
 * exactly one of command and raw, a raw that is not a string, or text that is not JSON. Both forms
 * go through JSON.parse, which keeps the last of repeated keys; the repeated-key cases rely on it.
 */
function parseCase(item, index, problems) {
  if (!isPlainObject(item) || typeof item.name !== 'string') {
    problems.push(`case #${index + 1}: no string name`)
    return null
  }
  const label = `case ${JSON.stringify(item.name)}`
  const hasCommand = has(item, 'command')
  const hasRaw = has(item, 'raw')
  if (hasCommand === hasRaw) {
    problems.push(`${label}: needs exactly one of command and raw`)
    return null
  }
  if (hasRaw && typeof item.raw !== 'string') {
    problems.push(`${label}: raw is not a string`)
    return null
  }
  const text = hasCommand ? JSON.stringify(item.command) : item.raw
  try {
    return { label, value: JSON.parse(text) }
  } catch (error) {
    problems.push(`${label}: text is not JSON: ${error.message}`)
    return null
  }
}

/**
 * The ajv error to show for a refused value. ajv keeps the errors of every oneOf branch, so the
 * first one usually comes from variant 0 whatever the command is; an error of the variant whose op
 * const is the value's op is preferred. Null when ajv reported none.
 */
function firstError(schema, value, errors) {
  if (!Array.isArray(errors) || errors.length === 0) {
    return null
  }
  const variant = isPlainObject(value) && Array.isArray(schema?.oneOf)
    ? schema.oneOf.findIndex((candidate) => candidate?.properties?.op?.const === value.op)
    : -1
  const prefix = `#/oneOf/${variant}/`
  return (variant >= 0 && errors.find((error) => error.schemaPath.startsWith(prefix))) || errors[0]
}

/** The message for a case whose schema verdict differs from its expected verdict. */
function mismatchMessage(label, actual, expected, error) {
  const message = `${label}: the schema says ${actual}, expected ${expected}`
  if (actual !== 'reject' || error === null) {
    return message
  }
  const where = error.instancePath || '(root)'
  return `${message}; first error: ${where} ${error.message} (${error.schemaPath})`
}

/** Records the command of an unoverridden case as covered for its expected verdict. */
function markCovered(covered, value, expected) {
  if (isPlainObject(value) && covered.has(value.op)) {
    covered.get(value.op)[expected] = true
  }
}

function isPlainObject(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/** Reads and parses one JSON file. Returns its value, or the problem with the file's path. */
function readJson(file) {
  try {
    return { value: JSON.parse(readFileSync(file, 'utf8')) }
  } catch (error) {
    return { problem: `${path.relative(ROOT, file)}: ${error.message}` }
  }
}

function reportProblems(problems) {
  for (const problem of problems) {
    console.error(`- ${problem}`)
  }
  console.error(`command schema: ${problems.length} problem(s)`)
  process.exitCode = 1
}

function main() {
  const corpus = readJson(CORPUS)
  const schema = readJson(SCHEMA)
  const readProblems = [corpus.problem, schema.problem].filter((problem) => problem !== undefined)
  if (readProblems.length > 0) {
    reportProblems(readProblems)
    return
  }
  const { problems, counts } = checkCorpus({ schema: schema.value, cases: corpus.value })
  if (problems.length > 0) {
    reportProblems(problems)
    return
  }
  console.log(
    `command schema: ${counts.cases} cases, ${counts.commands} commands, ${counts.overrides} schema overrides`,
  )
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) main()
