// Tests for the main rules of traceability-check.mjs (not every rule has one). Most mutate
// the real inputs in memory so that one rule is broken, and expect that rule's message.

import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { test } from 'node:test'

import {
  ROOT,
  TOTALS_DOCS,
  casePathProblem,
  checkInputs,
  deriveStatus,
  loadInputs,
  operationCatalogIds,
  readOperationCatalog,
  reachableScripts,
  rootFrom,
  totalsLine,
} from './traceability-check.mjs'

const loaded = loadInputs(ROOT, {})

const HANDOFF = 'docs/HANDOFF.ko.md'
// The wording of the handoff sentence, written out here so that the fixture pins the document's text.
const PARTIAL_PHRASE = '이 커밋 기준 partial 요구사항은 '

/** The real inputs, made independent of a fresh run and of the documents' current text. */
function base() {
  const inputs = structuredClone(loaded)
  inputs.fresh = { text: inputs.record.text }
  syncDocs(inputs)
  return inputs
}

function syncDocs(inputs) {
  for (const doc of TOTALS_DOCS) inputs.docs[doc] = { text: `intro\n${totalsLine(inputs)}\n` }
  setHandoff(inputs, partialSentence(partialIds(inputs)))
}

/** Sets the handoff to its totals line followed by the given lines. */
function setHandoff(inputs, ...lines) {
  const body = lines.map((line) => `${line}\n`).join('')
  inputs.docs[HANDOFF] = { text: `intro\n${totalsLine(inputs)}\n${body}` }
}

/** The ids of the partial requirements, in registry order. */
function partialIds(inputs) {
  return inputs.requirements.value.requirements.filter((item) => item.status === 'partial').map((item) => item.id)
}

/** A handoff sentence whose partial list is the given ids, as docs/HANDOFF.ko.md writes it. */
function partialSentence(ids) {
  return `${PARTIAL_PHRASE}${ids.join(', ')}이고 나머지는 not_implemented다.`
}

function requirement(inputs, id) {
  const found = inputs.requirements.value.requirements.find((item) => item.id === id)
  assert.ok(found, `requirement ${id} exists`)
  return found
}

function part(inputs, id) {
  const [rid] = id.split('.')
  const found = requirement(inputs, rid).parts.find((item) => item.id === id)
  assert.ok(found, `part ${id} exists`)
  return found
}

function record(inputs) {
  return JSON.parse(inputs.record.text)
}

function setRecord(inputs, value) {
  inputs.record = { text: `${JSON.stringify(value, null, 2)}\n` }
  inputs.fresh = { text: inputs.record.text }
  syncDocs(inputs)
}

/** Adds a valid pending case without depending on the product suite having one. */
function addPendingCase(inputs) {
  const path = 'cases/synthetic-pending.json'
  const sha256 = 'a'.repeat(64)
  const value = {
    id: 'synthetic-pending',
    title: 'Synthetic pending case',
    requirements: ['OPS-01'],
    axis: 'graph',
    kind: 'accept',
    pending: { followup: 'P22', reason: 'Synthetic test fixture' },
  }
  inputs.suite.value.cases.push(path)
  inputs.cases.push({ path, sha256, value, error: null })
  const next = record(inputs)
  next.results.push({
    id: value.id,
    title: value.title,
    requirements: value.requirements,
    axis: value.axis,
    kind: value.kind,
    outcome: 'not_run',
    pending: value.pending,
    failure: null,
    case_sha256: sha256,
  })
  next.counts.total.not_run += 1
  next.counts.accept.not_run += 1
  setRecord(inputs, next)
  assert.deepEqual(checkInputs(inputs), [], 'synthetic pending baseline is valid')
  return value
}

function expectProblem(inputs, pattern) {
  const errors = checkInputs(inputs)
  assert.ok(
    errors.some((error) => pattern.test(error)),
    `expected a problem matching ${pattern}, got:\n${errors.join('\n') || '(none)'}`,
  )
}

test('the repository inputs pass', () => {
  assert.deepEqual(checkInputs(base()), [])
})

