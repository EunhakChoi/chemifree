import assert from 'node:assert/strict'
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

// Compare the real entry adapters over a throwaway data directory. Document editing and
// local persistence are exercised; no chemistry perception or analysis is implied.
execFileSync('cargo', ['build', '--workspace', '--locked'], { stdio: 'inherit' })
const metadata = JSON.parse(
  execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked'], {
    encoding: 'utf8',
  }),
)
const suffix = process.platform === 'win32' ? '.exe' : ''
const apiPath = resolve(metadata.target_directory, 'debug', `chemifree-api${suffix}`)
const cliPath = resolve(metadata.target_directory, 'debug', `chemifree${suffix}`)
const dataDir = mkdtempSync(join(tmpdir(), 'chemifree-contract-'))
const env = { ...process.env, CHEMIFREE_DATA_DIR: dataDir }
delete env.CHEMIFREE_MODEL_DATA_ROOT
delete env.CHEMIFREE_MODEL_TRUSTED_REGISTRY
const running = new Set()

async function startApi(extraEnv = {}) {
  const child = spawn(apiPath, ['--port', '0'], { env: { ...env, ...extraEnv }, stdio: ['ignore', 'ignore', 'pipe'] })
  running.add(child)
  let log = ''
  const baseUrl = await new Promise((resolveUrl, reject) => {
    const timer = setTimeout(() => reject(new Error(`API startup timed out. ${log}`)), 15_000)
    child.once('error', (error) => {
      clearTimeout(timer)
      reject(error)
    })
    child.once('exit', (code) => {
      clearTimeout(timer)
      reject(new Error(`API exited before startup (${code}). ${log}`))
    })
    child.stderr.on('data', (data) => {
      log += data.toString()
      const match = log.match(/listening on (http:\/\/127\.0\.0\.1:\d+)/)
      if (match) {
        clearTimeout(timer)
        resolveUrl(match[1])
      }
    })
  })
  return { child, baseUrl, log: () => log }
}

/** Resolves once `child` has written a line matching `pattern` to standard error. */
function logged(api, pattern) {
  if (pattern.test(api.log())) return Promise.resolve()
  return new Promise((resolveLine, reject) => {
    const timer = setTimeout(() => reject(new Error(`no log line matching ${pattern}. ${api.log()}`)), 5_000)
    const read = () => {
      if (pattern.test(api.log())) {
        clearTimeout(timer)
        api.child.stderr.off('data', read)
        resolveLine()
      }
    }
    api.child.stderr.on('data', read)
  })
}

async function stop(child, signal = 'SIGTERM') {
  if (child.pid && child.exitCode === null && child.signalCode === null) {
    const stopped = once(child, 'exit')
    child.kill(signal)
    const force = setTimeout(() => child.kill('SIGKILL'), 5_000)
    await stopped
    clearTimeout(force)
  }
  running.delete(child)
}

function cli(...args) {
  const result = spawnSync(cliPath, args, { env, encoding: 'utf8' })
  return { status: result.status, body: JSON.parse(result.stdout) }
}

/**
 * Starts a CLI process without waiting; `done` resolves with its result and duration.
 * `stdout()` and `stderr()` return the output so far, for diagnosing a process that has not finished.
 * Durations use the monotonic clock: the wall clock can be stepped by time synchronization.
 */
function cliProcess(args, extraEnv = {}) {
  const started = performance.now()
  const child = spawn(cliPath, args, { env: { ...env, ...extraEnv }, stdio: ['ignore', 'pipe', 'pipe'] })
  running.add(child)
  let stdout = ''
  let stderr = ''
  child.stdout.on('data', (data) => (stdout += data))
  child.stderr.on('data', (data) => (stderr += data))
  const done = once(child, 'exit').then(([status, signal]) => {
    running.delete(child)
    return { status, signal, stderr, body: stdout ? JSON.parse(stdout) : null, ms: Math.round(performance.now() - started) }
  })
  return { child, done, stdout: () => stdout, stderr: () => stderr }
}

const sleep = (ms) => new Promise((resolveSleep) => setTimeout(resolveSleep, ms))
const DELAY = 'CHEMIFREE_TEST_COMMIT_DELAY_MS'

/**
 * Polls `condition` every 20 ms until it holds. The wait is bounded: if the condition still fails
 * after `timeout` ms (10 s by default), the check fails with `description` rather than hanging.
 * `failEarly` runs after each unmet check: it returns null to keep waiting, or the reason the wait
 * cannot succeed, and the check then fails at once with `description` and that reason.
 * The condition must be synchronous: an async predicate would always be truthy and end the wait at once.
 */
async function waitUntil(condition, description, timeout = 10_000, failEarly = () => null) {
  const deadline = performance.now() + timeout
  while (!condition()) {
    const reason = failEarly()
    if (reason !== null) assert.fail(`${description}: ${reason}`)
    if (performance.now() >= deadline) assert.fail(`timed out after ${timeout} ms waiting for ${description}`)
    await sleep(20)
  }
}

/** Held once a non-blocking attempt to take the lock is refused. */
const lockHeld = (path) => {
  try {
    execFileSync('flock', ['--nonblock', '--conflict-exit-code', '9', path, 'true'])
    return false
  } catch (error) {
    if (error.status === 9) return true
    throw error
  }
}

/**
 * Held once the lock file exists and a non-blocking attempt to take it is refused. The existence
 * guard stops flock(1) from creating the lock file.
 */
const lockTaken = (path) => existsSync(path) && lockHeld(path)

