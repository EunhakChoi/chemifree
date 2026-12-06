// Checks every corpus case of crates/application/tests/data/command-schema/corpus.json against the
// web's exported Command type (apps/web/src/lib/document-contract/editing.ts) with the TypeScript
// compiler, under the compiler options of apps/web/tsconfig.app.json.
//
// What a pass establishes: for each checked case, the web type accepts the case's value, assigned
// as a fresh object literal (so the excess-property check applies), exactly when the case's
// expected web verdict is accept. The expected web verdict is the case's web override verdict when
// it has one, else its serde verdict. A case counts as refused only by a diagnostic on its own
// variable name or value; every other diagnostic is a problem of its own, so an unrelated error
// cannot pass for a refusal and fails a run whose cases all agree.
//
// Raw cases are excluded by rule and counted: a raw case's subject is its text (a repeated key, 1.0,
// 5e0, -0, a number above the u64 range), which a value the web builds and sends with JSON.stringify
// cannot carry. The rule is by case shape, so a raw case whose text a value could carry (one plain
// index) is excluded too; its command has plain cases.
//
// What it does not establish: that the serde verdicts are right (contract::corpus_tests), the
// schema (command-schema-check.mjs), the web's reply guards (S4 decision D8), or why a type refuses
// a value: verdicts are compared, not the errors behind them.

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const CORPUS = path.join(ROOT, 'crates', 'application', 'tests', 'data', 'command-schema', 'corpus.json')
const WEB_TSCONFIG = path.join(ROOT, 'apps', 'web', 'tsconfig.app.json')

// The compiler the web app's `npm run typecheck` uses, resolved from the web workspace.
const ts = createRequire(path.join(ROOT, 'apps', 'web', 'package.json'))('typescript')

/** The start of the generated source in a real run: the web's exported Command type. */
export const WEB_COMMAND_PREAMBLE = "import type { Command } from '@/lib/document-contract/editing'"

/** The prefix of the temporary directory that holds the generated source during a check. */
export const TEMP_PREFIX = 'chemifree-command-web-'

/**
 * Reads the compiler options of the web app's tsconfig the way its typecheck reads them. Returns
 * `{ options }`; the options keep configFilePath, which anchors the `types` entry at the web app.
 * Returns `{ problem }` when the file cannot be read or its parse reports an error.
 */
export function readWebCompilerOptions() {
  const where = path.relative(ROOT, WEB_TSCONFIG)
  try {
    const parsed = ts.getParsedCommandLineOfConfigFile(WEB_TSCONFIG, undefined, {
      ...ts.sys,
      onUnRecoverableConfigFileDiagnostic: (diagnostic) => {
        throw new Error(messageOf(diagnostic))
      },
    })
    if (parsed === undefined) {
      return { problem: `${where}: could not be read` }
    }
    if (parsed.errors.length > 0) {
      return { problem: `${where}: ${parsed.errors.map(messageOf).join('; ')}` }
    }
    return { options: parsed.options }
  } catch (error) {
    return { problem: `${where}: ${error.message}` }
  }
}

/**
 * Compiles the non-raw cases of a parsed corpus, each as a fresh `Command` literal, and compares
 * whether the web type refuses each one with its expected web verdict. Returns every problem as a
 * message, in the order found, and the counts of cases, checked cases, excluded raw cases and web
 * overrides. Nothing is compiled when the corpus is not a non-empty array or no case is checked.
 */
export function checkWebCorpus({ cases, preamble, options }) {
  const problems = []
  const caseList = Array.isArray(cases) ? cases : []
  const counts = { cases: caseList.length, checked: 0, excluded: 0, overrides: 0 }
  if (caseList.length === 0) {
    problems.push('the corpus is not a non-empty array')
    return { problems, counts }
  }
  const checked = []
  for (const [index, item] of caseList.entries()) {
    const entry = readCase(item, index, problems)
    if (entry === null) {
      continue
    }
    if (entry.raw) {
      counts.excluded += 1
      continue
    }
    if (entry.overridden) {
      counts.overrides += 1
    }
    checked.push(entry)
  }
  counts.checked = checked.length
  if (checked.length === 0) {
    problems.push('no case is checked by the web types')
    return { problems, counts }
  }

  const { source, spans } = renderSource(preamble, checked)
  const { sourceFile, diagnostics } = compile(source, options)
  const refusals = checked.map(() => [])
  const unattributed = []
  for (const diagnostic of diagnostics) {
    const owner = ownerOf(diagnostic, sourceFile, spans)
    if (owner >= 0) {
      refusals[owner].push(diagnostic)
    } else {
      unattributed.push(unattributedMessage(diagnostic, sourceFile))
    }
  }
  checked.forEach((entry, k) => {
    const actual = refusals[k].length > 0 ? 'reject' : 'accept'
    if (actual !== entry.expected) {
      problems.push(mismatchMessage(entry.label, actual, entry.expected, refusals[k][0]))
    }
  })
  problems.push(...unattributed)
  return { problems, counts }
}

/**
 * Reads one corpus case for the web check. Returns null after pushing its problem; `{ raw: true }`
 * for a raw case, which is excluded and never compiled; otherwise the case's label, the value a
 * fresh literal would carry, its expected web verdict and whether that verdict is an override.
 */