test('status derivation follows the stated rule', () => {
  const cases = [
    [['intentionally_rejected'], 'intentionally_rejected'],
    [['implemented', 'intentionally_rejected'], 'implemented'],
    [['implemented', 'not_implemented'], 'partial'],
    [['partial'], 'partial'],
    [['unverified', 'not_implemented'], 'unverified'],
    [['not_implemented', 'intentionally_rejected'], 'not_implemented'],
    [[], null],
  ]
  for (const [statuses, expected] of cases) {
    assert.equal(deriveStatus(statuses), expected, JSON.stringify(statuses))
  }
})

test('a requirement status must equal the derived status', () => {
  const inputs = base()
  requirement(inputs, 'OPS-02').status = 'implemented'
  expectProblem(inputs, /OPS-02: status implemented differs from partial/)
})

test('unknown requirement fields are refused', () => {
  const inputs = base()
  requirement(inputs, 'OPS-02').verified = true
  expectProblem(inputs, /OPS-02: unknown field verified/)
})

test('a requirement without parts is refused', () => {
  const inputs = base()
  requirement(inputs, 'CHEM-01').parts = []
  expectProblem(inputs, /CHEM-01: has no parts/)
})

test('catalog_operations names are operation ids of the catalog', () => {
  const inputs = base()
  requirement(inputs, 'OPS-01').catalog_operations = ['chem.nonexistent']
  expectProblem(inputs, /^OPS-01: catalog operation chem\.nonexistent is not in crates\/domain\/src\/operation\.rs$/)
})

test('catalog_operations must be a non-empty list of names', () => {
  for (const value of ['chem.stereo', [], ['chem.stereo', 1], null]) {
    const inputs = base()
    requirement(inputs, 'OPS-01').catalog_operations = value
    expectProblem(inputs, /^OPS-01: catalog_operations must be a non-empty list of names$/)
  }
})

test('catalog_operations lists each name once', () => {
  const inputs = base()
  requirement(inputs, 'OPS-01').catalog_operations = ['chem.cip', 'chem.cip']
  expectProblem(inputs, /^OPS-01: catalog_operations repeats chem\.cip$/)
})

test('a name is an operation or a catalog operation, not both', () => {
  const inputs = base()
  requirement(inputs, 'CHEM-01').catalog_operations = ['chem.properties']
  expectProblem(inputs, /^CHEM-01: chem\.properties is in both operations and catalog_operations$/)
})

test('the operation catalog is the as_str arms of impl OperationId', () => {
  const operationImpl = `impl OperationId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DocumentCreate => "document.create",
            Self::ChemStereo => "chem.stereo"
        }
    }
}
`
  const executionImpl = `impl Execution {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Executable => "executable",
        }
    }
}
`
  assert.deepEqual(operationCatalogIds(`${operationImpl}\n${executionImpl}`), ['document.create', 'chem.stereo'])
  assert.deepEqual(operationCatalogIds(executionImpl), [])
  assert.deepEqual(operationCatalogIds(`impl OperationId {\n}\n\n${executionImpl}`), [])
  // A closing brace of as_str or of the impl at another indent still ends it, so the next impl's
  // strings are never read as operation ids.
  const tabbed = operationImpl.replace('\n    }\n}', '\n\t}\n}')
  assert.deepEqual(operationCatalogIds(`${tabbed}\n${executionImpl}`), ['document.create', 'chem.stereo'])
  const unclosed = operationImpl.replace('\n    }\n}\n', '\n')
  assert.deepEqual(operationCatalogIds(`${unclosed}\n${executionImpl}`), ['document.create', 'chem.stereo'])
})