let api
try {
  api = await startApi()

  async function call(path, { method = 'GET', body, headers = {}, timeout = 5_000 } = {}) {
    const response = await fetch(`${api.baseUrl}${path}`, {
      method,
      headers: body === undefined ? headers : { 'content-type': 'application/json', ...headers },
      // A string body is sent as written, for JSON that JSON.stringify cannot produce.
      body: body === undefined ? undefined : typeof body === 'string' ? body : JSON.stringify(body),
      signal: AbortSignal.timeout(timeout),
    })
    assert.match(response.headers.get('content-type'), /application\/json/)
    assert.equal(response.headers.get('access-control-allow-origin'), null)
    const json = await response.json()
    assert.equal(json.api_version, 'v1')
    return { status: response.status, body: json }
  }

  // Inspection parity.
  for (const [endpoint, command] of [
    ['health', 'status'],
    ['capabilities', 'capabilities'],
  ]) {
    const http = await call(`/api/v1/${endpoint}`)
    assert.equal(http.status, 200)
    assert.deepEqual(http.body, cli(command, '--json').body, `HTTP ${endpoint} = CLI ${command}`)
  }
  const capabilities = (await call('/api/v1/capabilities')).body.capabilities
  assert.deepEqual(
    capabilities.filter((item) => item.status === 'available').map((item) => item.id),
    ['runtime_inspection', 'document_editing', 'structure_analysis', 'format_conversion', 'persistence'],
  )
  assert.equal(new Set(capabilities.map((item) => item.id)).size, 8)

  // The opt-in request log: one line per request with method, path, and status, and
  // nothing from the headers (such as the session token).
  // One server serves one data directory, so the second server gets a directory of its own.
  const loggingData = mkdtempSync(join(tmpdir(), 'chemifree-contract-log-'))
  const logging = await startApi({ CHEMIFREE_LOG_REQUESTS: '1', CHEMIFREE_DATA_DIR: loggingData })
  try {
    assert.equal((await fetch(`${logging.baseUrl}/api/v1/health`)).status, 200)
    const loggedSession = await (await fetch(`${logging.baseUrl}/api/v1/session`)).json()
    await logged(logging, /^\+\d+ GET \/api\/v1\/session 200 \d+ms$/m)
    assert.match(logging.log(), /^\+\d+ GET \/api\/v1\/health 200 \d+ms$/m)
    assert.ok(!logging.log().includes(loggedSession.token), 'the session token is never logged')
  } finally {
    await stop(logging.child)
    rmSync(loggingData, { recursive: true, force: true })
  }
  assert.doesNotMatch(api.log(), /GET \/api\/v1\/health/, 'nothing is logged without the option')

  // Write protection.
  const { token, header } = (await call('/api/v1/session')).body
  assert.equal(header, 'x-chemifree-session')
  assert.match(token, /^[0-9a-f]{64}$/)
  let auth = { [header]: token, origin: new URL(api.baseUrl).origin }
  /** Stops the API (SIGKILL simulates a crash) and starts a new process with a new token. */
  async function restartApi(signal = 'SIGKILL', extraEnv = {}) {
    await stop(api.child, signal)
    api = await startApi(extraEnv)
    const session = (await call('/api/v1/session')).body
    auth = { [session.header]: session.token, origin: new URL(api.baseUrl).origin }
  }
  const unauthenticated = await call('/api/v1/documents', { method: 'POST', body: { request_id: 'c0' } })
  assert.deepEqual([unauthenticated.status, unauthenticated.body.code], [401, 'unauthorized'])
  const crossSite = await call('/api/v1/documents', {
    method: 'POST',
    body: { request_id: 'c0' },
    headers: { ...auth, origin: 'https://example.com' },
  })
  assert.deepEqual([crossSite.status, crossSite.body.code], [403, 'forbidden_origin'])
  const tokenLeak = await call('/api/v1/session', { headers: { origin: 'https://example.com' } })
  assert.equal(tokenLeak.status, 403)
  assert.deepEqual((await call('/api/v1/documents')).body.documents, [])

  // Create → edit → undo/redo → save → close → reopen over HTTP.
  const write = (path, body, timeout) => call(path, { method: 'POST', body, headers: auth, timeout })
  const created = await write('/api/v1/documents', { request_id: 'create-1', title: 'Contract ethanol' })
  assert.equal(created.status, 201)
  const id = created.body.document.id
  const doc = `/api/v1/documents/${id}`
  const draw = {
    request_id: 'edit-1',
    expected_revision: 0,
    commands: [
      { op: 'add_atom', element: 'C', position: { x: 0, y: 0 } },
      { op: 'add_atom', element: 'C', position: { x: 26, y: 15 }, bond_to: { atom: 'a1', order: 'single' } },
      { op: 'add_atom', element: 'O', position: { x: 52, y: 0 }, bond_to: { atom: 'a2', order: 'single' } },
    ],
  }
  const edited = await write(`${doc}/transactions`, draw)
  assert.equal(edited.status, 200)
  assert.equal(edited.body.document.revision, 1)
  // A drawing no stereo command touched says so explicitly, and the reply carries an empty `notes`.
  assert.deepEqual(edited.body.notes, [])
  assert.equal(edited.body.document.bonds.length > 0 && edited.body.document.bonds.every((bond) => bond.mark === null), true)
  assert.deepEqual(edited.body.document.stereo, { atoms: [], bonds: [], groups: [] })
  const replayed = await write(`${doc}/transactions`, draw)
  assert.deepEqual(replayed.body, edited.body, 'a retried request_id replays its result')
  const reused = await write(`${doc}/transactions`, { ...draw, commands: draw.commands.slice(0, 1) })
  assert.deepEqual([reused.status, reused.body.code], [409, 'request_id_reused'])
  const stale = await write(`${doc}/transactions`, { ...draw, request_id: 'edit-stale' })
  assert.deepEqual([stale.status, stale.body.code, stale.body.current_revision], [409, 'revision_conflict', 1])
  const invalid = await write(`${doc}/transactions`, {
    request_id: 'edit-bad',
    expected_revision: 1,
    commands: [{ op: 'add_bond', begin: 'a1', end: 'a2', order: 'double' }],
  })
  assert.deepEqual([invalid.status, invalid.body.code, invalid.body.command_index], [422, 'invalid_command', 0])
  // A key given twice in `positions` makes the body malformed: `invalid_request` without a
  // command index, like any other malformed body, and nothing changes. The CLI agrees below.
  const repeatedKey = '[{"op":"add_atom","element":"N","positions":{"s1":{"x":0,"y":0},"s1":{"x":5,"y":5}}}]'
  const twice = await write(`${doc}/transactions`,
    `{"request_id":"edit-twice","expected_revision":1,"commands":${repeatedKey}}`)
  assert.deepEqual([twice.status, twice.body.code, 'command_index' in twice.body], [422, 'invalid_request', false])
  assert.match(twice.body.message, /duplicate key "s1"/)
  assert.equal((await call(doc)).body.document.revision, 1, 'nothing changed')

  const changed = await write(`${doc}/transactions`, {
    request_id: 'edit-2',
    expected_revision: 1,
    commands: [
      { op: 'update_bond', bond: 'b2', order: 'double' },
      { op: 'update_atom', atom: 'a3', charge: -1, isotope: 18 },
    ],
  })
  assert.equal(changed.body.document.revision, 2)
  const undone = await write(`${doc}/undo`, { request_id: 'undo-1', expected_revision: 2 })
  assert.deepEqual(undone.body.document.atoms, edited.body.document.atoms)
  assert.deepEqual(undone.body.document.bonds, edited.body.document.bonds)
  const redone = await write(`${doc}/redo`, { request_id: 'redo-1', expected_revision: 3 })
  assert.deepEqual(redone.body.document.atoms, changed.body.document.atoms)
  const unsavedClose = await write(`${doc}/close`, { request_id: 'close-0' })
  assert.deepEqual([unsavedClose.status, unsavedClose.body.code], [409, 'unsaved_changes'])

  // Save failure: make the target path a directory so the atomic replace cannot commit.
  const file = join(dataDir, 'documents', `${id}.json`)
  const committed = readFileSync(file)
  rmSync(file)
  mkdirSync(file)
  const failed = await write(`${doc}/save`, { request_id: 'save-1', expected_revision: 4 })
  assert.deepEqual([failed.status, failed.body.code, failed.body.reason], [503, 'storage_failed', 'io'])
  assert.equal((await call(doc)).body.session.unsaved_changes, true)
  rmSync(file, { recursive: true })
  writeFileSync(file, committed)
  const saved = await write(`${doc}/save`, { request_id: 'save-1', expected_revision: 4 })
  assert.equal(saved.status, 200)
  assert.deepEqual(saved.body.session, {
    saved_revision: 4,
    unsaved_changes: false,
    undo_depth: 2,
    redo_depth: 0,
    draft_revision: null,
    draft_failure: null,
  })
  const closed = await write(`${doc}/close`, { request_id: 'close-1' })
  assert.deepEqual(closed.body, { api_version: 'v1', id, discarded_changes: false })
  const reopened = await call(doc)
  assert.deepEqual(reopened.body, saved.body, 'reopening returns the committed document')

  // CLI sees the same committed document and edits it through the same application.
  assert.deepEqual(cli('documents', 'show', id, '--json').body, saved.body, 'HTTP GET = CLI show')
  const listed = (await call('/api/v1/documents')).body.documents
  assert.deepEqual(cli('documents', 'list', '--json').body.documents, listed.map((item) => ({ ...item, open: false })))

  // A concurrent CLI save makes the HTTP session's later save a conflict, not a lost update.
  await write(`${doc}/transactions`, {
    request_id: 'edit-3',
    expected_revision: 4,
    commands: [{ op: 'rename', title: 'HTTP title' }],
  })
  const cliTwice = cli('documents', 'apply', id, '--expected-revision', '4', '--json', '--commands', repeatedKey)
  assert.deepEqual([cliTwice.status, cliTwice.body.code, 'command_index' in cliTwice.body], [1, 'invalid_request', false])
  assert.match(cliTwice.body.message, /duplicate key "s1"/)
  const cliEdit = cli('documents', 'apply', id, '--expected-revision', '4', '--json', '--commands',
    JSON.stringify([{ op: 'move_atoms', atoms: ['a1'], delta: { x: 5, y: 5 } }]))
  assert.equal(cliEdit.status, 0)
  assert.equal(cliEdit.body.document.revision, 5)
  assert.equal(cliEdit.body.session.unsaved_changes, false)
  const cliStale = cli('documents', 'undo', id, '--expected-revision', '4', '--json')
  assert.deepEqual([cliStale.status, cliStale.body.code], [1, 'revision_conflict'])
  const conflict = await write(`${doc}/save`, { request_id: 'save-2', expected_revision: 5 })
  assert.deepEqual([conflict.status, conflict.body.code], [409, 'save_conflict'])
  const unconfirmed = await write(`${doc}/close`, { request_id: 'close-unconfirmed', discard_unsaved: true })
  assert.deepEqual([unconfirmed.status, unconfirmed.body.code], [422, 'invalid_request'])
  const staleDiscard = await write(`${doc}/close`, { request_id: 'close-stale', discard_unsaved: true, expected_revision: 4 })
  assert.deepEqual([staleDiscard.status, staleDiscard.body.code], [409, 'revision_conflict'])
  const discarded = await write(`${doc}/close`, { request_id: 'close-2', discard_unsaved: true, expected_revision: 5 })
  assert.equal(discarded.body.discarded_changes, true)
  // The CLI's commit is reopened, but revision 5 already named the discarded HTTP edit in
  // this process, so the working copy continues at 6 and a client holding 5 is refused.
  const afterDiscard = (await call(doc)).body.document
  assert.deepEqual({ ...afterDiscard, revision: 5 }, cliEdit.body.document)
  assert.equal(afterDiscard.revision, 6)
  const staleAfterDiscard = await write(`${doc}/transactions`, {
    request_id: 'edit-stale',
    expected_revision: 5,
    commands: [{ op: 'rename', title: 'Stale' }],
  })
  assert.deepEqual([staleAfterDiscard.status, staleAfterDiscard.body.code], [409, 'revision_conflict'])

  // Restart recovery: unsaved work in a killed process is gone; the last commit survives.
  await write(`${doc}/transactions`, {
    request_id: 'edit-4',
    expected_revision: 6,
    commands: [{ op: 'delete_atoms', atoms: ['a1', 'a2', 'a3'] }],
  })
  writeFileSync(join(dataDir, 'documents', `.${id}.99999.0.tmp`), '{"partial":')
  await restartApi()
  const recovered = (await call(doc)).body
  assert.deepEqual(recovered.document, cliEdit.body.document)
  assert.equal(recovered.session.unsaved_changes, false)
  assert.equal(recovered.recovery, null, 'nothing was autosaved, so nothing is offered')

  // ── Cross-process save lock ────────────────────────────────────────────────────────────
  // Six CLI processes save different titles from the same base at once. Each pauses inside
  // the lock between its base check and commit, so without the lock several would commit.
  const raced = cli('documents', 'create', '--title', 'Race', '--json').body.document.id
  const racedLock = join(dataDir, 'locks', `${raced}.lock`)
  const racers = Array.from({ length: 6 }, (_, index) =>
    cliProcess(
      ['documents', 'apply', raced, '--expected-revision', '0', '--json', '--commands',
        JSON.stringify([{ op: 'rename', title: `Writer ${index}` }])],
      { [DELAY]: '300' },
    ).done,
  )
  const results = await Promise.all(racers)
  const winners = results.filter((result) => result.status === 0)
  assert.equal(winners.length, 1, `exactly one concurrent save commits: ${JSON.stringify(results.map((r) => r.body?.code ?? (r.body ? 'ok' : { status: r.status, signal: r.signal, stderr: r.stderr })))}`)
  for (const loser of results.filter((result) => result.status !== 0)) {
    assert.ok(['save_conflict', 'revision_conflict'].includes(loser.body.code), loser.body.code)
  }
  const raceFile = JSON.parse(readFileSync(join(dataDir, 'documents', `${raced}.json`), 'utf8'))
  assert.deepEqual([raceFile.document.revision, raceFile.document.title], [1, winners[0].body.document.title])

  // A process killed while holding the lock does not block later saves: the OS releases it.
  const holder = cliProcess(
    ['documents', 'apply', raced, '--expected-revision', '1', '--json', '--commands',
      JSON.stringify([{ op: 'rename', title: 'Killed before commit' }])],
    { [DELAY]: '20000' },
  )
  // A holder that exits before taking the lock fails the wait at once, reporting its own output.
  const holderExited = () => {
    const { child } = holder
    if (child.exitCode === null && child.signalCode === null) return null
    return `the CLI exited (code ${child.exitCode}, signal ${child.signalCode}). stdout: ${holder.stdout().trim()} stderr: ${holder.stderr().trim()}`
  }
  await waitUntil(() => lockTaken(racedLock), 'the holding save to take the document lock', undefined, holderExited)
  const waiter = cliProcess(['documents', 'apply', raced, '--expected-revision', '1', '--json', '--commands',
    JSON.stringify([{ op: 'rename', title: 'After the crash' }])])
  // Nothing observable marks a save blocked on the lock, so this is a fixed window rather than a
  // wait. It bounds how quickly a non-exclusive save is detected: one that did not wait for the
  // lock would normally exit within this second. Still running does not prove it is blocked,
  // since a save that is still starting up also runs. The status, title and timing assertions
  // after the holder is killed show the save completing with its own change within 8 seconds.
  await sleep(1_000)
  assert.equal(waiter.child.exitCode, null, 'the second save is still running one second after it started')
  holder.child.kill('SIGKILL')
  await holder.done
  const afterCrash = await waiter.done
  assert.equal(afterCrash.status, 0, JSON.stringify(afterCrash.body))
  assert.equal(afterCrash.body.document.title, 'After the crash')
  assert.ok(afterCrash.ms < 8_000, `released promptly (${afterCrash.ms} ms)`)

  // HTTP and the CLI share the lock: a CLI save from the same base waits for the API's
  // commit and is then refused as a conflict. The pause must be much longer than the 20 ms
  // probe tick plus a stalled event loop, or the probe can miss the lock. The CLI below waits
  // for it up to SAVE_LOCK_WAIT (5 s, crates/providers/src/file_store.rs), so the pause stays
  // 2 s under that.
  await restartApi('SIGTERM', { [DELAY]: '3000' })
  const racedPath = `/api/v1/documents/${raced}`
  await write(`${racedPath}/transactions`, {
    request_id: 'race-http',
    expected_revision: 2,
    commands: [{ op: 'rename', title: 'From HTTP' }],
  })
  // The save waits out the pause, so its request gets more time than the default 5 s timeout.
  const httpSave = write(`${racedPath}/save`, { request_id: 'race-save', expected_revision: 3 }, 10_000)
  await waitUntil(() => lockTaken(racedLock), 'the HTTP save to take the document lock')
  const cliRace = cliProcess(['documents', 'apply', raced, '--expected-revision', '2', '--json', '--commands',
    JSON.stringify([{ op: 'rename', title: 'From CLI' }])])
  assert.equal((await httpSave).status, 200)
  const cliLost = await cliRace.done
  assert.deepEqual([cliLost.status, cliLost.body.code], [1, 'save_conflict'])
  assert.equal(cli('documents', 'show', raced, '--json').body.document.title, 'From HTTP')
  await restartApi('SIGTERM')

  // ── Recovery drafts ────────────────────────────────────────────────────────────────────
  const draftDoc = (await write('/api/v1/documents', { request_id: 'draft-create', title: 'Draft' })).body.document.id
  const draftPath = `/api/v1/documents/${draftDoc}`
  const draftFile = join(dataDir, 'drafts', `${draftDoc}.json`)
  const documentFile = join(dataDir, 'documents', `${draftDoc}.json`)
  await write(`${draftPath}/transactions`, { ...draw, request_id: 'draft-edit-1' })
  await write(`${draftPath}/transactions`, {
    request_id: 'draft-edit-2',
    expected_revision: 1,
    commands: [{ op: 'rename', title: 'Renamed' }],
  })
  const beforeCrash = (await write(`${draftPath}/undo`, { request_id: 'draft-undo', expected_revision: 2 })).body
  const autosaved = await write(`${draftPath}/autosave`, { request_id: 'auto-1' })
  assert.equal(autosaved.status, 200)
  assert.equal(autosaved.body.session.draft_revision, 3)
  assert.ok(existsSync(draftFile))
  const committedBefore = readFileSync(documentFile)
  const inUse = cli('documents', 'recover', draftDoc, '--json')
  assert.deepEqual([inUse.status, inUse.body.code], [1, 'draft_in_use'], 'the running API owns the draft')

  // Crash, restart, recover: content, history, identifiers, and revision are as autosaved.
  await restartApi()
  const offered = (await call(draftPath)).body
  assert.equal(offered.document.atoms.length, 0, 'storage still holds the empty commit')
  assert.deepEqual(
    { ...offered.recovery, saved_at_ms: 0 },
    { state: 'recoverable', revision: 3, base_revision: 0, saved_at_ms: 0, message: null },
  )
  const listedDraft = cli('documents', 'list', '--json').body.documents.find((item) => item.id === draftDoc)
  assert.equal(listedDraft.recovery.state, 'recoverable', 'the CLI sees the same abandoned draft')
  const recoveredDraft = await write(`${draftPath}/recover`, { request_id: 'recover-1' })
  assert.equal(recoveredDraft.status, 200)
  assert.deepEqual(recoveredDraft.body.document, beforeCrash.document)
  assert.deepEqual(recoveredDraft.body.session, { ...beforeCrash.session, draft_revision: 3 })
  assert.equal(recoveredDraft.body.recovery, null)
  const redoneDraft = await write(`${draftPath}/redo`, { request_id: 'draft-redo', expected_revision: 3 })
  assert.equal(redoneDraft.body.document.title, 'Renamed')
  const grown = await write(`${draftPath}/transactions`, {
    request_id: 'draft-edit-3',
    expected_revision: 4,
    commands: [{ op: 'add_atom', element: 'N', position: { x: 0, y: 40 } }],
  })
  assert.equal(grown.body.document.atoms.at(-1).id, 'a4', 'identifiers continue after the draft')
  await write(`${draftPath}/save`, { request_id: 'draft-save', expected_revision: 5 })
  assert.ok(!existsSync(draftFile), 'saving removes the draft')
  await restartApi()
  assert.equal((await call(draftPath)).body.recovery, null, 'a saved draft never comes back')

  // Discarding a draft after a crash: it is gone for good.
  await write(`${draftPath}/transactions`, {
    request_id: 'draft-edit-4',
    expected_revision: 5,
    commands: [{ op: 'delete_atoms', atoms: ['a4'] }],
  })
  await write(`${draftPath}/autosave`, { request_id: 'auto-2' })
  await restartApi()
  const dropped = await write(`${draftPath}/discard-draft`, { request_id: 'discard-1' })
  assert.deepEqual(dropped.body, { api_version: 'v1', id: draftDoc })
  assert.ok(!existsSync(draftFile))
  await restartApi()
  const afterDiscardDraft = (await call(draftPath)).body
  assert.equal(afterDiscardDraft.recovery, null)
  assert.equal(afterDiscardDraft.document.atoms.length, 4, 'the saved document is unchanged')

  // A draft whose base was saved over by another writer is offered only as a copy.
  await write(`${draftPath}/transactions`, {
    request_id: 'draft-edit-5',
    expected_revision: 5,
    commands: [{ op: 'rename', title: 'Unsaved in the API' }],
  })
  await write(`${draftPath}/autosave`, { request_id: 'auto-3' })
  const draftContent = (await call(draftPath)).body.document
  await stop(api.child, 'SIGKILL')
  const cliCommit = cli('documents', 'apply', draftDoc, '--expected-revision', '5', '--json', '--commands',
    JSON.stringify([{ op: 'rename', title: 'Saved by the CLI' }]))
  assert.equal(cliCommit.status, 0)
  await restartApi('SIGTERM')
  assert.equal((await call(draftPath)).body.recovery.state, 'outdated')
  const refusedRecovery = await write(`${draftPath}/recover`, { request_id: 'recover-2' })
  assert.deepEqual([refusedRecovery.status, refusedRecovery.body.code, refusedRecovery.body.current_revision], [409, 'draft_outdated', 6])
  const recoveredCopy = await write(`${draftPath}/recover-as-copy`, { request_id: 'recover-copy-1' })
  assert.equal(recoveredCopy.status, 201)
  assert.equal(recoveredCopy.body.document.title, 'Unsaved in the API (recovered)')
  assert.deepEqual(recoveredCopy.body.document.atoms, draftContent.atoms)
  assert.deepEqual(recoveredCopy.body.source, { id: draftDoc, closed: false, discarded_changes: false })
  assert.ok(!existsSync(draftFile))
  assert.equal((await call(draftPath)).body.document.title, 'Saved by the CLI')

  // An unreadable draft is reported and can only be discarded.
  writeFileSync(draftFile, '{"format": "chemifree.draft", "trunc')
  assert.equal((await call(draftPath)).body.recovery.state, 'unreadable')
  const unreadableRecover = await write(`${draftPath}/recover`, { request_id: 'recover-3' })
  assert.deepEqual([unreadableRecover.status, unreadableRecover.body.code], [500, 'document_unreadable'])
  assert.equal((await write(`${draftPath}/discard-draft`, { request_id: 'discard-2' })).status, 200)
  assert.ok(!existsSync(draftFile))

  // A failed autosave keeps the session's changes and the saved file; a retry succeeds. The
  // drafts directory is read-only before the edit, so the service cannot draft it on its own.
  const writable = process.getuid?.() !== 0 // Permissions do not stop root.
  const draftsDir = join(dataDir, 'drafts')
  if (writable) chmodSync(draftsDir, 0o500)
  await write(`${draftPath}/transactions`, {
    request_id: 'draft-edit-6',
    expected_revision: 6,
    commands: [{ op: 'rename', title: 'Autosave retry' }],
  })
  if (writable) {
    const failedAutosave = await write(`${draftPath}/autosave`, { request_id: 'auto-4' })
    chmodSync(draftsDir, 0o700)
    assert.deepEqual([failedAutosave.status, failedAutosave.body.code], [503, 'storage_failed'])
    assert.ok(!existsSync(draftFile))
    assert.equal((await call(draftPath)).body.session.unsaved_changes, true)
  }
  assert.equal((await write(`${draftPath}/autosave`, { request_id: 'auto-4' })).body.session.draft_revision, 7)

  // ── Save as copy ───────────────────────────────────────────────────────────────────────
  const originalBytes = readFileSync(documentFile)
  const copied = await write(`${draftPath}/save-as`, { request_id: 'copy-1', expected_revision: 7 })
  assert.equal(copied.status, 201)
  const copyId = copied.body.document.id
  assert.notEqual(copyId, draftDoc)
  assert.equal(copied.body.document.title, 'Autosave retry (copy)')
  assert.deepEqual(copied.body.source, { id: draftDoc, closed: true, discarded_changes: true })
  assert.deepEqual(readFileSync(documentFile), originalBytes, 'the original file is untouched')
  assert.ok(!existsSync(draftFile), "the source's draft went with its session")
  assert.deepEqual((await write(`${draftPath}/save-as`, { request_id: 'copy-1', expected_revision: 7 })).body, copied.body)
  const copyPath = `/api/v1/documents/${copyId}`
  await write(`${copyPath}/transactions`, {
    request_id: 'copy-edit',
    expected_revision: 0,
    commands: [{ op: 'delete_atoms', atoms: ['a1'] }],
  })
  await write(`${copyPath}/save`, { request_id: 'copy-save', expected_revision: 1 })
  assert.deepEqual(readFileSync(documentFile), originalBytes, 'editing the copy leaves the original alone')
  assert.equal((await call(draftPath)).body.document.title, 'Saved by the CLI')
  const cliCopy = cli('documents', 'save-as', draftDoc, '--expected-revision', '6', '--title', 'CLI copy', '--json')
  assert.equal(cliCopy.status, 0)
  assert.deepEqual(cliCopy.body.source, { id: draftDoc, closed: true, discarded_changes: false })
  assert.deepEqual((await call(`/api/v1/documents/${cliCopy.body.document.id}`)).body.document, cliCopy.body.document, 'HTTP = CLI')
  const staleCopy = cli('documents', 'save-as', draftDoc, '--expected-revision', '5', '--json')
  assert.deepEqual([staleCopy.status, staleCopy.body.code], [1, 'revision_conflict'])

  // A copy that cannot be written leaves nothing behind; the same request then succeeds.
  if (writable) {
    const documentsDir = join(dataDir, 'documents')
    const countBefore = (await call('/api/v1/documents')).body.documents.length
    const shown = (await call(draftPath)).body.document.revision
    chmodSync(documentsDir, 0o500)
    const failedCopy = await write(`${draftPath}/save-as`, { request_id: 'copy-2', expected_revision: shown })
    chmodSync(documentsDir, 0o700)
    assert.deepEqual([failedCopy.status, failedCopy.body.code], [503, 'storage_failed'])
    assert.equal((await call('/api/v1/documents')).body.documents.length, countBefore)
    const retriedCopy = await write(`${draftPath}/save-as`, { request_id: 'copy-2', expected_revision: shown })
    assert.equal(retriedCopy.status, 201)
    assert.equal((await call('/api/v1/documents')).body.documents.length, countBefore + 1)
  }

  // A copy whose source draft cannot be removed (a real permission error on drafts/): the copy
  // is committed, and the source session stays open with its unsaved changes and its draft,
  // which the reply reports as closed: false.
  if (writable) {
    const shown = (await call(draftPath)).body.document.revision
    await write(`${draftPath}/transactions`, {
      request_id: 'left-open-edit',
      expected_revision: shown,
      commands: [{ op: 'rename', title: 'Left open' }],
    })
    const drafted = (await write(`${draftPath}/autosave`, { request_id: 'left-open-auto' })).body
    const draftBytes = readFileSync(draftFile)
    const storedBytes = readFileSync(documentFile)
    const draftsDir = join(dataDir, 'drafts')
    chmodSync(draftsDir, 0o500)
    let leftOpen
    try {
      leftOpen = await write(`${draftPath}/save-as`, { request_id: 'left-open-copy', expected_revision: drafted.document.revision })
    } finally {
      chmodSync(draftsDir, 0o700)
    }
    assert.equal(leftOpen.status, 201)
    assert.deepEqual(leftOpen.body.source, { id: draftDoc, closed: false, discarded_changes: false })
    assert.equal(leftOpen.body.document.title, 'Left open (copy)')
    assert.deepEqual(readFileSync(draftFile), draftBytes, "the source's draft is kept")
    assert.deepEqual(readFileSync(documentFile), storedBytes, "the source's file is untouched")
    const source = (await call(draftPath)).body
    assert.deepEqual(
      [source.document.title, source.session.unsaved_changes, source.session.draft_revision, source.recovery],
      ['Left open', true, drafted.document.revision, null],
      'the source session keeps its changes and still owns its draft',
    )
    const copyNow = (await call(`/api/v1/documents/${leftOpen.body.document.id}`)).body
    assert.deepEqual(copyNow.document, leftOpen.body.document, 'the copy is committed and opens as returned')
    // With the permission back, saving the source commits it and removes its draft.
    await write(`${draftPath}/save`, { request_id: 'left-open-save', expected_revision: drafted.document.revision })
    assert.ok(!existsSync(draftFile))
  }

  // ── Storage feedback ──────────────────────────────────────────────────────────────────
  // The API's save of a document pauses inside its save lock, as a slow disk would. While it
  // does: asked about again, that save is reported as running at once; requests queued
  // behind it wait 3 s for the document's turn and fail as busy; a CLI save of the same
  // document waits 5 s for the lock and fails as busy. None of them changes anything, and
  // each is answered within the time budget. Afterwards, asking about the save again returns
  // its committed reply without writing again.
  await restartApi('SIGTERM', { [DELAY]: '15000' })
  const busyDoc = cli('documents', 'create', '--title', 'Busy', '--json').body.document.id
  const busyPath = `/api/v1/documents/${busyDoc}`
  const busyFile = join(dataDir, 'documents', `${busyDoc}.json`)
  const busyLock = join(dataDir, 'locks', `${busyDoc}.lock`)
  await write(`${busyPath}/transactions`, {
    request_id: 'busy-edit',
    expected_revision: 0,
    commands: [{ op: 'rename', title: 'Busy, edited' }],
  })
  const busyBytes = readFileSync(busyFile)
  const documentCount = () => readdirSync(join(dataDir, 'documents')).filter((name) => name.endsWith('.json')).length
  const busyDocuments = documentCount()
  const timed = async (request) => {
    const started = performance.now()
    const result = await request
    return { ...result, ms: performance.now() - started }
  }
  const pausedSave = write(`${busyPath}/save`, { request_id: 'busy-save', expected_revision: 1 }, 30_000)
  await waitUntil(() => lockTaken(busyLock), 'the paused save to take its document lock')
  const asked = await timed(write(`${busyPath}/save`, { request_id: 'busy-save', expected_revision: 1 }))
  assert.deepEqual([asked.status, asked.body.code], [409, 'request_in_progress'])
  assert.ok(asked.ms < 1_000, `answered at once (${Math.round(asked.ms)} ms)`)
  const cliSave = cliProcess(['documents', 'apply', busyDoc, '--expected-revision', '0', '--json', '--commands',
    JSON.stringify([{ op: 'rename', title: 'From the CLI' }])])
  const queued = await Promise.all([
    timed(write(`${busyPath}/save`, { request_id: 'busy-save-2', expected_revision: 1 }, 15_000)),
    timed(write(`${busyPath}/autosave`, { request_id: 'busy-autosave' }, 15_000)),
    timed(write(`${busyPath}/save-as`, { request_id: 'busy-copy', expected_revision: 1 }, 15_000)),
  ])
  for (const reply of queued) {
    assert.deepEqual([reply.status, reply.body.code, reply.body.reason], [503, 'storage_failed', 'busy'])
    assert.ok(reply.ms < 8_500, `answered within the time budget (${Math.round(reply.ms)} ms)`)
  }
  const cliBusy = await cliSave.done
  assert.deepEqual([cliBusy.status, cliBusy.body.code, cliBusy.body.reason], [1, 'storage_failed', 'busy'])
  assert.ok(cliBusy.ms < 8_500, `the CLI gave up within the time budget (${cliBusy.ms} ms)`)
  assert.ok(lockHeld(busyLock), 'the paused save was still running')
  assert.deepEqual(readFileSync(busyFile), busyBytes, 'nothing was committed meanwhile')
  assert.equal(documentCount(), busyDocuments, 'no copy was made')
  assert.ok(!existsSync(join(dataDir, 'drafts', `${busyDoc}.json`)), 'no draft was written')
  const busySaved = await pausedSave
  assert.deepEqual([busySaved.status, busySaved.body.session.unsaved_changes], [200, false])
  const committedAt = statSync(busyFile).mtimeMs
  const askedAgain = await timed(write(`${busyPath}/save`, { request_id: 'busy-save', expected_revision: 1 }))
  assert.deepEqual(askedAgain.body, busySaved.body, 'the committed reply')
  assert.ok(askedAgain.ms < 1_000, `replayed, not saved again (${Math.round(askedAgain.ms)} ms)`)
  assert.equal(statSync(busyFile).mtimeMs, committedAt, 'not written again')
  assert.equal(JSON.parse(readFileSync(busyFile, 'utf8')).document.title, 'Busy, edited')
  await restartApi('SIGTERM')

  // Read-only storage: the save fails with reason read_only and writes nothing. Permissions
  // do not stop root, so this step is skipped then.
  if (process.getuid?.() !== 0) {
    await write(`${busyPath}/transactions`, {
      request_id: 'read-only-edit',
      expected_revision: 1,
      commands: [{ op: 'rename', title: 'Read-only attempt' }],
    })
    const readOnlyBytes = readFileSync(busyFile)
    const documentsDir = join(dataDir, 'documents')
    chmodSync(documentsDir, 0o500)
    let readOnly
    try {
      readOnly = await write(`${busyPath}/save`, { request_id: 'read-only-save', expected_revision: 2 })
    } finally {
      chmodSync(documentsDir, 0o700)
    }
    assert.deepEqual([readOnly.status, readOnly.body.code, readOnly.body.reason], [503, 'storage_failed', 'read_only'])
    assert.deepEqual(readFileSync(busyFile), readOnlyBytes, 'nothing was written')
    assert.equal((await call(busyPath)).body.session.unsaved_changes, true, 'the session kept its changes')
    const writable = await write(`${busyPath}/save`, { request_id: 'read-only-save', expected_revision: 2 })
    assert.equal(writable.status, 200)
  }

  // At the 64-session limit, recovering a draft as a copy evicts the clean source session when
  // every other session holds unsaved work, and says so.
  const fullSource = (await write('/api/v1/documents', { request_id: 'full-source', title: 'Full table' })).body.document.id
  const fullPath = `/api/v1/documents/${fullSource}`
  await write(`${fullPath}/transactions`, {
    request_id: 'full-edit',
    expected_revision: 0,
    commands: [{ op: 'add_atom', element: 'S', position: { x: 0, y: 0 } }],
  })
  await write(`${fullPath}/autosave`, { request_id: 'full-auto' })
  await restartApi()
  const fullFile = join(dataDir, 'documents', `${fullSource}.json`)
  const fullBytes = readFileSync(fullFile)
  assert.equal((await call(fullPath)).body.recovery.state, 'recoverable')
  for (let index = 1; index < 64; index += 1) {
    const busy = (await write('/api/v1/documents', { request_id: `busy-${index}` })).body.document.id
    await write(`/api/v1/documents/${busy}/transactions`, {
      request_id: `busy-edit-${index}`,
      expected_revision: 0,
      commands: [{ op: 'rename', title: `Busy ${index}` }],
    })
  }
  const openBefore = (await call('/api/v1/documents')).body.documents.filter((document) => document.open)
  assert.equal(openBefore.length, 64)
  const fullCopy = await write(`${fullPath}/recover-as-copy`, { request_id: 'full-copy' })
  assert.equal(fullCopy.status, 201)
  assert.deepEqual(fullCopy.body.source, { id: fullSource, closed: true, discarded_changes: false })
  assert.deepEqual(fullCopy.body.document.atoms.map((atom) => atom.element), ['S'])
  const openAfter = (await call('/api/v1/documents')).body.documents.filter((document) => document.open)
  assert.deepEqual(
    [openAfter.length, openAfter.some((document) => document.id === fullSource), openAfter.some((document) => document.id === fullCopy.body.document.id)],
    [64, false, true],
  )
  assert.deepEqual(readFileSync(fullFile), fullBytes, "the source's commit is untouched")
  assert.ok(!existsSync(join(dataDir, 'drafts', `${fullSource}.json`)), 'the draft went into the copy')

  // ── Document list search and sort, rename, trash ───────────────────────────────────────
  const library = {}
  for (const [index, title] of ['Library alpha', 'Library beta', 'Library gamma', 'Other delta'].entries()) {
    const libraryCreated = await write('/api/v1/documents', { request_id: `lib-${index}`, title })
    assert.equal(libraryCreated.status, 201, JSON.stringify(libraryCreated.body))
    library[title] = libraryCreated.body.document.id
  }
  const titles = (body) => body.documents.map((item) => item.title)
  const searched = (await call('/api/v1/documents?query=LIBRARY&sort=title')).body
  assert.deepEqual(titles(searched), ['Library alpha', 'Library beta', 'Library gamma'], 'search ignores case')
  assert.deepEqual(
    titles(cli('documents', 'list', '--query', 'library', '--json').body),
    titles(searched),
    'HTTP search = CLI search',
  )
  assert.deepEqual([(await call('/api/v1/documents?sort=newest')).status], [422], 'unknown sort is refused')
  // Renaming commits at once; it is the newest save, so it sorts first by recency. Recency is
  // the stored file's modification time, a wall-clock time that a clock adjustment can move
  // backward, so the library is first made an hour old rather than relying on the gap between
  // writes.
  const anHourAgo = new Date(Date.now() - 3_600_000)
  for (const id of Object.values(library)) {
    utimesSync(join(dataDir, 'documents', `${id}.json`), anHourAgo, anHourAgo)
  }
  const renamed = await write(`/api/v1/documents/${library['Library beta']}/rename`, {
    request_id: 'rename-beta',
    expected_revision: 0,
    title: 'Library beta, renamed',
  })
  assert.deepEqual([renamed.status, renamed.body.document.revision, renamed.body.session.unsaved_changes], [200, 1, false])
  assert.equal(cli('documents', 'show', library['Library beta'], '--json').body.document.title, 'Library beta, renamed')
  const recent = (await call('/api/v1/documents?query=library&sort=recent')).body
  assert.equal(recent.documents[0].title, 'Library beta, renamed', 'most recently saved first')
  assert.deepEqual(
    titles(cli('documents', 'list', '--query', 'library', '--sort', 'recent', '--json').body),
    titles(recent),
    'HTTP order = CLI order',
  )

  // Deleting over HTTP: the CLI sees it in the trash, not among the documents.
  const alpha = library['Library alpha']
  await write(`/api/v1/documents/${alpha}/transactions`, {
    request_id: 'alpha-edit',
    expected_revision: 0,
    commands: [{ op: 'rename', title: 'Library alpha, edited' }],
  })
  const unsavedDelete = await write(`/api/v1/documents/${alpha}/delete`, { request_id: 'alpha-delete-0', expected_revision: 1 })
  assert.deepEqual([unsavedDelete.status, unsavedDelete.body.code], [409, 'unsaved_changes'])
  await write(`/api/v1/documents/${alpha}/save`, { request_id: 'alpha-save', expected_revision: 1 })
  const deleted = await write(`/api/v1/documents/${alpha}/delete`, { request_id: 'alpha-delete', expected_revision: 1 })
  assert.deepEqual(deleted.body, { api_version: 'v1', id: alpha, title: 'Library alpha, edited' })
  assert.ok(!existsSync(join(dataDir, 'documents', `${alpha}.json`)) && existsSync(join(dataDir, 'trash', `${alpha}.json`)))
  assert.ok(!cli('documents', 'list', '--json').body.documents.some((item) => item.id === alpha))
  const trashHttp = (await call('/api/v1/trash')).body
  assert.deepEqual(trashHttp, cli('documents', 'trash', '--json').body, 'HTTP trash = CLI trash')
  assert.deepEqual(trashHttp.documents.map((item) => [item.id, item.revision]), [[alpha, 1]])
  assert.equal((await call(`/api/v1/documents/${alpha}`)).status, 404)

  // Deleting with the CLI: the API's clean copy closes instead of showing it as stored, and
  // the API's unsaved copy of another document cannot re-create it by saving or drafting.
  const gamma = library['Library gamma']
  await call(`/api/v1/documents/${gamma}`)
  assert.equal(cli('documents', 'delete', gamma, '--expected-revision', '0', '--json').status, 0)
  assert.equal((await call(`/api/v1/documents/${gamma}`)).status, 404, 'the clean copy closed')
  const delta = library['Other delta']
  await write(`/api/v1/documents/${delta}/transactions`, {
    request_id: 'delta-edit',
    expected_revision: 0,
    commands: [{ op: 'rename', title: 'Unsaved in the API' }],
  })
  assert.equal(cli('documents', 'delete', delta, '--expected-revision', '0', '--json').status, 0,
    'without a draft, the CLI cannot see the API session')
  const staleSave = await write(`/api/v1/documents/${delta}/save`, { request_id: 'delta-save', expected_revision: 1 })
  assert.deepEqual([staleSave.status, staleSave.body.code], [409, 'save_conflict'])
  const staleDraft = await write(`/api/v1/documents/${delta}/autosave`, { request_id: 'delta-draft' })
  assert.deepEqual([staleDraft.status, staleDraft.body.code], [404, 'document_not_found'])
  assert.ok(!existsSync(join(dataDir, 'documents', `${delta}.json`)), 'not re-created')
  assert.ok(!existsSync(join(dataDir, 'drafts', `${delta}.json`)), 'no draft outlives it')
  const rescued = await write(`/api/v1/documents/${delta}/save-as`, { request_id: 'delta-copy', expected_revision: 1 })
  assert.equal(rescued.body.document.title, 'Unsaved in the API (copy)', 'the unsaved work can still be kept')

  // Drafts block a delete: the API's own (in use by a running process), then an abandoned one.
  const beta = library['Library beta']
  await write(`/api/v1/documents/${beta}/transactions`, {
    request_id: 'beta-edit',
    expected_revision: 1,
    commands: [{ op: 'rename', title: 'Library beta, drafted' }],
  })
  await write(`/api/v1/documents/${beta}/autosave`, { request_id: 'beta-draft' })
  const betaInUse = cli('documents', 'delete', beta, '--expected-revision', '1', '--json')
  assert.deepEqual([betaInUse.status, betaInUse.body.code], [1, 'draft_in_use'])
  await restartApi() // SIGKILL: the draft is abandoned.
  const pendingTrash = cli('documents', 'delete', beta, '--expected-revision', '1', '--json')
  assert.deepEqual([pendingTrash.status, pendingTrash.body.code], [1, 'recovery_pending'])
  assert.ok(existsSync(join(dataDir, 'documents', `${beta}.json`)), 'still stored with its draft')

  // A process killed in the middle of a delete leaves the document stored, not half-trashed.
  const crashing = (await write('/api/v1/documents', { request_id: 'crash-delete-create', title: 'Interrupted delete' })).body.document.id
  const killed = cliProcess(['documents', 'delete', crashing, '--expected-revision', '0', '--json'], { [DELAY]: '20000' })
  const stamp = join(dataDir, 'trash', `${crashing}.deleted`)
  await waitUntil(() => existsSync(stamp), 'the delete to write its stamp') // Inside the delete: the stamp precedes the move.
  killed.child.kill('SIGKILL')
  await killed.done
  assert.ok(existsSync(join(dataDir, 'documents', `${crashing}.json`)), 'still stored')
  assert.ok(!cli('documents', 'trash', '--json').body.documents.some((item) => item.id === crashing), 'not listed in the trash')
  assert.equal(cli('documents', 'delete', crashing, '--expected-revision', '0', '--json').status, 0, 'deletable afterwards')

  // Restoring brings the document back as it was trashed.
  const restored = await write(`/api/v1/trash/${alpha}/restore`, { request_id: 'alpha-restore' })
  assert.deepEqual(restored.body, { api_version: 'v1', id: alpha, title: 'Library alpha, edited' })
  assert.deepEqual((await write(`/api/v1/trash/${alpha}/restore`, { request_id: 'alpha-restore' })).body, restored.body, 'replayed')
  const again = await write(`/api/v1/trash/${alpha}/restore`, { request_id: 'alpha-restore-2' })
  assert.deepEqual([again.status, again.body.code], [404, 'document_not_found'])
  assert.equal(cli('documents', 'show', alpha, '--json').body.document.title, 'Library alpha, edited')
  assert.equal(cli('documents', 'restore', gamma, '--json').status, 0)
  assert.equal((await call(`/api/v1/documents/${gamma}`)).body.document.title, 'Library gamma')

  // ── Drafts written by the service, with no client asking ─────────────────────────────────
  /** Reads `path` until `done` holds for its session, or fails after `ms` with the last one. */
  async function untilSession(path, done, ms) {
    const deadline = performance.now() + ms
    for (;;) {
      const { session } = (await call(path)).body
      if (done(session)) return session
      if (performance.now() > deadline) assert.fail(`session did not reach the expected state: ${JSON.stringify(session)}`)
      await sleep(100)
    }
  }
  // Quiet period (2 s) plus the writer's tick, with room for a loaded machine.
  const DRAFTED_WITHIN = 6_000
  const unattended = (await write('/api/v1/documents', { request_id: 'unattended-create', title: 'Unattended' })).body
  const unattendedPath = `/api/v1/documents/${unattended.document.id}`
  const unattendedDraft = join(draftsDir, `${unattended.document.id}.json`)
  const unattendedEdited = (await write(`${unattendedPath}/transactions`, { ...draw, request_id: 'unattended-edit' })).body
  assert.ok(!existsSync(unattendedDraft), 'not drafted before the quiet period')
  await untilSession(unattendedPath, (session) => session.draft_revision === 1, DRAFTED_WITHIN)
  assert.ok(existsSync(unattendedDraft))
  await restartApi() // SIGKILL: the drafted work survives a crash.
  assert.equal((await call(unattendedPath)).body.recovery.state, 'recoverable')
  const unattendedRecovered = await write(`${unattendedPath}/recover`, { request_id: 'unattended-recover' })
  assert.deepEqual(unattendedRecovered.body.document, unattendedEdited.document, 'recovered exactly as edited')
  assert.equal(unattendedRecovered.body.session.undo_depth, 1)

  // A normal stop drafts unsaved work at once instead of losing the quiet period's worth.
  await write(`${unattendedPath}/transactions`, {
    request_id: 'unattended-rename',
    expected_revision: 1,
    commands: [{ op: 'rename', title: 'Drafted at stop' }],
  })
  await restartApi('SIGTERM')
  assert.equal((await call(unattendedPath)).body.recovery.revision, 2, 'the stop drafted the last edit')
  await write(`${unattendedPath}/recover`, { request_id: 'unattended-recover-2' })

  // Continuous edits cannot postpone a draft past the maximum wait (10 s).
  const editing = performance.now()
  let continuousRevision = 2
  let continuous
  for (;;) {
    continuous = (await write(`${unattendedPath}/transactions`, {
      request_id: `unattended-continuous-${continuousRevision}`,
      expected_revision: continuousRevision,
      commands: [{ op: 'rename', title: `Edit ${continuousRevision}` }],
    })).body.session
    continuousRevision += 1
    if (continuous.draft_revision !== 2) break
    assert.ok(performance.now() - editing < 13_000, 'drafted while edits continue')
    await sleep(400)
  }
  const waited = Math.round(performance.now() - editing)
  assert.ok(waited >= 9_500, `not drafted before the maximum wait (${waited} ms): ${JSON.stringify(continuous)}`)

  // A failed draft is retried on its own once storage recovers, and reported meanwhile.
  if (writable) {
    chmodSync(draftsDir, 0o500)
    let failing
    try {
      await write(`${unattendedPath}/transactions`, {
        request_id: 'unattended-blocked',
        expected_revision: continuousRevision,
        commands: [{ op: 'rename', title: 'Drafted after a failure' }],
      })
      failing = await untilSession(unattendedPath, (session) => session.draft_failure !== null, DRAFTED_WITHIN)
    } finally {
      chmodSync(draftsDir, 0o700)
    }
    assert.equal(failing.draft_failure.attempts, 1)
    assert.deepEqual(
      [failing.draft_failure.code, failing.draft_failure.reason],
      ['storage_failed', 'read_only'],
      'the record names the failure as the v1 error envelope does',
    )
    const retried = await untilSession(
      unattendedPath,
      (session) => session.draft_revision === continuousRevision + 1,
      DRAFTED_WITHIN,
    )
    assert.equal(retried.draft_failure, null, 'the retry clears the failure')
  }

  // Operation contract 1: the same requests get the same replies over HTTP and from one CLI
  // process (whose sessions last as long as it runs), apart from the generated document ID.
  {
    const operations = spawn(cliPath, ['operations'], { env, stdio: ['pipe', 'pipe', 'inherit'] })
    running.add(operations)
    const replies = []
    const waiting = []
    let pendingText = ''
    operations.stdout.on('data', (data) => {
      pendingText += data
      for (let end = pendingText.indexOf('\n'); end >= 0; end = pendingText.indexOf('\n')) {
        const line = pendingText.slice(0, end)
        pendingText = pendingText.slice(end + 1)
        const reply = JSON.parse(line)
        if (waiting.length > 0) waiting.shift()(reply)
        else replies.push(reply)
      }
    })
    /** Sends one line to the CLI and resolves with its reply. */
    const viaCli = (line) =>
      new Promise((resolveReply) => {
        waiting.push(resolveReply)
        operations.stdin.write(`${line}\n`)
      })
    const viaHttp = async (text, headers = auth) => {
      const response = await fetch(`${api.baseUrl}/api/v1/operations`, {
        method: 'POST',
        headers: { 'content-type': 'application/json', ...headers },
        body: text,
        signal: AbortSignal.timeout(5_000),
      })
      assert.equal(response.headers.get('access-control-allow-origin'), null)
      return { status: response.status, body: await response.json() }
    }
    const request = (id, operation, parameters) => {
      assert.match(id, /^[A-Za-z0-9_-]{1,64}$/, 'operation fixture must use a valid request_id')
      return JSON.stringify({ contract: 1, request_id: id, profile: 'preserve-semantics', operation, parameters })
    }
    let httpDoc
    let cliDoc
    /** Sends `build(documentId)` both ways and checks that the replies agree. */
    const both = async (build, status = 200) => {
      const http = await viaHttp(build(httpDoc))
      const viaLine = await viaCli(build(cliDoc))
      assert.equal(http.status, status, JSON.stringify(http.body))
      const masked = (reply, id) => JSON.parse(JSON.stringify(reply).replaceAll(id ?? '\u0000', '<document>'))
      assert.deepEqual(masked(http.body, httpDoc), masked(viaLine, cliDoc), 'HTTP operation = CLI operation')
      return http.body
    }

    const catalog = await both(() => request('op-caps', 'capabilities.inspect', {}))
    assert.deepEqual(catalog.result, (await call('/api/v1/capabilities')).body.operation_catalog)
    assert.equal(catalog.result.operations.length, 45, 'HTTP and CLI expose all operations, including the template replacement pair and the two page operation pairs and the geometry inspection')
    for (const id of ['document.template_replace_plan', 'document.template_replace']) {
      const entries = catalog.result.operations.filter((operation) => operation.id === id)
      assert.equal(entries.length, 1, `${id} must appear exactly once`)
      assert.equal(entries[0].representation, 'supported', id)
      assert.equal(entries[0].execution, 'executable', id)
    }
    {
      const cdxml = '\ufeff<CDXML><page id="1"><fragment id="2"><n id="3" p="1 2" Element="8"/></fragment><t id="4"><s>α</s></t></page></CDXML>'
      const readCdxml = await both(() => request('rich-read', 'document.import', { mode: 'read', format: 'cdxml', source: cdxml }))
      assert.equal(readCdxml.result.choices[0].fragment_id, 2)
      const writeCdxml = await both(() => request('rich-write', 'document.export', {
        format: 'cdxml', document: readCdxml.result.document, original: cdxml,
      }))
      assert.equal(writeCdxml.result.content, cdxml, 'unchanged rich CDXML preserves its BOM and content')
      const project = { format: 'cdxml', source: cdxml, title: 'Projected parity', page_id: 1, fragment_id: 2 }
      const previewRequest = request('rich-preview', 'document.import', { mode: 'preview', ...project })
      const httpPreview = (await viaHttp(previewRequest)).body
      const cliPreview = await viaCli(previewRequest)
      assert.deepEqual(httpPreview.result.document.atoms, cliPreview.result.document.atoms)
      assert.deepEqual(httpPreview.loss_report, cliPreview.loss_report)
      assert.equal(httpPreview.result.document.atoms[0].element, 'O')
      for (const [send, preview] of [[async (text) => (await viaHttp(text)).body, httpPreview], [viaCli, cliPreview]]) {
        const createRich = request('rich-create', 'document.import', {
          mode: 'create', ...project, preview_digest: preview.result.preview_digest, accept_loss: true,
        })
        const result = await send(createRich)
        assert.equal(result.result.document.atoms[0].element, 'O')
        assert.equal(result.result.interchange_mapping.atoms[0].source_id, 3)
        assert.deepEqual(await send(createRich), result, 'a repeated projection creation replays the first result')
      }
    }
    const propertiesSupport = catalog.result.operations.find((operation) => operation.id === 'chem.properties')
    assert.deepEqual(propertiesSupport.sub_operations.map(({ id, execution }) => [id, execution]), [
      ['formula', 'executable'], ['mass', 'requires_data'], ['isotope_distribution', 'requires_data'],
    ], 'HTTP and CLI distinguish formula from data-backed properties with no DATA')
    const textCatalog = spawnSync(cliPath, ['capabilities'], { env, encoding: 'utf8' })
    assert.equal(textCatalog.status, 0)
    assert.match(textCatalog.stdout, /^  chem\.properties\/formula: executable$/m)
    assert.match(textCatalog.stdout, /^  chem\.properties\/mass: requires_data$/m)
    assert.match(textCatalog.stdout, /^  chem\.properties\/isotope_distribution: requires_data$/m)
    const create = request('op-create', 'document.create', { title: 'Operations parity' })
    httpDoc = (await viaHttp(create)).body.result.document.id
    cliDoc = (await viaCli(create)).result.document.id
    const edit = (id) =>
      request('op-edit', 'document.transaction', {
        document_id: id,
        expected_revision: 0,
        commands: [{ op: 'add_atom', element: 'C', position: { x: 0, y: 0 } }],
      })
    assert.equal((await both(edit)).document_revision, 1)
    assert.equal((await both(edit)).document_revision, 1, 'a repeated request ID replays its reply')
    const valence = await both((id) => request('op-valence', 'chem.validate', { document_id: id }))
    assert.equal(valence.model_id, 'chemifree-valence-3')
    assert.deepEqual(valence.result.atoms, [{ atom_id: 'a1', bond_order_sum: 0, hydrogens: 4, status: 'valid', reason: null }])
    assert.equal(valence.result.snapshot.document.atoms[0].element, 'C')
    assert.equal(valence.result.snapshot.session.undo_depth, 1)
    const rings = await both((id) => request('op-rings', 'chem.aromaticity', { document_id: id }))
    assert.equal(rings.model_id, 'chemifree-aromaticity-2')
    assert.deepEqual(rings.result.systems, [])
    assert.equal(rings.result.snapshot.document.atoms[0].element, 'C')
    const unchanged = await both((id) => request('op-kekule', 'chem.aromaticity_convert', { document_id: id, expected_revision: 1, to: 'kekule' }))
    assert.equal(unchanged.model_id, 'chemifree-aromaticity-2')
    assert.equal(unchanged.document_revision, 1, 'a conversion with no aromatic bonds is a no-op')
    // A time limit of 0 is always exceeded, so HTTP and CLI give the same refusal on any machine.
    const stopped = await both((id) => request('op-limit', 'chem.aromaticity_convert', { document_id: id, expected_revision: 1, to: 'kekule', time_limit_ms: 0 }))
    assert.equal(stopped.outcome, 'error')
    assert.equal(stopped.diagnostics[0].code, 'time_limit')
    assert.deepEqual(stopped.diagnostics[0].details, { limit_ms: 0 }, 'only the limit is reported, never an elapsed time')
    const tooLong = await both((id) => request('op-limit-max', 'chem.aromaticity_convert', { document_id: id, expected_revision: 1, to: 'kekule', time_limit_ms: 8001 }))
    assert.equal(tooLong.diagnostics[0].code, 'invalid_request')
    assert.equal(tooLong.diagnostics[0].path, 'parameters.time_limit_ms')
    assert.deepEqual(tooLong.diagnostics[0].details, { maximum_ms: 8000 })
    // The four inspections and chem.stereo take the same time_limit_ms and bounds as the conversion above, through both adapters with no CLI flag.
    const timedInspections = [
      ['chem.aromaticity', (id) => ({ document_id: id }), 'chemifree-aromaticity-2'],
      ['chem.identity', (id) => ({ document_id: id, other_document_id: id, mode: 'recorded' }), 'chemifree-recorded-graph-1'],
      ['chem.substructure', (id) => ({ query_document_id: id, target_document_id: id }), 'chemifree-substructure-1'],
      ['chem.properties', (id) => ({ document_id: id, scope: 'molecule', property: 'formula' }), 'chemifree-properties-1'],
      ['chem.stereo', (id) => ({ document_id: id }), 'chemifree-stereo-1'],
    ]
    for (const [operation, inspection, modelId] of timedInspections) {
      const name = operation.replace('chem.', '')
      // The catalog note of each timed operation names the time limit.
      assert.match(
        catalog.result.operations.find((entry) => entry.id === operation).note,
        /under a time limit \(time_limit_ms\)/,
        `${operation} names its time limit in the catalog`,
      )
      const atZero = await both((id) => request(`op-limit-${name}`, operation, { ...inspection(id), time_limit_ms: 0 }))
      assert.deepEqual(
        [atZero.outcome, atZero.model_id, atZero.result, atZero.diagnostics[0].code, atZero.diagnostics[0].details],
        ['error', modelId, null, 'time_limit', { limit_ms: 0 }],
        `${operation} stops at time_limit_ms 0`,
      )
      const aboveMaximum = await both((id) => request(`op-limit-max-${name}`, operation, { ...inspection(id), time_limit_ms: 8001 }))
      assert.deepEqual(
        [aboveMaximum.outcome, aboveMaximum.model_id, aboveMaximum.diagnostics[0].code, aboveMaximum.diagnostics[0].path, aboveMaximum.diagnostics[0].details],
        ['error', modelId, 'invalid_request', 'parameters.time_limit_ms', { maximum_ms: 8000 }],
        `${operation} refuses time_limit_ms 8001`,
      )
      // The maximum is accepted, and a limit the inspection does not reach leaves its result unchanged.
      const atMaximum = await both((id) => request(`op-limit-ok-${name}`, operation, { ...inspection(id), time_limit_ms: 8000 }))
      assert.equal(atMaximum.outcome, 'ok', `${operation} completes at time_limit_ms 8000: ${JSON.stringify(atMaximum)}`)
      const withoutLimit = await both((id) => request(`op-limit-unset-${name}`, operation, inspection(id)))
      assert.deepEqual(atMaximum.result, withoutLimit.result, `${operation} returns the same result at time_limit_ms 8000 as without it`)
    }
    // chem.inchi takes the same bound. Only its refusal of a limit above the maximum is asserted: CI has no InChI
    // library, and the refusal comes before the provider is asked, so no computation is expected here.
    const inchiTooLong = await both((id) => request('op-limit-max-inchi', 'chem.inchi', { document_id: id, time_limit_ms: 8001 }))
    assert.deepEqual(
      [inchiTooLong.outcome, inchiTooLong.model_id, inchiTooLong.diagnostics[0].code, inchiTooLong.diagnostics[0].path, inchiTooLong.diagnostics[0].details],
      ['error', 'chemifree-standard-inchi-1', 'invalid_request', 'parameters.time_limit_ms', { maximum_ms: 8000 }],
      'chem.inchi refuses time_limit_ms 8001',
    )
    // SMILES export takes the same time_limit_ms and bounds in both styles, through both adapters with no CLI flag.
    // A drawing export is `partial`, so the maximum is compared with the unset request instead of being asserted `ok`.
    const smilesStyles = [
      ['recorded', 'chemifree-smiles-1'],
      ['canonical', 'chemifree-smiles-canonical-1'],
    ]
    for (const [style, modelId] of smilesStyles) {
      const smilesExport = (name, timing) => both((id) => request(`op-limit-smiles-${style}-${name}`, 'document.export', { format: 'smiles', document_id: id, style, ...timing }))
      const atZero = await smilesExport('zero', { time_limit_ms: 0 })
      assert.deepEqual(
        [atZero.outcome, atZero.model_id, atZero.result, atZero.diagnostics[0].code, atZero.diagnostics[0].details],
        ['error', modelId, null, 'time_limit', { limit_ms: 0 }],
        `SMILES export ${style} stops at time_limit_ms 0`,
      )
      const aboveMaximum = await smilesExport('above', { time_limit_ms: 8001 })
      assert.deepEqual(
        [aboveMaximum.outcome, aboveMaximum.model_id, aboveMaximum.diagnostics[0].code, aboveMaximum.diagnostics[0].path, aboveMaximum.diagnostics[0].details],
        ['error', modelId, 'invalid_request', 'parameters.time_limit_ms', { maximum_ms: 8000 }],
        `SMILES export ${style} refuses time_limit_ms 8001`,
      )
      const atMaximum = await smilesExport('maximum', { time_limit_ms: 8000 })
      const withoutLimit = await smilesExport('unset', {})
      assert.deepEqual(
        [atMaximum.outcome, atMaximum.model_id, atMaximum.result],
        [withoutLimit.outcome, withoutLimit.model_id, withoutLimit.result],
        `SMILES export ${style} at time_limit_ms 8000 matches the unset request`,
      )
    }
    const identity = await both((id) => request('op-identity', 'chem.identity', { document_id: id, other_document_id: id, mode: 'recorded' }))
    assert.equal(identity.model_id, 'chemifree-recorded-graph-1')
    assert.equal(identity.result.comparison.equivalent, true)
    assert.deepEqual(identity.result.identity.numbering, ['a1'])
    assert.deepEqual(identity.result.identity.symmetry, [['a1']])
    // A drawing with no stereo is answered `ok`, and the model says it does not read stereo either way.
    assert.equal(identity.outcome, 'ok')
    assert.deepEqual(identity.loss_report, [])
    assert.deepEqual(identity.result.stereo, { compared: false, source_present: false, other_present: false })
    assert.equal(catalog.result.operations.find((operation) => operation.id === 'chem.substructure').execution, 'executable')
    assert.equal(catalog.result.operations.find((operation) => operation.id === 'chem.stereo').execution, 'executable')
    assert.equal(catalog.result.operations.find((operation) => operation.id === 'chem.cip').execution, 'executable')
    const matched = await both((id) => request('op-substructure', 'chem.substructure', { query_document_id: id, target_document_id: id }))
    assert.equal(matched.model_id, 'chemifree-substructure-1')
    assert.equal(matched.outcome, 'ok')
    assert.deepEqual(matched.loss_report, [])
    assert.deepEqual(matched.result.stereo, { compared: false, query_present: false, target_present: false })
    assert.deepEqual(matched.result.query.document.stereo, { atoms: [], bonds: [], groups: [] })
    assert.deepEqual(matched.result.mappings, [{ atoms: [{ query: 'a1', target: 'a1' }], bonds: [] }])
    assert.equal(matched.result.query.document.revision, 1)
    const unmatched = await both((id) => request('op-substructure-missing', 'chem.substructure', { query_document_id: id, target_document_id: 'no-such-document' }))
    assert.deepEqual([unmatched.outcome, unmatched.diagnostics[0].code, unmatched.result], ['error', 'document_not_found', null])
    const stale = await both((id) => request('op-stale', 'history.undo', { document_id: id, expected_revision: 0 }))
    assert.deepEqual([stale.outcome, stale.diagnostics[0].code], ['error', 'revision_conflict'])
    const beforeProperties = await both((id) => request('op-before-properties', 'document.snapshot', { document_id: id }))
    const formula = await both((id) => request('op-formula', 'chem.properties', { document_id: id, scope: 'molecule', property: 'formula' }))
    assert.equal(formula.model_id, 'chemifree-properties-1')
    assert.equal(formula.result.components[0].formula, 'CH4')
    assert.equal(formula.result.snapshot.document.revision, 1)
    const missingMass = await both((id) => request('op-mass', 'chem.properties', { document_id: id, scope: 'molecule', property: 'masses' }))
    assert.deepEqual([missingMass.outcome, missingMass.diagnostics[0].code, missingMass.result], ['unsupported', 'mass_data_unavailable', null])
    const afterProperties = await both((id) => request('op-after-properties', 'document.snapshot', { document_id: id }))
    assert.deepEqual(afterProperties.result, beforeProperties.result, 'property inspection changes neither graph nor history')
    {
      const outerHttp = httpDoc
      const outerCli = cliDoc
      const createEt = request('op-et-create', 'document.create', { title: 'Et parity' })
      httpDoc = (await viaHttp(createEt)).body.result.document.id
      cliDoc = (await viaCli(createEt)).result.document.id
      const drawn = await both((id) => request('op-et-draw', 'document.transaction', { document_id: id, expected_revision: 0, commands: [
        { op: 'add_atom', element: 'O', position: { x: 0, y: 0 } },
        { op: 'add_atom', element: 'C', position: { x: 30, y: 0 }, bond_to: { atom: '$0', order: 'single' } },
        { op: 'add_atom', element: 'C', position: { x: 45, y: 25 }, bond_to: { atom: '$1', order: 'single' } },
      ] }))
      const parameters = (id) => request('op-et-collapse', 'document.transaction', { document_id: id, expected_revision: 1,
        commands: [{ op: 'collapse_ethyl', instance: 's1', anchor: 'a2', terminal: 'a3' }] })
      const compact = await both(parameters)
      assert.equal(compact.outcome, 'ok')
      assert.deepEqual(compact.result.document.abbreviations, [{ instance: 's1', anchor: 'a2', terminal: 'a3', display_label: 'Et' }])
      assert.deepEqual(compact.result.document.atoms, drawn.result.document.atoms)
      assert.deepEqual(compact.result.document.bonds, drawn.result.document.bonds)
      assert.deepEqual(compact.result.document.scene, drawn.result.document.scene)
      assert.deepEqual(await both(parameters), compact, 'Et replay does not add history')
      const labelParameters = (id) => request('op-et-label', 'document.transaction', { document_id: id, expected_revision: 2,
        commands: [{ op: 'update_abbreviation_label', instance: 's1', anchor: 'a2', text: 'Ph' }] })
      const labeled = await both(labelParameters)
      assert.equal(labeled.outcome, 'ok')
      assert.equal(labeled.result.document.revision, 3)
      assert.equal(labeled.result.session.undo_depth, compact.result.session.undo_depth + 1)
      assert.deepEqual(labeled.result.document.abbreviations, [{ instance: 's1', anchor: 'a2', terminal: 'a3', display_label: 'Ph' }])
      for (const field of ['atoms', 'bonds', 'scene', 'stereo', 'settings']) {
        assert.deepEqual(labeled.result.document[field], compact.result.document[field], `display text preserves ${field}`)
      }
      assert.deepEqual(await both(labelParameters), labeled, 'custom display label replay does not add history')
      const labeledFormula = await both((id) => request('op-et-label-formula', 'chem.properties', { document_id: id, scope: 'molecule', property: 'formula' }))
      assert.equal(labeledFormula.result.components[0].formula, 'C2H6O', 'Ph display text never replaces the underlying ethyl chemistry')
      const reset = await both((id) => request('op-et-label-reset', 'document.transaction', { document_id: id, expected_revision: 3,
        commands: [{ op: 'update_abbreviation_label', instance: 's1', anchor: 'a2', text: null }] }))
      assert.equal(reset.outcome, 'ok')
      assert.equal(reset.result.document.revision, 4)
      assert.equal(reset.result.session.undo_depth, labeled.result.session.undo_depth + 1)
      assert.deepEqual(reset.result.document, { ...compact.result.document, revision: 4 }, 'null resets only display metadata to default Et')
      const bad = await both((id) => request('op-et-boundary', 'document.transaction', { document_id: id, expected_revision: 4,
        commands: [{ op: 'rename', title: 'must roll back' }, { op: 'collapse_ethyl', instance: 's1', anchor: 'a3', terminal: 'a2' }] }))
      assert.equal(bad.diagnostics[0].details.reason, 'abbreviation_invalid')
      assert.equal(bad.diagnostics[0].details.command_index, 1)
      const malformed = await both((id) => request('op-et-null', 'document.transaction', { document_id: id, expected_revision: 4,
        commands: [{ op: 'collapse_ethyl', instance: null, anchor: 'a2', terminal: 'a3' }] }))
      assert.equal(malformed.diagnostics[0].code, 'invalid_request')
      const copy = await both((id) => request('op-et-copy', 'document.clipboard_copy', { document_id: id, instance: 's1', selection: { atoms: ['a2', 'a3'], bonds: ['b2'] } }))
      assert.equal(copy.outcome, 'error')
      assert.equal(copy.diagnostics[0].code, 'invalid_command')
      assert.equal(copy.diagnostics[0].details.reason, 'clipboard_abbreviation_display_unsupported')
      const formula = await both((id) => request('op-et-formula', 'chem.properties', { document_id: id, scope: 'molecule', property: 'formula' }))
      assert.equal(formula.result.components[0].formula, 'C2H6O')
      const moved = await both((id) => request('op-et-move', 'document.transaction', { document_id: id, expected_revision: 4,
        commands: [{ op: 'move_selection', instance: 's1', selection: { atoms: ['a2', 'a3'], bonds: ['b2'] }, delta: { x: 7, y: -2 } }] }))
      assert.deepEqual(moved.result.document.abbreviations, compact.result.document.abbreviations)
      const changed = await both((id) => request('op-et-charge', 'document.transaction', { document_id: id, expected_revision: 5, commands: [{ op: 'update_atom', atom: 'a3', charge: 1 }] }))
      assert.deepEqual(changed.result.document.abbreviations, [])
      const restored = await both((id) => request('op-et-undo', 'history.undo', { document_id: id, expected_revision: 6 }))
      assert.deepEqual(restored.result.document.abbreviations, compact.result.document.abbreviations)
      await both((id) => request('op-et-save', 'document.save', { document_id: id, expected_revision: 7 }))
      await both((id) => request('op-et-close', 'document.close', { document_id: id, expected_revision: 7, discard_unsaved: false }))
      const reopened = await both((id) => request('op-et-reopen', 'document.snapshot', { document_id: id }))
      assert.deepEqual(reopened.result.document, restored.result.document)
      httpDoc = outerHttp
      cliDoc = outerCli
    }
    {
      const outerHttp = httpDoc
      const outerCli = cliDoc
      const createCaption = request('op-caption-create', 'document.create', { title: 'Caption parity' })
      httpDoc = (await viaHttp(createCaption)).body.result.document.id
      cliDoc = (await viaCli(createCaption)).result.document.id
      const runs = [{ shadow: true, outline: true, underline: true, text: '한글 e\u0301 👩‍🔬 H', script: 'baseline', weight: 'bold', style: 'normal', font: 'serif', color: null, size_pt: null }, { shadow: false, outline: false, underline: false, text: '2', script: 'subscript', weight: 'normal', style: 'italic', font: 'monospace', color: '#000000', size_pt: 18.5 }, { shadow: false, outline: true, underline: true, text: '+', script: 'superscript', weight: 'bold', style: 'italic', font: 'sans-serif', color: '#2A7BCD', size_pt: 30 }]
      const add = (id) => request('op-caption-add', 'document.transaction', { document_id: id, expected_revision: 0,
        commands: [{ op: 'add_caption', anchor: { x: 20, y: 30 }, alignment: 'right', runs }], selection_after: { objects: ['$0'], atoms: [], bonds: [] } })
      const caption = await both(add)
      assert.equal(caption.outcome, 'ok')
      assert.deepEqual(caption.result.document.scene.objects[1].runs, runs)
      assert.equal(caption.result.document.scene.objects[1].alignment, 'right')
      assert.deepEqual(await both(add), caption, 'caption replay returns the same snapshot')
      const before = await both((id) => request('op-caption-before', 'document.snapshot', { document_id: id }))
      const invalid = await both((id) => request('op-caption-invalid', 'document.transaction', { document_id: id, expected_revision: 1,
        commands: [{ op: 'update_caption', object: 's2', anchor: { x: 0, y: 0 }, runs: [{ text: 'bad\nline', script: 'baseline' }] }] }))
      assert.equal(invalid.diagnostics[0].details.reason, 'caption_invalid')
      const malformed = await both((id) => request('op-caption-malformed', 'document.transaction', { document_id: id, expected_revision: 1,
        commands: [{ op: 'update_caption', object: 's2', anchor: { x: 0, y: 0 }, runs: [{ text: 'H', script: ['baseline'] }] }] }))
      assert.equal(malformed.diagnostics[0].code, 'invalid_request')
      for (const [field, value] of [['weight', 700], ['weight', 'heavy'], ['style', 'oblique'], ['style', null]]) {
        const badStyle = await both((id) => request(`op-caption-style-${field}-${String(value)}`, 'document.transaction', { document_id: id, expected_revision: 1,
          commands: [{ op: 'update_caption', object: 's2', anchor: { x: 0, y: 0 }, runs: [{ text: 'H', script: 'baseline', [field]: value }] }] }))
        assert.equal(badStyle.diagnostics[0].code, 'invalid_request')
      }
      for (const [index, underline] of [null, 0, 1, 'true', 'false', [], {}].entries()) {
        const badUnderline = await both((id) => request(`op-caption-underline-invalid-${index}`, 'document.transaction', { document_id: id, expected_revision: 1,
          commands: [{ op: 'rename', title: 'must roll back' }, { op: 'update_caption', object: 's2', anchor: { x: 20, y: 30 }, runs: [{ text: 'H', script: 'baseline', underline }] }] }))
        assert.equal(badUnderline.diagnostics[0].code, 'invalid_request')
      }
      for (const [index, outline] of [null, 0, 1, 'true', 'false', [], {}].entries()) {
        const badUnderline = await both((id) => request(`op-caption-outline-invalid-${index}`, 'document.transaction', { document_id: id, expected_revision: 1,
          commands: [{ op: 'rename', title: 'must roll back' }, { op: 'update_caption', object: 's2', anchor: { x: 20, y: 30 }, runs: [{ text: 'H', script: 'baseline', outline }] }] }))
        assert.equal(badUnderline.diagnostics[0].code, 'invalid_request')
      }
      for (const [index, shadow] of [null, 0, 1, 'true', 'false', [], {}].entries()) {
        const badUnderline = await both((id) => request(`op-caption-shadow-invalid-${index}`, 'document.transaction', { document_id: id, expected_revision: 1,
          commands: [{ op: 'rename', title: 'must roll back' }, { op: 'update_caption', object: 's2', anchor: { x: 20, y: 30 }, runs: [{ text: 'H', script: 'baseline', shadow }] }] }))
        assert.equal(badUnderline.diagnostics[0].code, 'invalid_request')
      }
      for (const [index, color] of ['red', '#abc', '#abcdef', '#12345678', 'var(--foreground)', 'url(javascript:alert(1))', 0, false, [], {}].entries()) {
        const badColor = await both((id) => request(`op-caption-color-invalid-${index}`, 'document.transaction', { document_id: id, expected_revision: 1,
          commands: [{ op: 'rename', title: 'must roll back' }, { op: 'update_caption', object: 's2', anchor: { x: 20, y: 30 }, runs: [{ text: 'H', script: 'baseline', color }] }] }))
        if (typeof color === 'string') assert.equal(badColor.diagnostics[0].details.reason, 'caption_invalid')
        else assert.equal(badColor.diagnostics[0].code, 'invalid_request')
      }
      for (const [index, size_pt] of [3.99, 72.01, '12', false, [], {}].entries()) {
        const badSize = await both((id) => request(`op-caption-size-invalid-${index}`, 'document.transaction', { document_id: id, expected_revision: 1,
          commands: [{ op: 'rename', title: 'must roll back' }, { op: 'update_caption', object: 's2', anchor: { x: 20, y: 30 }, runs: [{ text: 'H', script: 'baseline', size_pt }] }] }))
        if (typeof size_pt === 'number') assert.equal(badSize.diagnostics[0].details.reason, 'caption_invalid')
        else assert.equal(badSize.diagnostics[0].code, 'invalid_request')
      }
      for (const [index, alignment] of [null, 'start', 3, ['left']].entries()) {
        const badAlignment = await both((id) => request(`op-caption-align-${index}`, 'document.transaction', { document_id: id, expected_revision: 1,
          commands: [{ op: 'update_caption', object: 's2', anchor: { x: 20, y: 30 }, alignment, runs }] }))
        assert.equal(badAlignment.diagnostics[0].code, 'invalid_request')
      }
      const after = await both((id) => request('op-caption-after', 'document.snapshot', { document_id: id }))
      assert.deepEqual(after.result, before.result)
      const moved = await both((id) => request('op-caption-move', 'document.transaction', { document_id: id, expected_revision: 1,
        commands: [{ op: 'move_selection', selection: { objects: ['s2'], atoms: [], bonds: [] }, delta: { x: 5, y: -10 } }] }))
      assert.deepEqual(moved.result.document.scene.objects[1].anchor, { x: 25, y: 20 })
      const undo = await both((id) => request('op-caption-undo', 'history.undo', { document_id: id, expected_revision: 2 }))
      assert.deepEqual(undo.result.document.scene.objects[1].anchor, { x: 20, y: 30 })
      const redo = await both((id) => request('op-caption-redo', 'history.redo', { document_id: id, expected_revision: 3 }))
      assert.deepEqual(redo.result.document.scene.objects[1].anchor, { x: 25, y: 20 })
      await both((id) => request('op-caption-save', 'document.save', { document_id: id, expected_revision: 4 }))
      await both((id) => request('op-caption-close', 'document.close', { document_id: id, expected_revision: 4, discard_unsaved: false }))
      const reopened = await both((id) => request('op-caption-reopen', 'document.snapshot', { document_id: id }))
      assert.deepEqual(reopened.result.document.scene.objects[1].runs, runs)
      assert.equal(reopened.result.document.scene.objects[1].alignment, 'right')
      const center = await both((id) => request('op-caption-align-center', 'document.transaction', { document_id: id, expected_revision: 4, commands: [{ op: 'update_caption', object: 's2', anchor: { x: 25, y: 20 }, alignment: 'center', runs }] }))
      assert.equal(center.result.document.scene.objects[1].alignment, 'center')
      const legacy = await both((id) => request('op-caption-align-legacy', 'document.transaction', { document_id: id, expected_revision: 5, commands: [{ op: 'update_caption', object: 's2', anchor: { x: 25, y: 20 }, runs }] }))
      assert.equal(legacy.result.document.scene.objects[1].alignment, 'left')
      httpDoc = outerHttp
      cliDoc = outerCli
    }
    {
      const outerHttp = httpDoc
      const outerCli = cliDoc
      const createRing = request('op-ring-create', 'document.create', { title: 'Independent ring parity' })
      httpDoc = (await viaHttp(createRing)).body.result.document.id
      cliDoc = (await viaCli(createRing)).result.document.id
      const insert = (id) => request('op-ring-insert', 'document.transaction', { document_id: id, expected_revision: 0,
        commands: [{ op: 'insert_ring', instance: 's1', center: { x: 40, y: 50 } }] })
      const ring = await both(insert)
      assert.equal(ring.outcome, 'ok')
      assert.equal(ring.result.document.atoms.length, 6)
      assert.equal(ring.result.document.bonds.length, 6)
      assert.equal(ring.result.session.undo_depth, 1)
      assert.deepEqual(await both(insert), ring, 'replay never inserts another ring')
      const refused = await both((id) => request('op-ring-refused', 'document.transaction', { document_id: id, expected_revision: 1,
        commands: [{ op: 'insert_ring', instance: 's1', center: { x: 99999, y: 0 } }] }))
      assert.equal(refused.diagnostics[0].code, 'invalid_command')
      const undone = await both((id) => request('op-ring-undo', 'history.undo', { document_id: id, expected_revision: 1 }))
      assert.deepEqual(undone.result.document.atoms, [])
      assert.deepEqual(undone.result.document.bonds, [])
      const redone = await both((id) => request('op-ring-redo', 'history.redo', { document_id: id, expected_revision: 2 }))
      assert.deepEqual(redone.result.document.atoms, ring.result.document.atoms)
      assert.deepEqual(redone.result.document.bonds, ring.result.document.bonds)
      const insertFive = (id) => request('op-ring-five', 'document.transaction', { document_id: id, expected_revision: 3,
        commands: [{ op: 'insert_ring', instance: 's1', center: { x: 100, y: 100 }, size: 5 }] })
      const five = await both(insertFive)
      assert.equal(five.outcome, 'ok')
      assert.equal(five.result.document.atoms.length, 11)
      assert.equal(five.result.document.bonds.length, 11)
      assert.deepEqual(five.result.document.atoms.slice(0, 6), ring.result.document.atoms)
      assert.deepEqual(five.result.document.bonds.slice(0, 6), ring.result.document.bonds)
      assert.deepEqual(await both(insertFive), five, 'five-ring replay never inserts twice')
      for (const [index, size] of [null, 4, 7, 5.5, '5'].entries()) {
        const refusal = await both((id) => request(`op-ring-size-${index}`, 'document.transaction', { document_id: id, expected_revision: 4,
          commands: [{ op: 'insert_ring', instance: 's1', center: { x: 100, y: 100 }, size }] }))
        assert.equal(refusal.diagnostics[0].code, 'invalid_request')
      }
      const undoFive = await both((id) => request('op-ring-five-undo', 'history.undo', { document_id: id, expected_revision: 4 }))
      assert.deepEqual(undoFive.result.document.atoms, ring.result.document.atoms)
      const redoFive = await both((id) => request('op-ring-five-redo', 'history.redo', { document_id: id, expected_revision: 5 }))
      assert.deepEqual(redoFive.result.document.atoms, five.result.document.atoms)
      assert.deepEqual(redoFive.result.document.bonds, five.result.document.bonds)
      const attach = (id) => request('op-ring-attach', 'document.transaction', { document_id: id, expected_revision: 6,
        commands: [{ op: 'attach_ring', instance: 's1', atom: 'a1', direction: { dx: 0, dy: -25 } }] })
      const attached = await both(attach)
      assert.equal(attached.outcome, 'ok')
      assert.equal(attached.result.document.atoms.length, 17, 'omitted size attaches six fresh carbons')
      assert.equal(attached.result.document.bonds.length, 18, 'six cycle edges and an exocyclic single bond')
      assert.deepEqual(attached.result.document.atoms.slice(0, 11), five.result.document.atoms)
      assert.deepEqual(attached.result.document.bonds.slice(0, 11), five.result.document.bonds)
      assert.deepEqual(attached.result.notes, [])
      assert.deepEqual(await both(attach), attached)
      const zero = await both((id) => request('op-ring-attach-zero', 'document.transaction', { document_id: id, expected_revision: 7,
        commands: [{ op: 'attach_ring', instance: 's1', atom: 'a1', direction: { dx: 0, dy: 0 } }] }))
      assert.equal(zero.diagnostics[0].code, 'invalid_command')
      assert.equal(zero.diagnostics[0].details.reason, 'ring_direction_invalid')
      const undoAttach = await both((id) => request('op-ring-attach-undo', 'history.undo', { document_id: id, expected_revision: 7 }))
      assert.deepEqual(undoAttach.result.document.atoms, five.result.document.atoms)
      assert.deepEqual(undoAttach.result.document.bonds, five.result.document.bonds)
      const redoAttach = await both((id) => request('op-ring-attach-redo', 'history.redo', { document_id: id, expected_revision: 8 }))
      assert.deepEqual(redoAttach.result.document.atoms, attached.result.document.atoms)
      assert.deepEqual(redoAttach.result.document.bonds, attached.result.document.bonds)
      const kekule = (id) => request('op-ring-kekule', 'document.transaction', { document_id: id, expected_revision: 9,
        commands: [{ op: 'insert_ring', instance: 's1', center: { x: 200, y: 200 }, pattern: 'kekule' }] })
      const alternating = await both(kekule)
      assert.equal(alternating.outcome, 'ok')
      assert.equal(alternating.result.document.atoms.length, 23)
      assert.deepEqual(alternating.result.document.bonds.slice(-6).map((bond) => bond.order), ['double', 'single', 'double', 'single', 'double', 'single'])
      assert.deepEqual(alternating.result.document.bonds.slice(0, 18), attached.result.document.bonds)
      assert.deepEqual(await both(kekule), alternating)
      for (const [index, pattern] of [null, 'aromatic', 'Kekule', 1].entries()) {
        const refusal = await both((id) => request(`op-ring-pattern-${index}`, 'document.transaction', { document_id: id, expected_revision: 10,
          commands: [{ op: 'insert_ring', instance: 's1', center: { x: 0, y: 0 }, pattern }] }))
        assert.equal(refusal.diagnostics[0].code, 'invalid_request')
      }
      const fiveKekule = await both((id) => request('op-ring-five-kekule', 'document.transaction', { document_id: id, expected_revision: 10,
        commands: [{ op: 'insert_ring', instance: 's1', center: { x: 0, y: 0 }, size: 5, pattern: 'kekule' }] }))
      assert.equal(fiveKekule.diagnostics[0].details.reason, 'ring_pattern_invalid')
      const undoKekule = await both((id) => request('op-ring-kekule-undo', 'history.undo', { document_id: id, expected_revision: 10 }))
      assert.deepEqual(undoKekule.result.document.bonds, attached.result.document.bonds)
      const redoKekule = await both((id) => request('op-ring-kekule-redo', 'history.redo', { document_id: id, expected_revision: 11 }))
      assert.deepEqual(redoKekule.result.document.bonds, alternating.result.document.bonds)
      const attachKekule = (id) => request('op-attach-kekule', 'document.transaction', { document_id: id, expected_revision: 12,
        commands: [{ op: 'attach_ring', instance: 's1', atom: 'a1', direction: { dx: 1, dy: 0 }, pattern: 'kekule' }] })
      const phenyl = await both(attachKekule)
      assert.equal(phenyl.outcome, 'ok')
      assert.equal(phenyl.result.document.atoms.length, 29)
      assert.equal(phenyl.result.document.bonds.length, 31)
      assert.deepEqual(phenyl.result.document.bonds.slice(-7).map((bond) => bond.order), ['double', 'single', 'double', 'single', 'double', 'single', 'single'])
      assert.deepEqual(phenyl.result.document.bonds.slice(0, 24), alternating.result.document.bonds)
      assert.deepEqual(await both(attachKekule), phenyl)
      for (const [index, pattern] of [null, 'aromatic', 'Kekule', true].entries()) {
        const refused = await both((id) => request(`op-attach-pattern-${index}`, 'document.transaction', { document_id: id, expected_revision: 13,
          commands: [{ op: 'attach_ring', instance: 's1', atom: 'a1', direction: { dx: 1, dy: 0 }, pattern }] }))
        assert.equal(refused.diagnostics[0].code, 'invalid_request')
      }
      const fiveAttachKekule = await both((id) => request('op-attach-five-kekule', 'document.transaction', { document_id: id, expected_revision: 13,
        commands: [{ op: 'attach_ring', instance: 's1', atom: 'a1', direction: { dx: 1, dy: 0 }, size: 5, pattern: 'kekule' }] }))
      assert.equal(fiveAttachKekule.diagnostics[0].code, 'invalid_command')
      assert.equal(fiveAttachKekule.diagnostics[0].details.reason, 'ring_pattern_invalid')
      assert.equal(fiveAttachKekule.diagnostics[0].details.command_index, 0)
      const undoPhenyl = await both((id) => request('op-attach-kekule-undo', 'history.undo', { document_id: id, expected_revision: 13 }))
      assert.deepEqual(undoPhenyl.result.document.bonds, alternating.result.document.bonds)
      const redoPhenyl = await both((id) => request('op-attach-kekule-redo', 'history.redo', { document_id: id, expected_revision: 14 }))
      assert.deepEqual(redoPhenyl.result.document.bonds, phenyl.result.document.bonds)
      httpDoc = outerHttp
      cliDoc = outerCli
    }
    {
      // Native template inspection/preview/apply use the same shared operation path over HTTP and CLI.
      const outerHttp = httpDoc
      const outerCli = cliDoc
      const createTemplate = request('op-template-create', 'document.create', { title: 'Native template connection parity' })
      httpDoc = (await viaHttp(createTemplate)).body.result.document.id
      cliDoc = (await viaCli(createTemplate)).result.document.id
      const initial = await both((id) => request('op-template-seed', 'document.transaction', { document_id: id, expected_revision: 0,
        commands: [{ op: 'add_atom', element: 'C', position: { x: 0, y: 0 } }] }))
      const payload = JSON.stringify({ format: 'chemifree.clipboard', version: 1, settings: initial.result.document.settings,
        atoms: [['a10', 'C', 100], ['a20', 'O', 110]].map(([id, symbol, x]) => ({ id, kind: { type: 'element', symbol },
          charge: 0, isotope: null, hydrogens: { mode: 'inferred' }, radical: 'none', attachment_points: [], position: { x, y: 100 } })),
        bonds: [{ id: 'b10', begin: 'a10', end: 'a20', order: 'single', query: null, mark: null }], stereo: [] })
      const inspected = await both(() => request('op-template-inspect', 'document.template_inspect', { payload }))
      assert.equal(inspected.outcome, 'ok')
      assert.equal(inspected.document_revision, null, 'source-only inspection has no document revision')
      assert.deepEqual(inspected.result.atoms.map(({ id, supported }) => [id, supported]), [['a10', true], ['a20', true]])
      const parameters = (id) => ({ document_id: id, expected_revision: 1, payload, instance: 's1', source_anchor: 'a10', atom: 'a1', direction: { dx: 0, dy: 2 } })
      const preview = await both((id) => request('op-template-plan', 'document.template_plan', parameters(id)))
      assert.equal(preview.outcome, 'ok')
      assert.equal(preview.document_revision, 1, 'read-only plan reports the current source revision')
      const unchanged = await both((id) => request('op-template-before', 'document.snapshot', { document_id: id }))
      assert.deepEqual(unchanged.result.document, initial.result.document)
      const malformedTemplate = JSON.parse(payload)
      malformedTemplate.bonds[0].end = 'a999'
      for (const [action, operation] of [['plan', 'document.template_plan'], ['attach', 'document.template_attach']]) {
        for (const [name, target, bytes, reason] of [
          ['missing-target', 'a99', payload, 'template_target_invalid'],
          ['dangling-source', 'a1', JSON.stringify(malformedTemplate), 'clipboard_fragment_invalid'],
          ['dangling-source-and-target', 'a99', JSON.stringify(malformedTemplate), 'clipboard_fragment_invalid'],
        ]) {
          const rejected = await both((id) => request(`op-template-${action}-${name}`, operation, { ...parameters(id), atom: target, payload: bytes }))
          assert.equal(rejected.outcome, 'error')
          assert.equal(rejected.diagnostics[0].code, 'invalid_command')
          assert.equal(rejected.diagnostics[0].details.reason, reason)
          const preserved = await both((id) => request(`op-template-${action}-${name}-snapshot`, 'document.snapshot', { document_id: id }))
          assert.deepEqual(preserved.result.document, initial.result.document)
        }
      }
      const attach = (id) => request('op-template-attach', 'document.template_attach', parameters(id))
      const attached = await both(attach)
      assert.equal(attached.outcome, 'ok')
      assert.deepEqual(attached.result.snapshot.document, preview.result.snapshot.document)
      assert.deepEqual(attached.result.mapping, { atoms: [{ source: 'a10', target: 'a2' }, { source: 'a20', target: 'a3' }], bonds: [{ source: 'b10', target: 'b1' }] })
      assert.equal(attached.result.connection, 'b2')
      assert.deepEqual(attached.result.snapshot.document.selection, { objects: [], atoms: ['a2', 'a3'], bonds: ['b1'] })
      assert.deepEqual(await both(attach), attached)
      const refused = await both((id) => request('op-template-refused', 'document.template_attach', { ...parameters(id), expected_revision: 2, direction: { dx: 0, dy: 0 } }))
      assert.equal(refused.diagnostics[0].details.reason, 'template_direction_invalid')
      const undone = await both((id) => request('op-template-undo', 'history.undo', { document_id: id, expected_revision: 2 }))
      assert.deepEqual(undone.result.document.atoms, initial.result.document.atoms)
      assert.deepEqual(await both(attach), attached, 'immutable replay after Undo cannot create a second attachment')
      const redone = await both((id) => request('op-template-redo', 'history.redo', { document_id: id, expected_revision: 3 }))
      assert.deepEqual(redone.result.document.atoms, attached.result.snapshot.document.atoms)
      assert.deepEqual(redone.result.document.bonds, attached.result.snapshot.document.bonds)
      const replacement = (id) => ({ document_id: id, expected_revision: 4, payload, instance: 's1', source_anchor: 'a10', atom: 'a3' })
      const replacementPreview = await both((id) => request('op-replace-plan', 'document.template_replace_plan', replacement(id)))
      assert.equal(replacementPreview.outcome, 'ok')
      assert.deepEqual((await both((id) => request('op-replace-before', 'document.snapshot', { document_id: id }))).result.document, redone.result.document)
      const rejectedReplacement = (id) => request('op-replace-nonterminal', 'document.template_replace', { ...replacement(id), atom: 'a2' })
      const rejected = await both(rejectedReplacement)
      assert.equal(rejected.diagnostics[0].details.reason, 'template_target_not_terminal_single')
      assert.deepEqual(await both(rejectedReplacement), rejected)
      const replace = (id) => request('op-replace-apply', 'document.template_replace', replacement(id))
      const replaced = await both(replace)
      assert.equal(replaced.outcome, 'ok')
      assert.deepEqual(replaced.result.snapshot.document, replacementPreview.result.snapshot.document)
      assert.equal(replaced.result.boundary, 'b1')
      assert.deepEqual(replaced.result.mapping, { atoms: [{ source: 'a10', target: 'a3' }, { source: 'a20', target: 'a4' }], bonds: [{ source: 'b10', target: 'b3' }] })
      assert.deepEqual(replaced.result.snapshot.document.bonds.slice(0, 2), redone.result.document.bonds)
      assert.deepEqual(await both(replace), replaced)
      const replacementUndo = await both((id) => request('op-replace-undo', 'history.undo', { document_id: id, expected_revision: 5 }))
      assert.deepEqual(replacementUndo.result.document.atoms, redone.result.document.atoms)
      assert.deepEqual(await both(replace), replaced)
      const replacementRedo = await both((id) => request('op-replace-redo', 'history.redo', { document_id: id, expected_revision: 6 }))
      assert.deepEqual(replacementRedo.result.document.atoms, replaced.result.snapshot.document.atoms)
      httpDoc = outerHttp
      cliDoc = outerCli
    }
    {
      // Stereo: the three write commands, a refusal with its reason, the note a cascade clear
      // leaves, and the downstream honesty of both exports agree between HTTP and the CLI.
      const outerHttp = httpDoc
      const outerCli = cliDoc
      const stereoCreate = request('op-stereo-create', 'document.create', { title: 'Stereo parity' })
      httpDoc = (await viaHttp(stereoCreate)).body.result.document.id
      cliDoc = (await viaCli(stereoCreate)).result.document.id
      const transaction = catalog.result.operations.find((operation) => operation.id === 'document.transaction')
      const commandRows = transaction.sub_operations.filter((part) => part.commands === undefined)
      const capabilityRows = transaction.sub_operations.filter((part) => part.commands !== undefined)
      assert.deepEqual([transaction.sub_operations.length, commandRows.length, capabilityRows.length], [79, 68, 11],
        'Graphic point, line-width, arrow and style updates, symbol add and update, orbital add, place and update, geometry add and update, measurement add and update, fragment display, image crop and stored 3D coordinate commands are command rows; the 11 capability rows are unchanged')
      for (const command of ['update_graphic_points', 'set_graphic_line_width', 'set_graphic_arrow', 'set_graphic_style', 'add_symbol', 'update_symbol', 'add_orbital', 'update_orbital', 'place_orbital', 'add_geometry', 'update_geometry', 'add_measurement', 'update_measurement', 'add_polygon', 'update_polygon_vertices', 'add_spline', 'update_spline_points', 'add_image', 'update_image_geometry', 'set_image_crop', 'set_atom_coordinates_3d', 'contract_fragment', 'set_fragment_display_text', 'set_fragment_display_runs', 'expand_fragment', 'set_bond_mark', 'set_atom_configuration', 'set_bond_configuration', 'set_configuration_from_drawing',
        'create_stereo_group', 'delete_stereo_group', 'set_stereo_group_kind', 'set_stereo_group_number',
        'add_stereo_group_members', 'remove_stereo_group_members', 'merge_stereo_groups', 'split_stereo_group']) {
        assert.equal(commandRows.find((part) => part.id === command)?.execution, 'executable', command)
      }
      const atom = (x, y, element, bondTo) => ({
        op: 'add_atom', element, position: { x, y }, ...(bondTo ? { bond_to: { atom: bondTo, order: 'single' } } : {}),
      })
      const transact = (name, revision, commands) => (id) =>
        request(name, 'document.transaction', { document_id: id, expected_revision: revision, commands })
      const drawn = await both(transact('op-stereo-draw', 0, [
        atom(100, 100, 'C'), atom(100, 70, 'F', '$0'), atom(126, 115, 'Cl', '$0'), atom(74, 115, 'Br', '$0'),
        { op: 'set_bond_mark', bond: '$2', mark: { kind: 'wedge', narrow: 'begin' } },
        { op: 'set_atom_configuration', atom: '$0', configuration: {
          kind: 'tetrahedral', neighbors: ['$3', '$1', '$2', 'implicit_hydrogen'], turn: 'clockwise' } },
      ]))
      assert.equal(drawn.outcome, 'ok')
      assert.deepEqual(drawn.result.notes, [])
      assert.deepEqual(drawn.result.document.bonds.map((bond) => bond.mark), [null, { kind: 'wedge', narrow: 'begin' }, null])
      assert.deepEqual(drawn.result.document.stereo.atoms, [{ atom: 'a1', configuration: {
        kind: 'tetrahedral', neighbors: ['a2', 'a3', 'a4', 'implicit_hydrogen'], turn: 'clockwise' } }])
      const refused = await both(transact('op-stereo-refused', 1, [
        { op: 'set_bond_mark', bond: 'b1', mark: { kind: 'crossed' } },
      ]))
      assert.deepEqual(
        [refused.outcome, refused.diagnostics[0].code, refused.diagnostics[0].details.reason, refused.diagnostics[0].details.command_index],
        ['error', 'invalid_command', 'stereo_mark_bond_order', 0])
      const missing = await both(() => request('op-stereo-key', 'document.transaction', {
        document_id: httpDoc, expected_revision: 1, commands: [{ op: 'set_bond_mark', bond: 'b1' }] }), 200)
      assert.equal(missing.outcome, 'error', 'a missing mark key is a malformed command, not a clear')
      // Recorded SMILES preserves the configuration, but the drawn mark needs loss consent.
      const smiles = (id) => request('op-stereo-smiles', 'document.export', { format: 'smiles', document_id: id, style: 'recorded' })
      const needsConsent = await both(smiles)
      assert.deepEqual(
        [needsConsent.outcome, needsConsent.diagnostics[0].code, needsConsent.diagnostics[0].details.features],
        ['error', 'loss_consent_required', ['stereo_marks']])
      const consented = await both((id) => request('op-stereo-smiles-ok', 'document.export', {
        format: 'smiles', document_id: id, style: 'recorded', accepted_losses: needsConsent.diagnostics[0].details.loss_digest }))
      assert.deepEqual([consented.outcome, consented.result.content], ['partial', '[C@H](F)(Cl)Br'])
      const molfile = await both((id) => request('op-stereo-mol', 'document.export', { format: 'mol', records: [{ document_id: id }] }))
      // A MOL file writes the mark (bond stereo column 1) and asks no consent: the stated
      // configuration is the one the wedge shows.
      assert.equal(molfile.outcome, 'partial')
      assert.match(molfile.result.content, /\n {2}1 {2}\d {2}1 {2}1 {2}0 {2}0 {2}0\n/)
      assert.equal(molfile.result.ctab, 'v2000')
      // A neighbor deleted: the configuration is cleared, the reply says so and is `partial`.
      const cleared = await both(transact('op-stereo-clear', 1, [{ op: 'delete_atoms', atoms: ['a2'] }]))
      assert.equal(cleared.outcome, 'partial')
      assert.deepEqual(cleared.result.notes.map((note) => [note.feature, note.source_path, note.disposition]),
        [['stereo_configuration', 'atoms[a1]', 'dropped']])
      assert.deepEqual(cleared.loss_report.map((loss) => loss.source_path), ['atoms[a1]'])
      const restored = await both((id) => request('op-stereo-undo', 'history.undo', { document_id: id, expected_revision: 2 }))
      assert.equal(restored.outcome, 'ok')
      assert.equal(restored.result.document.stereo.atoms.length, 1, 'undo restores the cleared configuration')
      assert.deepEqual(restored.result.notes, [])
      // Reading the configuration off the marks and positions: clear the stored one (revision 4),
      // then derive it again. The wedge on b2 at a1 over F above, Cl lower right, Br lower left
      // is clockwise over [a2, a3, a4, implicit_hydrogen] (the hand-computed value of the domain tests).
      await both(transact('op-stereo-unset', 3, [{ op: 'set_atom_configuration', atom: 'a1', configuration: null }]))
      const derive = { op: 'set_configuration_from_drawing', atoms: ['a1'] }
      const derivedFromDrawing = await both(transact('op-stereo-derive', 4, [derive]))
      assert.deepEqual([derivedFromDrawing.outcome, derivedFromDrawing.model_id, derivedFromDrawing.document_revision], ['ok', 'chemifree-stereo-1', 5])
      assert.deepEqual(derivedFromDrawing.result.document.stereo.atoms, [{ atom: 'a1', configuration: {
        kind: 'tetrahedral', neighbors: ['a2', 'a3', 'a4', 'implicit_hydrogen'], turn: 'clockwise' } }])
      const derivedAgain = await both(transact('op-stereo-derive-again', 5, [derive]))
      assert.equal(derivedAgain.document_revision, 5, 'storing what is stored changes nothing')
      // The read-only comparison of the stored turn with the drawing: it agrees, names its model and
      // the exact revision, and judges no stereogenicity; a bad instance is a parameter fault.
      const inspected = await both((id) => request('op-stereo-inspect', 'chem.stereo', { document_id: id }))
      assert.deepEqual([inspected.outcome, inspected.model_id, inspected.document_revision], ['ok', 'chemifree-stereo-1', 5])
      assert.equal(inspected.result.stereogenicity_assessed, false)
      assert.equal(inspected.result.atoms[0].atom, 'a1')
      assert.equal(inspected.result.atoms[0].drawn[0].agreement, 'agrees')
      assert.deepEqual(inspected.diagnostics.map((diagnostic) => diagnostic.code), ['stereo_not_checked'])
      const badInstance = await both((id) => request('op-stereo-instance', 'chem.stereo', { document_id: id, instance: 's99' }))
      assert.deepEqual([badInstance.outcome, badInstance.diagnostics[0].code, badInstance.diagnostics[0].path], ['error', 'invalid_request', 'parameters.instance'])
      // The CIP descriptor of the same stored configuration, over HTTP and the CLI alike: Br > Cl > F > H
      // with the stored turn gives S by Rule 1a, nothing is stored or changed, and a unit that is not a
      // candidate is listed with its reason (a partial reply), never refused.
      const labeled = await both((id) => request('op-cip', 'chem.cip', { document_id: id }))
      assert.deepEqual([labeled.outcome, labeled.model_id, labeled.document_revision], ['ok', 'chemifree-cip-1', 5])
      assert.deepEqual(labeled.result.atoms.map((entry) => [entry.atom, entry.state, entry.descriptor, entry.decided_by]), [['a1', 'assigned', 'S', '1a']])
      assert.deepEqual(labeled.result.atoms[0].priority.map((entry) => entry.neighbor), ['a4', 'a3', 'a2', 'implicit_hydrogen'])
      assert.deepEqual(labeled.diagnostics.map((diagnostic) => diagnostic.code), ['cip_scope', 'cip_not_checked'])
      const notCandidate = await both((id) => request('op-cip-named', 'chem.cip', { document_id: id, atoms: ['a2'] }))
      assert.deepEqual(
        [notCandidate.outcome, notCandidate.result.atoms[0].state, notCandidate.result.atoms[0].reason, notCandidate.loss_report[0].source_path],
        ['partial', 'unsupported', 'cip_not_a_candidate', 'atoms[a2]'])
      const cipBad = await both((id) => request('op-cip-bad', 'chem.cip', { document_id: id, atoms: ['a1', 'b1'] }))
      assert.deepEqual([cipBad.outcome, cipBad.diagnostics[0].code, cipBad.diagnostics[0].path], ['error', 'invalid_request', 'parameters.atoms[1]'])
      const underivable = await both(transact('op-stereo-underivable', 5, [
        { op: 'set_bond_mark', bond: 'b2', mark: null }, derive,
      ]))
      assert.deepEqual(
        [underivable.outcome, underivable.model_id, underivable.diagnostics[0].code, underivable.diagnostics[0].details.reason, underivable.diagnostics[0].details.command_index],
        ['error', 'chemifree-stereo-1', 'invalid_command', 'stereo_not_derivable_no_marks', 1])
      // Enhanced stereo groups: a create, two refusals with their reasons and command index, the
      // consent a SMILES export then needs and the note a delete leaves are the same on both adapters.
      const groupedA1 = await both(transact('op-group-create', 5, [{ op: 'create_stereo_group', kind: 'or', atoms: ['a1'], number: 1 }]))
      assert.equal(groupedA1.outcome, 'ok')
      assert.deepEqual(groupedA1.result.document.stereo.groups, [
        { id: 'e1', kind: 'or', stored_number: 1, number: 1, label: 'or1', members: ['a1'] }])
      for (const [name, command, reason] of [
        ['op-group-taken', { op: 'create_stereo_group', kind: 'and', atoms: ['a1'], number: null }, 'stereo_group_member_taken'],
        ['op-group-range', { op: 'create_stereo_group', kind: 'and', atoms: ['a1'], number: 2147483648 }, 'stereo_group_number_range'],
      ]) {
        const refusedGroup = await both(transact(name, 6, [{ op: 'rename', title: 'first command is fine' }, command]))
        assert.deepEqual(
          [refusedGroup.outcome, refusedGroup.diagnostics[0].code, refusedGroup.diagnostics[0].details.reason, refusedGroup.diagnostics[0].details.command_index],
          ['error', 'invalid_command', reason, 1], name)
      }
      const unreadGroup = await both(() => request('op-group-key', 'document.transaction', {
        document_id: httpDoc, expected_revision: 6, commands: [{ op: 'create_stereo_group', kind: 'or', atoms: ['a1'] }] }), 200)
      assert.equal(unreadGroup.outcome, 'error', 'a missing number key is a malformed command, not a clear')
      const groupConsent = await both((id) => request('op-group-smiles', 'document.export', { format: 'smiles', document_id: id, style: 'recorded' }))
      assert.deepEqual(groupConsent.diagnostics[0].details.features, ['stereo_marks'])
      const groupWritten = await both((id) => request('op-group-smiles-ok', 'document.export', {
        format: 'smiles', document_id: id, style: 'recorded', accepted_losses: groupConsent.diagnostics[0].details.loss_digest }))
      assert.match(groupWritten.result.content, /\|o1:0\|$/)
      assert.ok(groupWritten.loss_report.some((loss) => loss.feature === 'stereo_group_identity'))
      // V3000 writes the group as a COLLECTION block (the center is in a group, so no consent), the
      // `mol-v3000` format id names the same dialect, V2000 still needs consent for the group, and
      // an id that disagrees with `ctab` is refused.
      const groupV3000 = await both((id) => request('op-group-v3000', 'document.export', {
        format: 'mol', ctab: 'v3000', records: [{ document_id: id }] }))
      assert.equal(groupV3000.outcome, 'partial')
      assert.match(groupV3000.result.content, /M {2}V30 COUNTS 4 3 0 0 0\n/)
      assert.match(groupV3000.result.content, /M {2}V30 BEGIN COLLECTION\nM {2}V30 MDLV30\/STEREL1 ATOMS=\(1 1\)\nM {2}V30 END COLLECTION\n/)
      assert.ok(groupV3000.loss_report.some((loss) => loss.feature === 'stereo_group_identity'))
      const aliasV3000 = await both((id) => request('op-group-alias', 'document.export', {
        format: 'mol-v3000', records: [{ document_id: id }] }))
      assert.equal(aliasV3000.result.content, groupV3000.result.content)
      const aliasV2000 = await both((id) => request('op-group-alias-v2000', 'document.export', {
        format: 'mol-v2000', records: [{ document_id: id }] }))
      assert.deepEqual([aliasV2000.diagnostics[0].code, aliasV2000.diagnostics[0].details.features.includes('stereo_group')],
        ['loss_consent_required', true])
      const aliasConflict = await both((id) => request('op-group-alias-conflict', 'document.export', {
        format: 'mol-v3000', ctab: 'v2000', records: [{ document_id: id }] }))
      assert.equal(aliasConflict.diagnostics[0].code, 'format_ctab_conflict')
      const groupDeleted = await both(transact('op-group-delete', 6, [{ op: 'set_atom_configuration', atom: 'a1', configuration: null }]))
      assert.equal(groupDeleted.outcome, 'partial')
      assert.deepEqual(groupDeleted.result.notes.map((note) => [note.feature, note.source_path, note.disposition]),
        [['stereo_group_member', 'atoms[a1]', 'dropped'], ['stereo_group', 'groups[e1]', 'dropped']])
      assert.deepEqual(groupDeleted.result.document.stereo.groups, [])
      httpDoc = outerHttp
      cliDoc = outerCli
    }
    await both(() => request('op-x', 'chem.teleport', {}), 400)
    const malformed = await both(() => '{"contract": 1,', 400)
    assert.deepEqual([malformed.envelope, malformed.diagnostics[0].code], ['protocol_error', 'malformed_request'])
    const saved = await both((id) => request('op-save', 'document.save', { document_id: id, expected_revision: 1 }))
    assert.equal(saved.result.session.unsaved_changes, false)
    const exported = await both((id) => request('op-export', 'document.export', {
      format: 'mol', records: [{ document_id: id }],
    }))
    assert.equal(exported.outcome, 'partial')
    assert.match(exported.result.content, /V2000/)
    const preview = (id) => request('op-import-preview', 'document.import', {
      document_id: id, expected_revision: 1, format: 'mol', source: exported.result.content, record: 1, preview: true,
    })
    const httpPreview = (await viaHttp(preview(httpDoc))).body
    const cliPreview = await viaCli(preview(cliDoc))
    assert.equal(httpPreview.outcome, 'partial')
    assert.equal(cliPreview.outcome, 'partial')
    assert.ok(httpPreview.loss_report.some((loss) => loss.feature === 'default_hydrogen_interpretation' && loss.disposition === 'unknown'))
    assert.deepEqual(httpPreview.loss_report, cliPreview.loss_report)
    assert.deepEqual(httpPreview.result.records, cliPreview.result.records)
    const commit = (id, digest) => request('op-import', 'document.import', {
      document_id: id, expected_revision: 1, format: 'mol', source: exported.result.content,
      record: 1, preview_digest: digest, accept_loss: true,
    })
    const httpImport = (await viaHttp(commit(httpDoc, httpPreview.result.preview_digest))).body
    const cliImport = await viaCli(commit(cliDoc, cliPreview.result.preview_digest))
    assert.equal(httpImport.document_revision, 2)
    assert.equal(cliImport.document_revision, 2)
    assert.deepEqual(httpImport.result.import_mapping, cliImport.result.import_mapping)
    assert.deepEqual(httpImport.result.document.atoms, cliImport.result.document.atoms)
    const importedFormula = await both((id) => request('op-formula-after-import', 'chem.properties', {
      document_id: id, scope: 'molecule', property: 'formula',
    }))
    assert.equal(importedFormula.result.components[0].formula, 'C2H8', 'formula inspection sees the imported graph')
    const replay = (await viaHttp(commit(httpDoc, httpPreview.result.preview_digest))).body
    assert.deepEqual(replay, httpImport, 'repeated format import replays its committed reply')
    // SMILES goes through the same adapters: HTTP and CLI give one reply for a read-only write
    // in both styles, for a preview, and for the commit that follows without accepting a loss.
    for (const style of ['recorded', 'canonical']) {
      const written = await both((id) => request(`op-smiles-${style}`, 'document.export', { format: 'smiles', document_id: id, style }))
      assert.equal(written.model_id, style === 'canonical' ? 'chemifree-smiles-canonical-1' : 'chemifree-smiles-1')
      assert.equal(typeof written.result.content, 'string')
      assert.equal(written.result.snapshot.document.revision, 2)
    }
    const smilesPreview = (id) => request('op-smiles-preview', 'document.import', {
      document_id: id, expected_revision: 2, format: 'smiles', source: 'CCO\nignored', preview: true,
    })
    const httpSmiles = (await viaHttp(smilesPreview(httpDoc))).body
    const cliSmiles = await viaCli(smilesPreview(cliDoc))
    assert.deepEqual(httpSmiles.loss_report, cliSmiles.loss_report)
    assert.ok(httpSmiles.loss_report.some((loss) => loss.feature === 'ignored_text'))
    assert.equal(httpSmiles.result.atoms.length, 3)
    const smilesCommit = (id, digest, source, accept) => request('op-smiles-import', 'document.import', {
      document_id: id, expected_revision: 2, format: 'smiles', source, preview_digest: digest, accept_loss: accept,
    })
    const refused = (await viaHttp(smilesCommit(httpDoc, httpSmiles.result.preview_digest, 'CCO\nignored', false))).body
    assert.deepEqual([refused.outcome, refused.diagnostics[0].code], ['error', 'loss_consent_required'])
    const plainPreview = (id) => request('op-smiles-plain', 'document.import', {
      document_id: id, expected_revision: 2, format: 'smiles', source: 'CCO', preview: true,
    })
    const httpPlain = (await viaHttp(plainPreview(httpDoc))).body
    const cliPlain = await viaCli(plainPreview(cliDoc))
    const httpSmilesImport = (await viaHttp(smilesCommit(httpDoc, httpPlain.result.preview_digest, 'CCO', false))).body
    const cliSmilesImport = await viaCli(smilesCommit(cliDoc, cliPlain.result.preview_digest, 'CCO', false))
    assert.equal(httpSmilesImport.document_revision, 3)
    assert.equal(cliSmilesImport.document_revision, 3)
    assert.deepEqual(httpSmilesImport.result.import_mapping, cliSmilesImport.result.import_mapping)
    assert.deepEqual(httpSmilesImport.result.document.atoms, cliSmilesImport.result.document.atoms)
    await both((id) => request('op-save-import', 'document.save', { document_id: id, expected_revision: 3 }))
    await both((id) => request('op-close', 'document.close', { document_id: id }))

    {
      // SVG drawing export (P38a). The radical dot is drawn; bold labels are a loss the picture does not draw, so the first
      // export asks for consent with its digest. The accepted export is partial because the atoms
      // are a picture, not a machine-readable graph. both() compares whole replies, so the content
      // and the digest also agree between HTTP and the CLI.
      const outerHttp = httpDoc
      const outerCli = cliDoc
      const svgCreate = request('op-svg-create', 'document.create', { title: 'SVG parity' })
      httpDoc = (await viaHttp(svgCreate)).body.result.document.id
      cliDoc = (await viaCli(svgCreate)).result.document.id
      const svgDraw = (id) => request('op-svg-draw', 'document.transaction', {
        document_id: id,
        expected_revision: 0,
        commands: [
          { op: 'add_atom', element: 'C', position: { x: 0, y: 0 }, radical: 'doublet' },
          { op: 'add_atom', element: 'O', position: { x: 26, y: 15 }, bond_to: { atom: 'a1', order: 'single' } },
          { op: 'update_settings', label_weight: 'bold' },
        ],
      })
      assert.equal((await both(svgDraw)).document_revision, 1)
      const svgBefore = await both((id) => request('op-svg-before', 'document.snapshot', { document_id: id }))
      const svgRefused = await both((id) => request('op-svg-refused', 'document.export', { format: 'svg', document_id: id }))
      assert.deepEqual(
        [svgRefused.outcome, svgRefused.diagnostics[0].code, svgRefused.diagnostics[0].details.features],
        ['error', 'loss_consent_required', ['label_typography']])
      const lossDigest = svgRefused.diagnostics[0].details.loss_digest
      const svgAccepted = await both((id) => request('op-svg-accepted', 'document.export', {
        format: 'svg', document_id: id, accepted_losses: lossDigest }))
      assert.equal(svgAccepted.outcome, 'partial')
      assert.match(svgAccepted.result.content, /<svg\b/)
      // render.scene returns, read-only and without consent, the layout the SVG above was drawn
      // from, as data. both() compares the whole replies with the document ids masked.
      const scene = await both((id) => request('op-render-scene', 'render.scene', { document_id: id }))
      assert.deepEqual(
        [scene.outcome, scene.model_id, scene.result.model, scene.result.font_table, scene.result.snapshot.revision],
        ['ok', 'chemifree-scene-12', 'chemifree-scene-12', svgAccepted.result.font_table, 1])
      assert.deepEqual(scene.result.view_box, svgAccepted.result.view_box, 'the scene and the SVG share one view box')
      assert.ok(scene.result.not_laid_out.includes('label_typography'), JSON.stringify(scene.result.not_laid_out))
      assert.ok(!scene.result.not_laid_out.includes('radical_mark'), 'the radical dot is laid out')
      assert.ok(!scene.result.not_laid_out.includes('chemical_graph'), 'the graph is laid out')
      // An SVG is written by document.export only: importing the one just written is refused.
      const svgImported = await both((id) => request('op-svg-import', 'document.import', {
        document_id: id, expected_revision: 1, format: 'svg', source: svgAccepted.result.content }))
      assert.deepEqual([svgImported.outcome, svgImported.diagnostics[0].code], ['error', 'unsupported_format'])
      // PNG picture export (P39): the same drawing rasterized with the bundled fonts. For this drawing the labels are
      // plain sans-serif at weights 400 and 500, both bundled, so the PNG reports the SVG losses unchanged. both()
      // compares the whole replies, PNG bytes included.
      const pngParameters = { format: 'png', dpi: 144, background: 'white' }
      const pngRefused = await both((id) => request('op-png-refused', 'document.export', { ...pngParameters, document_id: id }))
      assert.deepEqual([pngRefused.outcome, pngRefused.diagnostics[0].code], ['error', 'loss_consent_required'])
      assert.deepEqual(pngRefused.diagnostics[0].details.features, ['label_typography'], JSON.stringify(pngRefused.diagnostics[0].details))
      const pngAccepted = await both((id) => request('op-png-accepted', 'document.export', {
        ...pngParameters, document_id: id, accepted_losses: pngRefused.diagnostics[0].details.loss_digest }))
      assert.deepEqual(
        [pngAccepted.outcome, pngAccepted.model_id, pngAccepted.result.media_type, pngAccepted.result.background,
          pngAccepted.result.dpi, pngAccepted.result.font_bundle],
        ['partial', 'chemifree-png-1', 'image/png', 'white', 144, 'chemifree-raster-fonts-1'])
      assert.deepEqual(pngAccepted.loss_report, svgAccepted.loss_report, 'the PNG reports the SVG losses unchanged: same codes, paths and consent')
      const png = Buffer.from(pngAccepted.result.content, 'base64')
      assert.deepEqual([...png.subarray(0, 8)], [137, 80, 78, 71, 13, 10, 26, 10])
      assert.deepEqual(
        [png.readUInt32BE(16), png.readUInt32BE(20)],
        [Math.ceil(svgAccepted.result.view_box.width * 144 / 72), Math.ceil(svgAccepted.result.view_box.height * 144 / 72)])
      assert.deepEqual([pngAccepted.result.width_px, pngAccepted.result.height_px], [png.readUInt32BE(16), png.readUInt32BE(20)])
      const pngImported = await both((id) => request('op-png-import', 'document.import', {
        document_id: id, expected_revision: 1, format: 'png', source: pngAccepted.result.content }))
      assert.deepEqual([pngImported.outcome, pngImported.diagnostics[0].code], ['error', 'unsupported_format'])
      // PDF export (P40 S4a): without a page setup, one page sized to the drawing's view box, with the bundled fonts.
      // both() compares the whole replies, PDF bytes included, so the CLI process writes the bytes the server writes.
      const pdfRefused = await both((id) => request('op-pdf-refused', 'document.export', { format: 'pdf', document_id: id }))
      assert.deepEqual([pdfRefused.outcome, pdfRefused.diagnostics[0].code], ['error', 'loss_consent_required'])
      assert.deepEqual(pdfRefused.diagnostics[0].details.features, ['label_typography'], JSON.stringify(pdfRefused.diagnostics[0].details))
      const pdfAccepted = await both((id) => request('op-pdf-accepted', 'document.export', {
        format: 'pdf', document_id: id, accepted_losses: pdfRefused.diagnostics[0].details.loss_digest }))
      assert.deepEqual(
        [pdfAccepted.outcome, pdfAccepted.model_id, pdfAccepted.result.media_type, pdfAccepted.result.page_count,
          pdfAccepted.result.font_bundle],
        ['partial', 'chemifree-pdf-1', 'application/pdf', 1, 'chemifree-raster-fonts-1'])
      assert.deepEqual(pdfAccepted.result.pages,
        [{ index: 0, width_pt: svgAccepted.result.view_box.width, height_pt: svgAccepted.result.view_box.height }])
      assert.deepEqual(pdfAccepted.loss_report, svgAccepted.loss_report, 'without a page setup the PDF reports the SVG losses unchanged')
      assert.equal(Buffer.from(pdfAccepted.result.content, 'base64').subarray(0, 5).toString('latin1'), '%PDF-')
      const pdfImported = await both((id) => request('op-pdf-import', 'document.import', {
        document_id: id, expected_revision: 1, format: 'pdf', source: pdfAccepted.result.content }))
      assert.deepEqual([pdfImported.outcome, pdfImported.diagnostics[0].code], ['error', 'unsupported_format'])
      // The PNG and PDF exports are read-only too: the SVG, PNG and PDF exports and the refused imports change neither graph nor history.
      const svgAfter = await both((id) => request('op-svg-after', 'document.snapshot', { document_id: id }))
      assert.deepEqual(svgAfter.result, svgBefore.result, 'the exports and the refused import change neither graph nor history')
      httpDoc = outerHttp
      cliDoc = outerCli
    }

    // The CLI reads at most 1 MiB per request; the line ending, LF or CRLF, does not count.
    const LINE_LIMIT = 1024 * 1024
    /** A capabilities request padded with JSON whitespace to exactly `size` bytes. */
    const padded = (id, size) => {
      const text = request(id, 'capabilities.inspect', {})
      return `${text.slice(0, -1)}${' '.repeat(size - Buffer.byteLength(text))}}`
    }
    /** Writes `text` as is and resolves with the reply it gets. */
    const viaCliRaw = (text) =>
      new Promise((resolveReply) => {
        waiting.push(resolveReply)
        operations.stdin.write(text)
      })
    for (const ending of ['\n', '\r\n']) {
      const atLimit = await viaCliRaw(`${padded('op-limit', LINE_LIMIT)}${ending}`)
      assert.deepEqual([atLimit.outcome, atLimit.diagnostics], ['ok', []], `a 1 MiB request ending ${JSON.stringify(ending)}`)
    }
    const overLimit = await viaCliRaw(`${padded('op-over', LINE_LIMIT + 1)}\r\n`)
    assert.deepEqual([overLimit.envelope, overLimit.diagnostics[0].code], ['protocol_error', 'resource_limit'])
    const afterOver = await viaCli(request('op-after', 'capabilities.inspect', {}))
    assert.deepEqual([afterOver.request_id, afterOver.outcome], ['op-after', 'ok'], 'the next line still runs')
    operations.stdin.end()
    const [exitStatus] = await once(operations, 'exit')
    running.delete(operations)
    assert.equal(exitStatus, 0)
    assert.deepEqual(replies, [], 'one reply per request')
    const storedImport = cli('documents', 'show', cliDoc, '--json').body.document
    assert.equal(storedImport.revision, 3, 'the CLI process saved the last imported revision')
    assert.deepEqual(storedImport.atoms, cliSmilesImport.result.document.atoms, 'the CLI saved the original, MOL-imported and SMILES-imported atoms')

    // The HTTP adapter keeps the write guards, and answers what it cannot read in the envelope.
    const unguarded = await viaHttp(request('op-guard', 'document.create', {}), {})
    assert.deepEqual([unguarded.status, unguarded.body.code], [401, 'unauthorized'])
    const plain = await fetch(`${api.baseUrl}/api/v1/operations`, {
      method: 'POST',
      headers: { ...auth, 'content-type': 'text/plain' },
      body: request('op-plain', 'document.create', {}),
      signal: AbortSignal.timeout(5_000),
    })
    assert.equal(plain.status, 415)
    assert.deepEqual((await plain.json()).diagnostics[0].code, 'unsupported_media_type')
    const suffixed = await viaHttp(request('op-suffix', 'capabilities.inspect', {}), {
      ...auth,
      'content-type': 'application/merge-patch+json',
    })
    assert.deepEqual([suffixed.status, suffixed.body.outcome], [200, 'ok'], 'a +json type is JSON, as on the v1 routes')
    const oversized = await viaHttp(`${request('op-big', 'capabilities.inspect', {}).slice(0, -1)}${' '.repeat(256 * 1024)}}`)
    assert.deepEqual([oversized.status, oversized.body.diagnostics[0].code], [413, 'resource_limit'])
  }

  // ── Recorded states: a refused combination has the same reason over HTTP and the CLI ─────
  {
    const statesDoc = (await write('/api/v1/documents', { request_id: 'states-create', title: 'States' })).body.document.id
    const statesPath = `/api/v1/documents/${statesDoc}`
    const drawn = await write(`${statesPath}/transactions`, {
      request_id: 'states-draw',
      expected_revision: 0,
      commands: [
        { op: 'add_atom', element: 'C', position: { x: 0, y: 0 }, hydrogens: { mode: 'specified', count: 3 }, radical: 'doublet' },
        { op: 'add_atom', query: { kind: 'halogen' }, position: { x: 30, y: 0 }, bond_to: { atom: '$0', order: 'dative' } },
      ],
    })
    assert.equal(drawn.status, 200)
    // The CLI works on storage, so the drawing is saved first.
    assert.equal((await write(`${statesPath}/save`, { request_id: 'states-save', expected_revision: 1 })).status, 200)
    assert.deepEqual(cli('documents', 'show', statesDoc, '--json').body.document, drawn.body.document, 'HTTP = CLI view of states')
    for (const [name, command, reason] of [
      ['a charged query atom', { op: 'update_atom', atom: 'a2', charge: 1 }, 'query_atom_charge'],
      ['17 stated hydrogens', { op: 'update_atom', atom: 'a1', hydrogens: { mode: 'specified', count: 17 } }, 'hydrogen_count_out_of_range'],
      ['a query bond without its query', { op: 'update_bond', bond: 'b1', order: 'query' }, 'bond_query_missing'],
      ['attachment points out of order', { op: 'update_atom', atom: 'a1', attachment_points: [2, 1] }, 'attachment_points_invalid'],
      ['an element and a query', { op: 'update_atom', atom: 'a1', element: 'N', query: { kind: 'any' } }, 'atom_kind_conflict'],
    ]) {
      const commands = [{ op: 'update_atom', atom: 'a1', radical: 'triplet' }, command]
      const http = await write(`${statesPath}/transactions`, { request_id: `states-${reason}`, expected_revision: 1, commands })
      assert.deepEqual(
        [http.status, http.body.code, http.body.command_index, http.body.reason],
        [422, 'invalid_command', 1, reason],
        `${name} over HTTP`,
      )
      const viaCli = cli('documents', 'apply', statesDoc, '--expected-revision', '1', '--json', '--commands', JSON.stringify(commands))
      assert.deepEqual(
        [viaCli.status, viaCli.body.code, viaCli.body.command_index, viaCli.body.reason, viaCli.body.message],
        [1, 'invalid_command', 1, reason, http.body.message],
        `${name} from the CLI`,
      )
    }
    // A malformed value is a malformed body, without a reason, from either adapter.
    const malformed = [{ op: 'update_atom', atom: 'a1', radical: 'quartet' }]
    const badHttp = await write(`${statesPath}/transactions`, { request_id: 'states-malformed', expected_revision: 1, commands: malformed })
    assert.deepEqual([badHttp.status, badHttp.body.code, 'reason' in badHttp.body], [422, 'invalid_request', false])
    const badCli = cli('documents', 'apply', statesDoc, '--expected-revision', '1', '--json', '--commands', JSON.stringify(malformed))
    assert.deepEqual([badCli.body.code, 'reason' in badCli.body], ['invalid_request', false])
    assert.equal((await call(statesPath)).body.document.revision, 1, 'nothing changed')
  }

  // ── Document settings and preferences: the same rules, codes, and reasons over HTTP and the CLI
  // Preferences live in the data directory, so the CLI process and the API share them: a write
  // from one makes the other's stale write a revision conflict. A document copies its settings
  // when it is created and keeps them; settings are edited, reset, and imported as edits.
  {
    const put = (body) => call('/api/v1/preferences', { method: 'PUT', body, headers: auth })
    const shown = await call('/api/v1/preferences')
    assert.equal(shown.status, 200)
    assert.deepEqual(cli('preferences', 'show', '--json').body, shown.body, 'HTTP GET = CLI show of preferences')
    assert.deepEqual(
      [shown.body.revision, shown.body.computation.nmr.status, shown.body.computation.numeric_precision.status],
      [0, 'not_implemented', 'not_implemented'],
    )
    assert.equal(shown.body.computation.numeric_precision.followup, 'P60')
    assert.deepEqual(shown.body.computation.mass_precision, { status: 'available', owner: 'preferences', decimals: 2 })
    const before = (await write('/api/v1/documents', { request_id: 'style-before', title: 'Before preferences' })).body.document
    assert.equal(before.settings.label_font, 'sans-serif')
    assert.equal(before.settings.label_weight, 'normal')
    assert.equal((await write(`/api/v1/documents/${before.id}/save`, { request_id: 'style-before-save', expected_revision: 0 })).status, 200)
    const beforeBytes = readFileSync(join(dataDir, 'documents', `${before.id}.json`), 'utf8')

    // The CLI process writes first; the API's write from the same base is a conflict.
    const change = { ui: { theme: 'dark' }, new_documents: { label_font: 'monospace', label_weight: 'bold', label_underline: true, label_outline: true, label_shadow: true, bond_length_pt: 40 } }
    const viaCli = cli('preferences', 'set', '--expected-revision', '0', '--json', '--preferences', JSON.stringify(change))
    assert.deepEqual([viaCli.status, viaCli.body.revision], [0, 1])
    const stale = await put({ request_id: 'prefs-stale', expected_revision: 0, ...change })
    assert.deepEqual([stale.status, stale.body.code, stale.body.current_revision], [409, 'revision_conflict', 1])
    const staleCli = cli('preferences', 'set', '--expected-revision', '0', '--json', '--preferences', JSON.stringify(change))
    assert.deepEqual(
      [staleCli.status, staleCli.body.code, staleCli.body.current_revision, staleCli.body.message],
      [1, 'revision_conflict', 1, stale.body.message],
      'the same conflict from the CLI',
    )
    assert.ok(existsSync(join(dataDir, 'preferences.json')))

    // Computation preferences are refused alike, and nothing is stored.
    const computation = { ...change, computation: { nmr: { solvent: 'CDCl3' } } }
    const nmr = await put({ request_id: 'prefs-nmr', expected_revision: 1, ...computation })
    assert.deepEqual([nmr.status, nmr.body.code], [501, 'setting_not_implemented'])
    const nmrCli = cli('preferences', 'set', '--expected-revision', '1', '--json', '--preferences', JSON.stringify(computation))
    assert.deepEqual([nmrCli.status, nmrCli.body.code, nmrCli.body.message], [1, 'setting_not_implemented', nmr.body.message])
    const precision = { ...change, computation: { numeric_precision: null } }
    const precisionHttp = await put({ request_id: 'prefs-precision', expected_revision: 1, ...precision })
    assert.deepEqual([precisionHttp.status, precisionHttp.body.code], [501, 'setting_not_implemented'])
    assert.match(precisionHttp.body.message, /\(P60\)/)
    const precisionCli = cli('preferences', 'set', '--expected-revision', '1', '--json', '--preferences', JSON.stringify(precision))
    assert.deepEqual([precisionCli.status, precisionCli.body.code, precisionCli.body.message], [1, 'setting_not_implemented', precisionHttp.body.message])
    assert.equal((await call('/api/v1/preferences')).body.revision, 1, 'refused computation settings store nothing')
    // A preferred value out of range is refused with the setting's reason.
    const tooLarge = { ui: { theme: 'system' }, new_documents: { label_size_pt: 80 } }
    const large = await put({ request_id: 'prefs-large', expected_revision: 1, ...tooLarge })
    assert.deepEqual([large.status, large.body.code, large.body.reason], [422, 'invalid_request', 'label_size_out_of_range'])
    const largeCli = cli('preferences', 'set', '--expected-revision', '1', '--json', '--preferences', JSON.stringify(tooLarge))
    assert.deepEqual(
      [largeCli.status, largeCli.body.code, largeCli.body.reason, largeCli.body.message],
      [1, 'invalid_request', 'label_size_out_of_range', large.body.message],
    )
    assert.equal(cli('preferences', 'show', '--json').body.revision, 1, 'refusals store nothing')

    // New documents copy the preferences once; the document made before them keeps its own.
    const afterHttp = (await write('/api/v1/documents', { request_id: 'style-after', title: 'After preferences' })).body.document
    const afterCli = cli('documents', 'create', '--title', 'After preferences (CLI)', '--json').body.document
    for (const created of [afterHttp, afterCli]) {
      assert.deepEqual([created.settings.label_font, created.settings.bond_length_pt, created.settings.line_width_pt, created.settings.label_weight, created.settings.label_underline, created.settings.label_outline, created.settings.label_shadow], ['monospace', 40, 1.2, 'bold', true, true, true])
    }
    assert.equal(readFileSync(join(dataDir, 'documents', `${before.id}.json`), 'utf8'), beforeBytes, 'the earlier file is untouched')
    assert.equal(cli('documents', 'show', before.id, '--json').body.document.settings.label_font, 'sans-serif')
    assert.match(
      execFileSync(cliPath, ['documents', 'show', before.id], { env, encoding: 'utf8' }),
      /settings {2}bond length 30 pt · line width 1\.2 pt · labels sans-serif 12 pt/,
    )

    // update_settings refusals carry the same reason and message from either adapter.
    const cliDoc = afterCli.id
    for (const [name, command, reason] of [
      ['a bond length below 5 pt', { op: 'update_settings', bond_length_pt: 4.9 }, 'bond_length_out_of_range'],
      ['a line width of 0', { op: 'update_settings', line_width_pt: 0 }, 'line_width_out_of_range'],
      ['a label size over 72 pt', { op: 'update_settings', label_size_pt: 72.5 }, 'label_size_out_of_range'],
    ]) {
      const commands = [{ op: 'rename', title: 'Refused' }, command]
      const http = await write(`/api/v1/documents/${afterHttp.id}/transactions`, { request_id: `style-${reason}`, expected_revision: 0, commands })
      assert.deepEqual([http.status, http.body.code, http.body.command_index, http.body.reason], [422, 'invalid_command', 1, reason], `${name} over HTTP`)
      const refusedCli = cli('documents', 'apply', cliDoc, '--expected-revision', '0', '--json', '--commands', JSON.stringify(commands))
      assert.deepEqual(
        [refusedCli.status, refusedCli.body.code, refusedCli.body.command_index, refusedCli.body.reason, refusedCli.body.message],
        [1, 'invalid_command', 1, reason, http.body.message],
        `${name} from the CLI`,
      )
    }
    const badFont = [{ op: 'update_settings', label_font: 'cursive' }]
    const badFontHttp = await write(`/api/v1/documents/${afterHttp.id}/transactions`, { request_id: 'style-bad-font', expected_revision: 0, commands: badFont })
    assert.deepEqual([badFontHttp.status, badFontHttp.body.code, 'reason' in badFontHttp.body], [422, 'invalid_request', false])
    assert.equal(cli('documents', 'apply', cliDoc, '--expected-revision', '0', '--json', '--commands', JSON.stringify(badFont)).body.code, 'invalid_request')

    // Edited from the CLI, reset and imported over HTTP and from the CLI, each one undoable edit.
    const styled = cli('documents', 'apply', cliDoc, '--expected-revision', '0', '--json', '--commands',
      JSON.stringify([{ op: 'update_settings', carbon_labels: 'all', display_unit: 'mm', label_weight: 'bold', label_underline: true, label_outline: true, label_shadow: true }]))
    assert.deepEqual([styled.status, styled.body.document.settings.carbon_labels], [0, 'all'])
    assert.deepEqual(cli('documents', 'settings', 'show', cliDoc, '--json').body, styled.body.document.settings)
    const imported = await write(`/api/v1/documents/${afterHttp.id}/settings/import`, { request_id: 'style-import', expected_revision: 0, source: cliDoc })
    assert.deepEqual([imported.status, imported.body.document.settings, imported.body.session.undo_depth], [200, styled.body.document.settings, 1])
    const resetCli = cli('documents', 'settings', 'reset', cliDoc, '--to', 'defaults', '--expected-revision', '1', '--json')
    assert.deepEqual([resetCli.status, resetCli.body.document.settings], [0, shown.body.new_document_settings])
    // The CLI reads stored documents, so the imported style is saved first.
    assert.equal((await write(`/api/v1/documents/${afterHttp.id}/save`, { request_id: 'style-after-save', expected_revision: 1 })).status, 200)
    const importCli = cli('documents', 'settings', 'import', cliDoc, '--source', afterHttp.id, '--expected-revision', '2', '--json')
    assert.deepEqual([importCli.status, importCli.body.document.revision, importCli.body.document.settings], [0, 3, styled.body.document.settings])
    const missing = await write(`/api/v1/documents/${afterHttp.id}/settings/import`, { request_id: 'style-import-missing', expected_revision: 1, source: 'doc-ffffffffffffffff' })
    const missingCli = cli('documents', 'settings', 'import', cliDoc, '--source', 'doc-ffffffffffffffff', '--expected-revision', '3', '--json')
    assert.deepEqual([missing.status, missing.body.code], [404, 'document_not_found'])
    assert.deepEqual([missingCli.body.code, missingCli.body.message], ['document_not_found', missing.body.message])
    const resetHttp = await write(`/api/v1/documents/${afterHttp.id}/settings/reset`, { request_id: 'style-reset', expected_revision: 1, to: 'preferences' })
    assert.deepEqual(resetHttp.body.document.settings, cli('preferences', 'show', '--json').body.new_document_settings)

    // New documents take every setting of a document, and the preferences reset, from either adapter.
    const fromDocument = await write('/api/v1/preferences/import', { request_id: 'prefs-import', expected_revision: 1, document: cliDoc })
    assert.deepEqual([fromDocument.status, fromDocument.body.revision, fromDocument.body.new_document_settings], [200, 2, styled.body.document.settings])
    const resetPrefs = cli('preferences', 'reset', '--expected-revision', '2', '--json')
    assert.deepEqual([resetPrefs.status, resetPrefs.body.revision, resetPrefs.body.new_documents, resetPrefs.body.ui.theme], [0, 3, {}, 'system'])
    assert.deepEqual((await call('/api/v1/preferences')).body, resetPrefs.body, 'the API reads what the CLI wrote')
  }

  // ── Version 1 files (before graph and scene were separated) ─────────────────────────────
  // A version 1 file placed in the data directory opens over HTTP and from the CLI as one
  // scene instance with its history; reading writes nothing. The first save that replaces it,
  // from either adapter, keeps its exact bytes under migrated/. A newer version is refused.
  {
    const fixtures = resolve(import.meta.dirname, '../crates/providers/tests/data')
    const fixtureId = 'doc-00000000000000f1'
    const placed = (name, documentId) => {
      const bytes = readFileSync(join(fixtures, name), 'utf8').replaceAll(fixtureId, documentId)
      const path = join(dataDir, 'documents', `${documentId}.json`)
      writeFileSync(path, bytes)
      return { path, bytes }
    }
    const kept = (documentId) => join(dataDir, 'migrated', `${documentId}.v1.json`)

    const viaHttp = placed('v1-document.json', 'doc-00000000000000a1')
    const opened = await call('/api/v1/documents/doc-00000000000000a1')
    assert.equal(opened.status, 200)
    assert.equal(opened.body.document.revision, 4)
    assert.deepEqual(opened.body.document.scene.instances, [
      { id: 's1', page: 'p1', molecule: 'm1', positions: [{ atom: 'a1', x: 0, y: 0 }, { atom: 'a2', x: 30, y: 10.5 }] },
    ])
    assert.deepEqual(opened.body.document.atoms.map((atom) => atom.position), [{ x: 0, y: 0 }, { x: 30, y: 10.5 }])
    assert.deepEqual([opened.body.session.undo_depth, opened.body.session.redo_depth], [2, 1])
    assert.deepEqual(cli('documents', 'show', 'doc-00000000000000a1', '--json').body, opened.body, 'HTTP GET = CLI show of a version 1 file')
    assert.equal(readFileSync(viaHttp.path, 'utf8'), viaHttp.bytes, 'opening wrote nothing')
    assert.equal(existsSync(join(dataDir, 'migrated')), false)

    const undone = await write('/api/v1/documents/doc-00000000000000a1/undo', { request_id: 'v1-undo', expected_revision: 4 })
    assert.deepEqual(undone.body.document.scene.instances[0].positions[1], { atom: 'a2', x: 30, y: 0 }, 'migrated history undoes')
    const savedV1 = await write('/api/v1/documents/doc-00000000000000a1/save', { request_id: 'v1-save', expected_revision: 5 })
    assert.equal(savedV1.status, 200)
    assert.equal(readFileSync(kept('doc-00000000000000a1'), 'utf8'), viaHttp.bytes, 'the first save kept the exact version 1 bytes')
    assert.equal(JSON.parse(readFileSync(viaHttp.path, 'utf8')).format_version, 40)
    assert.deepEqual(cli('documents', 'show', 'doc-00000000000000a1', '--json').body.document, savedV1.body.document)

    const viaCli = placed('v1-document.json', 'doc-00000000000000a2')
    const redone = cli('documents', 'redo', 'doc-00000000000000a2', '--expected-revision', '4', '--json')
    assert.equal(redone.status, 0)
    assert.equal(redone.body.document.title, 'Fixture edited')
    assert.equal(readFileSync(kept('doc-00000000000000a2'), 'utf8'), viaCli.bytes, 'a CLI commit keeps it too')
    const again = cli('documents', 'undo', 'doc-00000000000000a2', '--expected-revision', '5', '--json')
    assert.equal(again.status, 0)
    assert.equal(readFileSync(kept('doc-00000000000000a2'), 'utf8'), viaCli.bytes, 'a later save leaves the kept copy')
    const listedIds = cli('documents', 'list', '--json').body.documents.map((item) => item.id)
    assert.ok(!listedIds.some((listedId) => listedId.includes('.v1')), 'kept copies are not documents')

    // A version 2 file (before recorded states) opens with the default states and its
    // history; its first save keeps the exact bytes as a version 2 copy.
    const keptV2 = (documentId) => join(dataDir, 'migrated', `${documentId}.v2.json`)
    const v2 = placed('v2-document.json', 'doc-00000000000000b2')
    const openedV2 = await call('/api/v1/documents/doc-00000000000000b2')
    assert.equal(openedV2.status, 200)
    assert.deepEqual(
      [openedV2.body.document.revision, openedV2.body.session.undo_depth, openedV2.body.session.redo_depth],
      [6, 4, 1],
    )
    for (const atom of openedV2.body.document.atoms) {
      assert.deepEqual(
        [atom.kind, atom.query, atom.hydrogens, atom.radical, atom.attachment_points],
        ['element', null, { mode: 'inferred' }, 'none', []],
        `${atom.id} has the default states`,
      )
    }
    assert.deepEqual(openedV2.body.document.bonds.map((bond) => [bond.order, bond.query]), [['double', null]])
    assert.deepEqual(cli('documents', 'show', 'doc-00000000000000b2', '--json').body, openedV2.body, 'HTTP GET = CLI show of a version 2 file')
    assert.equal(readFileSync(v2.path, 'utf8'), v2.bytes, 'opening wrote nothing')
    const radical = await write('/api/v1/documents/doc-00000000000000b2/transactions', {
      request_id: 'v2-radical',
      expected_revision: 6,
      commands: [{ op: 'update_atom', atom: 'a1', radical: 'doublet' }],
    })
    assert.equal(radical.status, 200)
    const savedV2 = await write('/api/v1/documents/doc-00000000000000b2/save', { request_id: 'v2-save', expected_revision: 7 })
    assert.equal(savedV2.status, 200)
    assert.equal(readFileSync(keptV2('doc-00000000000000b2'), 'utf8'), v2.bytes, 'the first save kept the exact version 2 bytes')
    assert.equal(JSON.parse(readFileSync(v2.path, 'utf8')).format_version, 40)
    assert.equal(cli('documents', 'show', 'doc-00000000000000b2', '--json').body.document.atoms[0].radical, 'doublet')
    const undoneV2 = cli('documents', 'undo', 'doc-00000000000000b2', '--expected-revision', '7', '--json')
    assert.equal(undoneV2.body.document.atoms[0].radical, 'none', 'the edit undoes after saving in version 40')

    // Both entry adapters preserve an old draft's exact bytes before recovering it as a copy.
    const oldDraft = (documentId) => {
      placed('v2-document.json', documentId)
      const bytes = readFileSync(join(fixtures, 'v2-draft.json'), 'utf8').replaceAll(fixtureId, documentId)
      const path = join(dataDir, 'drafts', `${documentId}.json`)
      mkdirSync(join(dataDir, 'drafts'), { recursive: true })
      writeFileSync(path, bytes)
      return { path, bytes, kept: join(dataDir, 'migrated', `${documentId}.draft.v2.json`) }
    }
    const httpDraft = oldDraft('doc-00000000000000c1')
    const cliDraft = oldDraft('doc-00000000000000c2')
    const httpCopy = await write('/api/v1/documents/doc-00000000000000c1/recover-as-copy', { request_id: 'old-draft-copy' })
    const cliCopy = cli('documents', 'recover-as-copy', 'doc-00000000000000c2', '--json')
    assert.equal(httpCopy.status, 201)
    assert.equal(cliCopy.status, 0)
    assert.deepEqual(httpCopy.body.document.atoms, cliCopy.body.document.atoms)
    assert.deepEqual(httpCopy.body.document.scene, cliCopy.body.document.scene)
    for (const draft of [httpDraft, cliDraft]) {
      assert.equal(existsSync(draft.path), false)
      assert.equal(readFileSync(draft.kept, 'utf8'), draft.bytes)
    }

    // This independently generated v4 fixture uses the merged P11 tree and reference format.
    const v4Id = 'doc-00000000000000d4'
    const v4 = placed('v4-scene-document.json', v4Id)
    const openedV4 = await call(`/api/v1/documents/${v4Id}`)
    assert.equal(openedV4.status, 200)
    assert.deepEqual([openedV4.body.document.revision, openedV4.body.session.undo_depth], [2, 2])
    assert.deepEqual(openedV4.body.document.selection, { objects: ['s4'], atoms: ['a1'], bonds: [] })
    assert.deepEqual(openedV4.body.document.scene.references, [{ source: 's4', target: { kind: 'atom', id: 'a1' } }])
    assert.equal(openedV4.body.document.settings.label_font, 'sans-serif')
    assert.deepEqual(cli('documents', 'show', v4Id, '--json').body, openedV4.body)
    assert.equal(readFileSync(v4.path, 'utf8'), v4.bytes, 'reading the older document writes nothing')
    const styleV4 = await write(`/api/v1/documents/${v4Id}/transactions`, {
      request_id: 'v4-style', expected_revision: 2, commands: [{ op: 'update_settings', label_font: 'serif' }],
    })
    assert.equal(styleV4.status, 200)
    const savedV4 = await write(`/api/v1/documents/${v4Id}/save`, { request_id: 'v4-save', expected_revision: 3 })
    assert.equal(savedV4.status, 200)
    assert.equal(readFileSync(join(dataDir, 'migrated', `${v4Id}.v4.json`), 'utf8'), v4.bytes)
    assert.equal(JSON.parse(readFileSync(v4.path, 'utf8')).format_version, 40)
    const undoneV4 = cli('documents', 'undo', v4Id, '--expected-revision', '3', '--json')
    assert.equal(undoneV4.body.document.settings.label_font, 'sans-serif')
    assert.deepEqual(undoneV4.body.document.scene.references, openedV4.body.document.scene.references)

    const newer = placed('v4-document.json', 'doc-00000000000000a3')
    newer.bytes = newer.bytes.replace('"format_version": 4', '"format_version": 41')
    writeFileSync(newer.path, newer.bytes)
    const refused = await call('/api/v1/documents/doc-00000000000000a3')
    assert.deepEqual([refused.status, refused.body.code], [500, 'document_unreadable'])
    assert.match(refused.body.message, /version 41/)
    const unreadable = (await call('/api/v1/documents')).body.unreadable.find((item) => item.id === 'doc-00000000000000a3')
    assert.match(unreadable?.message ?? '', /version 41; this build reads versions 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, and 40/)
    assert.equal(cli('documents', 'show', 'doc-00000000000000a3', '--json').body.code, 'document_unreadable')
    assert.equal(readFileSync(newer.path, 'utf8'), newer.bytes, 'a newer file is left untouched')
    assert.equal(existsSync(kept('doc-00000000000000a3')), false)
  }

  // The same scene transactions, selections and undo result through HTTP and the CLI.
  {
    const cliCreated = cli('documents', 'create', '--title', 'CLI scene', '--json')
    const httpCreated = await write('/api/v1/documents', { request_id: 'scene-create', title: 'HTTP scene' })
    assert.equal(cliCreated.status, 0)
    assert.equal(httpCreated.status, 201)
    const cliId = cliCreated.body.document.id
    const scenePath = `/api/v1/documents/${httpCreated.body.document.id}`
    const graphics = [
      { op: 'add_graphic', shape: 'line', points: [{ x: 0, y: 0 }, { x: 10, y: 0 }] },
      { op: 'add_graphic', shape: 'arrow', points: [{ x: 20, y: 0 }, { x: 30, y: 0 }] },
    ]
    const createdSelection = { objects: ['$0', '$1'], atoms: [], bonds: [] }
    const cliDrawn = cli('documents', 'apply', cliId, '--expected-revision', '0', '--json',
      '--commands', JSON.stringify(graphics), '--selection-after', JSON.stringify(createdSelection))
    const httpDrawn = await write(`${scenePath}/transactions`, {
      request_id: 'scene-draw', expected_revision: 0, commands: graphics, selection_after: createdSelection,
    })
    assert.equal(cliDrawn.status, 0)
    assert.equal(httpDrawn.status, 200)
    assert.deepEqual(cliDrawn.body.document.scene, httpDrawn.body.document.scene)
    assert.deepEqual(cliDrawn.body.document.selection, httpDrawn.body.document.selection)

    const group = [{ op: 'group', objects: ['s2', 's3'] }]
    const before = { objects: ['s2', 's3'], atoms: [], bonds: [] }
    const after = { objects: ['$0'], atoms: [], bonds: [] }
    const cliGrouped = cli('documents', 'apply', cliId, '--expected-revision', '1', '--json',
      '--commands', JSON.stringify(group), '--selection-before', JSON.stringify(before), '--selection-after', JSON.stringify(after))
    const httpGrouped = await write(`${scenePath}/transactions`, {
      request_id: 'scene-group', expected_revision: 1, commands: group, selection_before: before, selection_after: after,
    })
    assert.equal(cliGrouped.status, 0)
    assert.equal(httpGrouped.status, 200)
    assert.deepEqual(cliGrouped.body.document.scene, httpGrouped.body.document.scene)
    assert.deepEqual(cliGrouped.body.document.selection, httpGrouped.body.document.selection)

    const reference = [{ op: 'add_reference', source: 's2', target: { kind: 'object', id: 's3' } }]
    const cliLinked = cli('documents', 'apply', cliId, '--expected-revision', '2', '--json', '--commands', JSON.stringify(reference))
    const httpLinked = await write(`${scenePath}/transactions`, { request_id: 'scene-link', expected_revision: 2, commands: reference })
    assert.equal(cliLinked.status, 0)
    assert.equal(httpLinked.status, 200)
    assert.deepEqual(cliLinked.body.document.scene.references, httpLinked.body.document.scene.references)
    const deletion = [{ op: 'delete_objects', objects: ['s3'], mode: 'subtree' }]
    const cliRefused = cli('documents', 'apply', cliId, '--expected-revision', '3', '--json', '--commands', JSON.stringify(deletion))
    const httpRefused = await write(`${scenePath}/transactions`, { request_id: 'scene-delete', expected_revision: 3, commands: deletion })
    assert.deepEqual([cliRefused.status, cliRefused.body.code, cliRefused.body.reason], [1, 'invalid_command', 'reference_in_use'])
    assert.deepEqual([httpRefused.status, httpRefused.body.code, httpRefused.body.reason], [422, 'invalid_command', 'reference_in_use'])

    assert.equal(cli('documents', 'undo', cliId, '--expected-revision', '3', '--json').status, 0)
    assert.equal((await write(`${scenePath}/undo`, { request_id: 'scene-undo-link', expected_revision: 3 })).status, 200)
    const cliUndo = cli('documents', 'undo', cliId, '--expected-revision', '4', '--json')
    const httpUndo = await write(`${scenePath}/undo`, { request_id: 'scene-undo', expected_revision: 4 })
    assert.equal(cliUndo.status, 0)
    assert.equal(httpUndo.status, 200)
    assert.deepEqual(cliUndo.body.document.scene, httpUndo.body.document.scene)
    assert.deepEqual(cliUndo.body.document.selection, httpUndo.body.document.selection)
  }

  for (const [path, method, status, code] of [
    ['/api/v1/capabilities', 'POST', 405, 'method_not_allowed'],
    ['/api/v1/unknown', 'GET', 404, 'not_found'],
    ['/api/v2/health', 'GET', 404, 'not_found'],
  ]) {
    const response = await fetch(`${api.baseUrl}${path}`, { method, signal: AbortSignal.timeout(5_000) })
    assert.equal(response.status, status)
    const body = await response.json()
    assert.deepEqual([body.code, body.api_version], [code, 'v1'])
  }

  console.log(
    'Contract smoke passed: HTTP = CLI; document create/edit/undo/redo/save/reopen, write guards, ' +
      'revision and save conflicts, no revision reuse after discard, save failure, restart recovery, ' +
      'cross-process save lock (race and crash), recovery drafts (recover, discard, outdated copy, ' +
      'unreadable, autosave failure, copy at the session limit), save as copy (including a source draft that cannot be removed), ' +
      'storage feedback (lock waits, queued requests, lost replies, read-only storage), the document list (search, ' +
      'sort, rename, trash, restore, stale sessions, an interrupted delete), and drafts the service writes without a ' +
      'client (crash, stop, maximum wait, retry), operation contract 1 (HTTP = CLI, guards, protocol errors), and ' +
      'version 1 and 2 files (opened over HTTP and the CLI, migrated with history, the first save keeping the exact bytes, a newer version refused), ' +
      'old draft recovery preserving exact bytes through HTTP and the CLI, ' +
      'and refused combinations of recorded states (the same reason over HTTP and the CLI) verified.',
  )
} finally {
  for (const child of running) await stop(child)
  rmSync(dataDir, { recursive: true, force: true })
}