function readCase(item, index, problems) {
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
  if (hasRaw) {
    if (has(item, 'web')) {
      problems.push(`${label}: a raw case is not checked by the web types, so its web override is never used`)
      return null
    }
    return { raw: true }
  }
  const overridden = has(item, 'web')
  const expected = overridden ? item.web?.verdict : item.serde
  if (expected !== 'accept' && expected !== 'reject') {
    const field = overridden ? 'web.verdict' : 'serde'
    problems.push(`${label}: ${field} is ${JSON.stringify(expected)}, not "accept" or "reject"`)
    return null
  }
  return { raw: false, label, value: item.command, expected, overridden }
}

/**
 * The generated source, and for each checked case the half-open spans of its variable name and of
 * its value in that source. Each case is one statement, `export const c<k>: Command = <value>`, with
 * the value written as JSON.stringify gives it: a fresh literal, never a variable, spread, call or
 * assertion. The `Command` annotation lies outside both spans on purpose. `export` keeps
 * noUnusedLocals quiet.
 */
function renderSource(preamble, entries) {
  let source = `${preamble}\n`
  const spans = entries.map((entry, k) => {
    const name = `c${k}`
    const head = `export const ${name}: Command = `
    const nameStart = source.length + 'export const '.length
    const valueStart = source.length + head.length
    const literal = JSON.stringify(entry.value)
    source += `${head}${literal}\n`
    return { name: [nameStart, nameStart + name.length], value: [valueStart, valueStart + literal.length] }
  })
  return { source, spans }
}

/**
 * Compiles the generated source as a program of its own with the given options. The source is
 * written to a fresh temporary directory that is removed before this returns. Returns the program's
 * file for the generated source and every diagnostic of the program: option, syntactic, global and
 * semantic ones.
 */
function compile(source, options) {
  const dir = mkdtempSync(path.join(os.tmpdir(), TEMP_PREFIX))
  try {
    const file = path.join(dir, 'commands.ts')
    writeFileSync(file, source)
    const program = ts.createProgram({ rootNames: [file], options })
    return { sourceFile: program.getSourceFile(file), diagnostics: ts.getPreEmitDiagnostics(program) }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

/**
 * The index of the checked case a diagnostic belongs to: a diagnostic in the generated source that
 * starts inside that case's variable name or value. Returns -1 for every other diagnostic.
 */
function ownerOf(diagnostic, sourceFile, spans) {
  if (diagnostic.file !== sourceFile || diagnostic.start === undefined) {
    return -1
  }
  const position = diagnostic.start
  return spans.findIndex((span) => within(span.name, position) || within(span.value, position))
}

/** Whether a position lies in a half-open span `[start, end)`. */
function within([start, end], position) {
  return position >= start && position < end
}

/** The full text of a diagnostic, with its chained messages joined by spaces. */
function messageOf(diagnostic) {
  return ts.flattenDiagnosticMessageText(diagnostic.messageText, ' ')
}

/**
 * The first line of a diagnostic's message. A chain of nested messages can be very long, so only
 * its top message is shown next to a refusal.
 */
function topMessage(diagnostic) {
  return typeof diagnostic.messageText === 'string' ? diagnostic.messageText : diagnostic.messageText.messageText
}

/** The message for a case whose refusal differs from its expected web verdict. */
function mismatchMessage(label, actual, expected, diagnostic) {
  const message = `${label}: the web type says ${actual}, expected ${expected}`
  if (actual !== 'reject' || diagnostic === undefined) {
    return message
  }
  return `${message}; first error: TS${diagnostic.code} ${topMessage(diagnostic)}`
}

/** The message for a diagnostic that belongs to no case: where it is, its code and its text. */
function unattributedMessage(diagnostic, sourceFile) {
  return `${locate(diagnostic, sourceFile)}: TS${diagnostic.code} ${messageOf(diagnostic)}`
}

/** Where a diagnostic is: in the compiler, or in a line of the generated source or of another file. */
function locate(diagnostic, sourceFile) {
  if (!diagnostic.file) {
    return 'compiler'
  }
  const isGenerated = diagnostic.file === sourceFile
  const file = isGenerated ? 'generated source' : path.relative(ROOT, diagnostic.file.fileName)
  if (diagnostic.start === undefined) {
    return file
  }
  const line = diagnostic.file.getLineAndCharacterOfPosition(diagnostic.start).line + 1
  return isGenerated ? `${file} line ${line}` : `${file}:${line}`
}

/**
 * Whether a case sets an optional field. A field given as null is absent, the same rule as
 * command-schema-check.mjs and the Rust corpus test, which reads command, raw, schema and web as
 * Options.
 */
function has(item, key) {
  return Object.hasOwn(item, key) && item[key] !== null
}

/** Whether a parsed JSON value is an object that is not an array. */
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

/** Prints each problem to stderr, then the count, and sets a failing exit code. */
function reportProblems(problems) {
  for (const problem of problems) {
    console.error(`- ${problem}`)
  }
  console.error(`command web types: ${problems.length} problem(s)`)
  process.exitCode = 1
}

/** Runs the check on the corpus with the web's compiler options and prints its summary on success. */
function main() {
  const corpus = readJson(CORPUS)
  const compiler = readWebCompilerOptions()
  const readProblems = [corpus.problem, compiler.problem].filter((problem) => problem !== undefined)
  if (readProblems.length > 0) {
    reportProblems(readProblems)
    return
  }
  const { problems, counts } = checkWebCorpus({
    cases: corpus.value,
    preamble: WEB_COMMAND_PREAMBLE,
    options: compiler.options,
  })
  if (problems.length > 0) {
    reportProblems(problems)
    return
  }
  console.log(
    `command web types: ${counts.checked} cases checked, ${counts.excluded} raw cases excluded, ${counts.overrides} web overrides`,
  )
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) main()