test('the operation catalog file must be readable and name operation ids', () => {
  const dir = mkdtempSync(path.join(tmpdir(), 'chemifree-catalog-'))
  try {
    const file = path.join(dir, 'operation.rs')
    assert.match(readOperationCatalog(file).error, /ENOENT/)
    writeFileSync(file, 'impl Execution {}\n')
    assert.deepEqual(readOperationCatalog(file), { error: 'no operation ids were found in impl OperationId' })
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
  const unreadable = base()
  unreadable.operationCatalog = { error: 'ENOENT' }
  expectProblem(unreadable, /^crates\/domain\/src\/operation\.rs: ENOENT$/)
})

test('exactly one catch-all part', () => {
  const none = base()
  delete part(none, 'CHEM-01.rest').catch_all
  expectProblem(none, /CHEM-01: needs exactly one catch-all part, found 0/)
  const two = base()
  part(two, 'MODEL-02.2').catch_all = true
  expectProblem(two, /MODEL-02: needs exactly one catch-all part, found 2/)
})

test('a catch-all part is only not_implemented or unverified', () => {
  const inputs = base()
  const rest = part(inputs, 'OPS-01.rest')
  rest.status = 'intentionally_rejected'
  rest.reason = 'out of scope'
  rest.followups = []
  expectProblem(inputs, /OPS-01 part OPS-01.rest: a catch-all part can only be/)
})

test('a rejected part needs a reason', () => {
  const inputs = base()
  const target = part(inputs, 'MODEL-02.2')
  target.status = 'intentionally_rejected'
  requirement(inputs, 'MODEL-02').status = 'partial'
  expectProblem(inputs, /MODEL-02.2: a rejected part needs a reason/)
})

test('an implemented part needs an implementation path', () => {
  const inputs = base()
  part(inputs, 'OPS-01.1').implementation = []
  expectProblem(inputs, /OPS-01.1: an implemented part needs an implementation path/)
})

test('implementation paths must exist', () => {
  const inputs = base()
  part(inputs, 'OPS-01.1').implementation = ['crates/domain/src/missing.rs']
  expectProblem(inputs, /implementation path crates\/domain\/src\/missing.rs does not exist/)
})

test('an implemented part needs evidence that executes', () => {
  const inputs = base()
  part(inputs, 'OPS-01.1').evidence = []
  expectProblem(inputs, /OPS-01.1: an implemented part needs evidence that executes/)
})

test('a pending case is not executing evidence', () => {
  const inputs = base()
  // A pending case cited by an implemented part of a requirement the case names. The part is
  // made implemented here: the repository need not hold such a pair.
  const pending = addPendingCase(inputs)
  const [cited] = requirement(inputs, pending.requirements[0]).parts
  Object.assign(cited, { status: 'implemented', evidence: [`case:${pending.id}`], followups: [] })
  expectProblem(inputs, new RegExp(`evidence case:${pending.id} did not pass in the recorded run`))
})

test('case evidence must name the owning requirement', () => {
  const inputs = base()
  part(inputs, 'OPS-01.1').evidence = ['case:request-id-replay']
  expectProblem(inputs, /evidence case:request-id-replay is a case that does not name OPS-01/)
})

test('case evidence must name a suite case', () => {
  const inputs = base()
  part(inputs, 'OPS-01.1').evidence = ['case:no-such-case']
  expectProblem(inputs, /evidence case:no-such-case names no suite case/)
})

test('check evidence must be a script npm run check invokes', () => {
  const inputs = base()
  part(inputs, 'OPS-01.1').evidence = ['check:test:browser']
  expectProblem(inputs, /evidence check:test:browser is not a script npm run check invokes/)
})

test('evidence of another kind is refused', () => {
  const inputs = base()
  part(inputs, 'OPS-01.1').evidence.push('test:crates/domain/tests/document.rs')
  expectProblem(inputs, /is neither case:<id> nor check:<npm script>/)
})

test('open statuses need follow-ups', () => {
  const inputs = base()
  part(inputs, 'CHEM-01.rest').followups = []
  expectProblem(inputs, /CHEM-01.rest: a not_implemented part needs follow-ups/)
})

test('implemented parts have no follow-ups', () => {
  const inputs = base()
  part(inputs, 'OPS-01.1').followups = ['P11']
  expectProblem(inputs, /OPS-01.1: an implemented part has no follow-ups/)
})

test('a follow-up must be an open roadmap row', () => {
  const done = base()
  part(done, 'CHEM-01.rest').followups = ['P07']
  expectProblem(done, /follow-up P07 is a done roadmap row/)
  const unknown = base()
  part(unknown, 'CHEM-01.rest').followups = ['P999']
  expectProblem(unknown, /follow-up "P999" is not a roadmap row/)
})

test('done roadmap rows carry delivered', () => {
  const inputs = base()
  delete inputs.roadmap.value.rows.find((row) => row.id === 'P07').delivered.main_ci
  expectProblem(inputs, /done row P07 lacks delivered/)
})

test('case requirement ids must be traced', () => {
  const inputs = base()
  inputs.cases[0].value.requirements = ['XYZ-01']
  expectProblem(inputs, /requirement XYZ-01 is not traced/)
})

test('a pending case follow-up must be an open roadmap row', () => {
  const inputs = base()
  const pending = addPendingCase(inputs)
  pending.pending.followup = 'A1'
  const changed = record(inputs)
  changed.results.at(-1).pending.followup = 'A1'
  setRecord(inputs, changed)
  expectProblem(inputs, /pending: follow-up A1 is a done roadmap row/)
})

test('sources: exactly one per role, under spec/, with a SHA-256', () => {
  const missing = base()
  missing.requirements.value.sources = missing.requirements.value.sources.filter((source) => source.role !== 'operations')
  expectProblem(missing, /needs exactly one operations source, found 0/)
  const twice = base()
  twice.requirements.value.sources.push({ ...twice.requirements.value.sources[0] })
  expectProblem(twice, /needs exactly one requirements source, found 2/)
  const outside = base()
  outside.requirements.value.sources[0].path = 'docs/requirements.json'
  expectProblem(outside, /source path "docs\/requirements.json" is not under spec\//)
  const absolute = base()
  absolute.declarations.value.source.path = '/spec/x.json'
  expectProblem(absolute, /source path "\/spec\/x.json" is absolute/)
  const hash = base()
  hash.declarations.value.source.sha256 = 'ABC'
  expectProblem(hash, /needs a lowercase 64-hex sha256/)
  const role = base()
  role.declarations.value.source.role = 'requirements'
  expectProblem(role, /needs exactly one declarations source, found 0/)
})

test('declarations: integers that add up', () => {
  const fraction = base()
  fraction.declarations.value.routes[0].declarations += 0.5
  expectProblem(fraction, /declarations must be a non-negative integer/)
  const routes = base()
  routes.declarations.value.routes[1].declarations += 1
  routes.declarations.value.routes[1].by_source['public-command-contracts.json'] += 1
  expectProblem(routes, /routes do not sum to total/)
  const sources = base()
  const first = sources.declarations.value.routes[0].by_source
  first['public-automation-contracts.json'] -= 1
  first['public-control-contracts.json'] += 1
  expectProblem(sources, /routes count .* for public-automation-contracts.json/)
  const total = base()
  total.declarations.value.by_source['public-control-contracts.json'] += 1
  expectProblem(total, /by_source does not sum to total/)
})

test('declarations: implemented <= assigned <= declarations', () => {
  const over = base()
  over.declarations.value.routes[0].implemented = 1
  expectProblem(over, /needs 0 <= implemented <= assigned_to_single_plan_entry <= declarations/)
  const assigned = base()
  const route = assigned.declarations.value.routes.at(-1)
  route.assigned_to_single_plan_entry = route.declarations + 1
  expectProblem(assigned, /needs 0 <= implemented <= assigned_to_single_plan_entry <= declarations/)
})

test('record: results follow the suite cases', () => {
  const order = base()
  const swapped = record(order)
  ;[swapped.results[0], swapped.results[1]] = [swapped.results[1], swapped.results[0]]
  setRecord(order, swapped)
  expectProblem(order, /result 0 .*: id differs/)
  const title = base()
  const renamed = record(title)
  renamed.results[2].title = 'Something else'
  setRecord(title, renamed)
  expectProblem(title, /result 2 .*: title differs/)
  const axis = base()
  const moved = record(axis)
  moved.results[2].axis = 'graph'
  setRecord(axis, moved)
  expectProblem(axis, /result 2 .*: axis differs/)
})

test('record: case hashes are current', () => {
  const inputs = base()
  inputs.cases[3].sha256 = '0'.repeat(64)
  expectProblem(inputs, /result 3 .*: case_sha256 is not the SHA-256/)
})

test('record: not_run exactly when pending', () => {
  const inputs = base()
  addPendingCase(inputs)
  const changed = record(inputs)
  const index = changed.results.findIndex((result) => result.pending !== null)
  changed.results[index].outcome = 'passed'
  changed.counts.total.passed += 1
  changed.counts.total.not_run -= 1
  changed.counts.accept.passed += 1
  changed.counts.accept.not_run -= 1
  setRecord(inputs, changed)
  expectProblem(inputs, /outcome not_run must go with pending/)
})

test('record: no failed result', () => {
  const inputs = base()
  const changed = record(inputs)
  changed.results[0].outcome = 'failed'
  changed.results[0].failure = 'step 1: broke'
  changed.counts = { ...changed.counts }
  setRecord(inputs, changed)
  expectProblem(inputs, /result 0 .*: failed: step 1: broke/)
})

test('record: counts equal a recount', () => {
  const inputs = base()
  const changed = record(inputs)
  changed.counts.reject.passed += 1
  setRecord(inputs, changed)
  expectProblem(inputs, /counts differ from a recount/)
})

test('the fresh run must exist and equal the record', () => {
  const missing = base()
  missing.fresh = { error: 'ENOENT' }
  expectProblem(missing, /run npm run test:conformance first/)
  const differs = base()
  differs.fresh = { text: differs.record.text.replace('"passed"', '"failed"') }
  expectProblem(differs, /differs from docs\/verification\/conformance-report.json/)
})

test('the totals line must be present once and current', () => {
  const stale = base()
  stale.docs['docs/HANDOFF.ko.md'] = { text: '현재 집계: 요구사항 33개\n' }
  const errors = checkInputs(stale)
  const message = errors.find((error) => error.startsWith('docs/HANDOFF.ko.md'))
  assert.ok(message?.endsWith(totalsLine(stale)), `the message gives the line to paste: ${message}`)
  const twice = base()
  const line = totalsLine(twice)
  twice.docs['docs/TRACEABILITY.ko.md'] = { text: `${line}\n${line}\n` }
  expectProblem(twice, /docs\/TRACEABILITY.ko.md: needs exactly one line .*found 2/)
})

test('the handoff partial list names a partial requirement it leaves out', () => {
  const inputs = base()
  assert.equal(requirement(inputs, 'OPS-02').status, 'partial')
  setHandoff(inputs, partialSentence(partialIds(inputs).filter((id) => id !== 'OPS-02')))
  expectProblem(inputs, /docs\/HANDOFF\.ko\.md: .*\(missing: OPS-02; extra: none\)/)
})

test('the handoff partial list names an id that is not partial', () => {
  const inputs = base()
  assert.notEqual(requirement(inputs, 'REACTION-01').status, 'partial')
  setHandoff(inputs, partialSentence([...partialIds(inputs), 'REACTION-01']))
  expectProblem(inputs, /docs\/HANDOFF\.ko\.md: .*\(missing: none; extra: REACTION-01\)/)
})

test('the handoff has exactly one partial list sentence', () => {
  const none = base()
  setHandoff(none)
  expectProblem(none, /docs\/HANDOFF\.ko\.md: needs exactly one line containing .* \(found 0\)/)
  const two = base()
  const sentence = partialSentence(partialIds(two))
  setHandoff(two, sentence, sentence)
  expectProblem(two, /docs\/HANDOFF\.ko\.md: needs exactly one line containing .* \(found 2\)/)
})

test('the handoff partial list in another order names the order and the expected list', () => {
  const inputs = base()
  const [first, second, ...rest] = partialIds(inputs)
  assert.ok(second, 'two partial requirements to swap')
  setHandoff(inputs, partialSentence([second, first, ...rest]))
  expectProblem(inputs, /docs\/HANDOFF\.ko\.md: .*\(order differs from the registry\); expected list: /)
})

test('the handoff partial list names a repeated id as duplicated', () => {
  const inputs = base()
  assert.equal(requirement(inputs, 'OPS-02').status, 'partial')
  setHandoff(inputs, partialSentence([...partialIds(inputs), 'OPS-02']))
  expectProblem(inputs, /docs\/HANDOFF\.ko\.md: .*\(duplicated: OPS-02\); expected list: /)
})

test('the handoff partial list names an entry with a trailing character as malformed', () => {
  const inputs = base()
  assert.equal(requirement(inputs, 'MODEL-01').status, 'partial')
  const ids = partialIds(inputs).map((id) => (id === 'MODEL-01' ? 'MODEL-01X' : id))
  setHandoff(inputs, partialSentence(ids))
  const message = checkInputs(inputs).find((error) => /malformed entries: "MODEL-01X"/.test(error))
  assert.ok(message, 'a problem names MODEL-01X as malformed')
  const pasteLine = `expected list: ${partialIds(inputs).join(', ')}`
  assert.ok(message.endsWith(pasteLine), `the message gives the list to paste: ${message}`)
})

test('the handoff partial list names a stray entry as malformed, not as missing', () => {
  const inputs = base()
  setHandoff(inputs, partialSentence([...partialIds(inputs), 'BOGUS']))
  const message = checkInputs(inputs).find((error) => /malformed entries: "BOGUS"/.test(error))
  assert.ok(message, 'a problem names BOGUS as malformed')
  assert.doesNotMatch(message, /missing:/)
})

test('the handoff partial list without its terminator is refused', () => {
  const inputs = base()
  setHandoff(inputs, `${PARTIAL_PHRASE}${partialIds(inputs).join(', ')}이며 나머지는 not_implemented다.`)
  expectProblem(inputs, /docs\/HANDOFF\.ko\.md: the partial list must end with "이고"; expected list: /)
})

test('the handoff partial list claim that the rest are not_implemented must hold', () => {
  const inputs = base()
  assert.equal(requirement(inputs, 'REACTION-01').status, 'not_implemented')
  requirement(inputs, 'REACTION-01').status = 'unverified'
  part(inputs, 'REACTION-01.rest').status = 'unverified'
  inputs.roadmap.value.requirement_mapping.find((entry) => entry.id === 'REACTION-01').current_status = 'unverified'
  syncDocs(inputs)
  expectProblem(inputs, /나머지는 not_implemented", which is untrue; .*: REACTION-01 \(unverified\)$/)
})

test('the handoff partial list checks the rest claim only when the sentence makes it', () => {
  const inputs = base()
  assert.equal(requirement(inputs, 'REACTION-01').status, 'not_implemented')
  requirement(inputs, 'REACTION-01').status = 'unverified'
  part(inputs, 'REACTION-01.rest').status = 'unverified'
  inputs.roadmap.value.requirement_mapping.find((entry) => entry.id === 'REACTION-01').current_status = 'unverified'
  syncDocs(inputs)
  setHandoff(inputs, `${PARTIAL_PHRASE}${partialIds(inputs).join(', ')}이고 나머지 상태는 이 문장에 없다.`)
  assert.deepEqual(checkInputs(inputs), [])
})

test('npm run check must run the conformance and traceability steps in order', () => {
  const inputs = base()
  const scripts = inputs.packageJson.value.scripts
  scripts.check = scripts.check.replace(' && npm run test:traceability', '')
  expectProblem(inputs, /check does not run npm run test:traceability/)
  const order = base()
  const orderScripts = order.packageJson.value.scripts
  orderScripts.check = orderScripts.check.replace('npm run test:conformance && ', '') + ' && npm run test:conformance'
  expectProblem(order, /check runs test:traceability before test:conformance/)
})

test('script reachability follows only pure npm run chains', () => {
  const { reached, direct, errors } = reachableScripts({
    check: 'npm run a && npm run b && npm run d',
    a: 'echo a && npm run x',
    b: 'npm run c',
    c: 'echo c',
    d: 'exit 0 && npm run e',
    e: 'echo e',
    x: 'echo x',
  })
  assert.deepEqual(errors, [])
  assert.deepEqual(direct, ['a', 'b', 'd'])
  // a and d are leaves: invoked, but what they run is not read, so x and e are not counted.
  assert.deepEqual([...reached].sort(), ['a', 'b', 'c', 'check', 'd'])
})

test('a check script that is not a pure chain reaches nothing', () => {
  for (const check of [
    'exit 0 && npm run a',
    'cd x && npm run a',
    'npm run a && exec true',
    'npm run a -- --x',
    'npm run a # && npm run b',
    'npm run "a"',
    'npm run a && ',
  ]) {
    const { reached, errors } = reachableScripts({ check, a: 'echo a', b: 'echo b' })
    assert.equal(reached.size, 0, check)
    assert.ok(errors.some((error) => error.includes('"check" is not a pure chain')), check)
  }
  const inputs = base()
  inputs.packageJson.value.scripts.check = `exit 0 && ${inputs.packageJson.value.scripts.check}`
  expectProblem(inputs, /evidence check:check:rust is not a script npm run check invokes/)
})

test('pre and post scripts of reached scripts are refused', () => {
  for (const hook of ['precheck', 'postcheck', 'prea', 'posta']) {
    const { errors } = reachableScripts({ check: 'npm run a', a: 'echo a', [hook]: 'echo hook' })
    assert.ok(errors.some((error) => error.includes(`"${hook}" would run implicitly`)), hook)
  }
  const inputs = base()
  inputs.packageJson.value.scripts['pretest:conformance'] = 'echo before'
  expectProblem(inputs, /"pretest:conformance" would run implicitly around "test:conformance"/)
})

test('a missing script reached from check is reported', () => {
  const missing = reachableScripts({ check: 'npm run gone' })
  assert.ok(missing.errors.some((error) => error.includes('"gone" does not exist')))
})

test('the roadmap requirement mapping carries each traced status once', () => {
  const status = base()
  status.roadmap.value.requirement_mapping.find((entry) => entry.id === 'OPS-02').current_status = 'implemented'
  expectProblem(status, /requirement_mapping OPS-02 current_status implemented differs from the traced status partial/)
  const missing = base()
  missing.roadmap.value.requirement_mapping = missing.roadmap.value.requirement_mapping.filter((entry) => entry.id !== 'CHEM-01')
  expectProblem(missing, /requirement_mapping has no entry for CHEM-01/)
  const twice = base()
  twice.roadmap.value.requirement_mapping.push({ ...twice.roadmap.value.requirement_mapping[0] })
  expectProblem(twice, /requirement_mapping lists MODEL-01 twice/)
  const extra = base()
  extra.roadmap.value.requirement_mapping.push({ id: 'NEW-01', current_status: 'not_implemented' })
  expectProblem(extra, /requirement_mapping lists untraced requirement "NEW-01"/)
})

test('loadInputs reads the spec files in their real field shapes', () => {
  const dir = mkdtempSync(path.join(tmpdir(), 'chemifree-spec-'))
  try {
    const sources = Object.fromEntries(
      [...loaded.requirements.value.sources, loaded.declarations.value.source].map((source) => [source.role, source.path]),
    )
    const write = (relative, value) => {
      mkdirSync(path.dirname(path.join(dir, relative)), { recursive: true })
      writeFileSync(path.join(dir, relative), JSON.stringify(value))
    }
    write(sources.requirements, { requirements: [{ requirement_id: 'OPS-02', title_ko: 'x' }, { requirement_id: 'API-01' }] })
    write(sources.operations, { operations: ['document.create', 'history.undo'], support_status: 'x' })
    write(sources.declarations, {
      requirements: [
        { id: 'D-1', source_contract: 'a.json', proposed_route: 'document' },
        { id: 'D-2', source_contract: 'b.json', proposed_route: 'document' },
        { id: 'D-3', source_contract: 'a.json', proposed_route: 'render_scene' },
      ],
    })
    const inputs = loadInputs(ROOT, { CHEMIFREE_SPEC_DIR: dir })
    assert.deepEqual(inputs.spec.requirementIds, ['OPS-02', 'API-01'])
    assert.deepEqual(inputs.spec.operationNames, ['document.create', 'history.undo'])
    assert.deepEqual(inputs.spec.declarations, {
      total: 3,
      by_source: { 'a.json': 2, 'b.json': 1 },
      routes: {
        document: { declarations: 2, by_source: { 'a.json': 1, 'b.json': 1 } },
        render_scene: { declarations: 1, by_source: { 'a.json': 1 } },
      },
    })
    assert.match(inputs.spec.files[sources.operations].sha256, /^[0-9a-f]{64}$/)
    inputs.fresh = { text: inputs.record.text }
    syncDocs(inputs)
    const errors = checkInputs(inputs)
    assert.ok(errors.some((error) => error.startsWith(`spec: ${sources.requirements} has SHA-256`)), errors.join('\n'))
    assert.ok(errors.some((error) => error.includes('traced requirement ids differ')))
    assert.ok(errors.some((error) => error.includes('names unknown operation chem.properties')))
    assert.ok(errors.some((error) => error.includes('declaration counts per route differ')))
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('case paths: the same rule as the Rust loader', () => {
  const refused = [
    ['/abs/case.json', 'is absolute'],
    ['\\abs\\case.json', 'is absolute'],
    ['C:case.json', 'has a drive prefix'],
    ['c:/cases/case.json', 'has a drive prefix'],
    ['cases//case.json', "has an empty, '.', or '..' segment"],
    ['cases/./case.json', "has an empty, '.', or '..' segment"],
    ['cases/../case.json', "has an empty, '.', or '..' segment"],
    ['cases\\..\\case.json', "has an empty, '.', or '..' segment"],
    ['cases/', "has an empty, '.', or '..' segment"],
    ['', "has an empty, '.', or '..' segment"],
  ]
  for (const [raw, reason] of refused) assert.equal(casePathProblem(raw), reason, raw)
  assert.equal(casePathProblem('cases/a.json'), null)
  assert.equal(casePathProblem('cases/..a.json'), null)
  const inputs = base()
  inputs.suite.value.cases[0] = 'cases/../cases/x.json'
  expectProblem(inputs, /case path "cases\/..\/cases\/x.json" has an empty/)
})

test('the root resolves from a file URL with spaces', () => {
  assert.equal(rootFrom('file:///tmp/a%20b/scripts/traceability-check.mjs'), '/tmp/a b')
})

test('with the spec: hashes, requirement ids, operations and route counts are compared', () => {
  const fakeSpec = (inputs) => {
    const routes = Object.fromEntries(
      inputs.declarations.value.routes.map((route) => [route.route, { declarations: route.declarations, by_source: { ...route.by_source } }]),
    )
    const files = {}
    for (const source of [...inputs.requirements.value.sources, inputs.declarations.value.source]) {
      files[source.path] = { sha256: source.sha256 }
    }
    return {
      dir: '/spec',
      files,
      requirementIds: inputs.requirements.value.requirements.map((item) => item.id),
      operationNames: [...new Set(inputs.requirements.value.requirements.flatMap((item) => item.operations))],
      declarations: {
        total: inputs.declarations.value.total,
        by_source: { ...inputs.declarations.value.by_source },
        routes,
      },
    }
  }
  const matching = base()
  matching.spec = fakeSpec(matching)
  assert.deepEqual(checkInputs(matching), [])

  const hash = base()
  hash.spec = fakeSpec(hash)
  hash.spec.files[hash.declarations.value.source.path].sha256 = 'f'.repeat(64)
  expectProblem(hash, /spec: spec\/phase3-design-v3\/declaration-requirements.json has SHA-256 f+/)
  const ids = base()
  ids.spec = fakeSpec(ids)
  ids.spec.requirementIds.push('NEW-01')
  expectProblem(ids, /spec: traced requirement ids differ/)
  const operations = base()
  operations.spec = fakeSpec(operations)
  operations.spec.operationNames = operations.spec.operationNames.filter((name) => name !== 'chem.properties')
  expectProblem(operations, /names unknown operation chem.properties/)
  const routes = base()
  routes.spec = fakeSpec(routes)
  routes.spec.declarations.routes.document.declarations += 1
  expectProblem(routes, /spec: declaration counts per route differ/)
})
