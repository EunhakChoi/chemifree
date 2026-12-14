// Checks the web interface language: how a preference resolves to a language, the Korean and English
// catalogue, the layout refusal and runtime failure sentences in both languages, the language field of a
// preferences reply, and the preference writes behind the header's language and theme controls. Runs in
// Node against the app's own modules, without a browser.
import assert from 'node:assert/strict'
import { register } from 'node:module'
import { test } from 'node:test'

register('./lib/web-alias-hooks.mjs', import.meta.url)

const { en } = await import('../apps/web/src/lib/i18n/en.ts')
const { ko } = await import('../apps/web/src/lib/i18n/ko.ts')
const { placeholders, resolveLanguage, translate } = await import('../apps/web/src/lib/i18n/translate.ts')
const { layoutRefusalSentence } = await import('../apps/web/src/lib/layout-refusals.ts')
const { runtimeFailureOf, runtimeFailureSentence } = await import('../apps/web/src/lib/runtime-failure.ts')
const { ApiError, DEFAULT_SETTINGS, isPreferencesResponse } = await import('../apps/web/src/lib/document-contract.ts')
const { effectiveTheme, uiChange } = await import('../apps/web/src/editor/settings.ts')
const { sendWithOneRetry } = await import('../apps/web/src/hooks/preference-retry.ts')

/** Preferences as the service reports them; `overrides` replaces top-level fields. */
function preferences(overrides = {}) {
  const computation = (followup) => ({ status: 'not_implemented', owner: 'preferences', followup, note: 'Not yet.' })
  return {
    api_version: 'v1',
    revision: 2,
    ui: { theme: 'dark' },
    new_documents: { bond_length_pt: 40 },
    new_document_settings: { ...DEFAULT_SETTINGS, bond_length_pt: 40 },
    computation: { nmr: computation('P66'), numeric_precision: computation('P19') },
    ...overrides,
  }
}

const RESOLVE_CASES = [
  ['explicit en wins over a Korean browser', 'en', ['ko-KR'], 'en'],
  ['explicit ko wins over an English browser', 'ko', ['en-US'], 'ko'],
  ['system with Korean first gives ko', 'system', ['ko-KR', 'en-US'], 'ko'],
  ['system with a bare ko gives ko', 'system', ['ko'], 'ko'],
  ['system with KO-kr in any case gives ko', 'system', ['KO-kr'], 'ko'],
  ['system with English first ignores a later Korean', 'system', ['en-US', 'ko-KR'], 'en'],
  ['system with Konkani kok is not Korean', 'system', ['kok-IN'], 'en'],
  ['system with no browser language gives en', 'system', [], 'en'],
]
for (const [name, preference, browserLanguages, expected] of RESOLVE_CASES) {
  test(`resolveLanguage: ${name}`, () => {
    assert.equal(resolveLanguage(preference, browserLanguages), expected)
  })
}

test('the Korean catalogue has exactly the keys of the English one', () => {
  assert.deepEqual(Object.keys(ko).sort(), Object.keys(en).sort())
})
for (const key of Object.keys(en)) {
  test(`Korean text of ${key} is not empty`, () => {
    assert.equal(typeof ko[key], 'string', `ko ${key} is missing`)
    assert.notEqual(ko[key].trim(), '', `ko ${key} is empty`)
  })
  test(`Korean placeholders of ${key} match English`, () => {
    assert.equal(typeof ko[key], 'string', `ko ${key} is missing`)
    assert.deepEqual(placeholders(ko[key]), placeholders(en[key]), `placeholders of ko ${key}`)
  })
}

test('placeholders lists each name once, sorted', () => {
  assert.deepEqual(placeholders('{b} x {a} {b}'), ['a', 'b'])
})
test('placeholders of a message without names is empty', () => {
  assert.deepEqual(placeholders('Select atoms or bonds.'), [])
})

test('translate fills a named placeholder in English', () => {
  assert.equal(translate('en', 'document.revision', { revision: 7 }), 'Revision 7')
})
test('translate fills a named placeholder in Korean', () => {
  assert.equal(translate('ko', 'document.revision', { revision: 7 }), '리비전 7')
})
test('translate keeps a placeholder when no values are given', () => {
  assert.equal(translate('en', 'document.revision'), 'Revision {revision}')
})
test('translate keeps a placeholder whose name has no value', () => {
  assert.equal(translate('en', 'document.revision', { other: 1 }), 'Revision {revision}')
})
test('translate fills two named placeholders', () => {
  assert.equal(translate('en', 'capabilities.dataChecked', { loaded: 2, unavailable: 1 }), '2 datasets loaded; 1 unavailable.')
})

/** Each layout refusal code with the English sentence it had before the catalogue (the ring-size bound 12 for the large ring). */
const ENGLISH_REFUSALS = [
  ['object_selection', 'Graphics and placements are not laid out. Select atoms or bonds.'],
  ['ring_partly_in_layout_set', 'A ring is only partly in the layout. Select the whole ring, or turn off "Move only the selected atoms".'],
  ['fused_ring_in_layout_set', 'Bridged rings, rings that share more than one bond, and rings around a heavy central atom are not laid out yet.'],
  ['spiro_ring_in_layout_set', 'Spiro rings are not laid out yet.'],
  ['large_ring_in_layout_set', 'Rings of more than 12 atoms are not laid out yet.'],
  ['ring_core_not_regular', 'These fused rings cannot all be drawn as regular polygons (a ring atom ends a triple bond, or the rings form a cage), so they are not laid out.'],
  ['ring_analysis_failed', 'The ring analysis of this selection did not finish, so its rings are not laid out.'],
  ['stereo_in_layout', 'Atoms or bonds with stated stereo or a wedge, hashed or wavy mark are not moved by this layout.'],
  ['display_in_layout_set', 'Atoms shown as an abbreviation or fragment label are not laid out. Expand the label first.'],
  ['multiple_attachments', 'A part of the selection is attached to the rest of the drawing by more than one bond.'],
  ['coincident_fixed_atoms', 'Two fixed atoms lie at the same point next to the attachment atom.'],
  ['coordinate_out_of_range', 'A proposed position lies outside the drawing limits.'],
]
const UNKNOWN_REFUSAL_CODES = ['brand_new_reason', 'toString', 'constructor', '__proto__']

for (const [code, english] of ENGLISH_REFUSALS) {
  test(`layout refusal ${code} gives its English sentence by default`, () => {
    assert.equal(layoutRefusalSentence(code, null), english)
    assert.equal(layoutRefusalSentence(code, null, 'en'), english)
  })
  test(`layout refusal ${code} has a different non-empty Korean sentence`, () => {
    const korean = layoutRefusalSentence(code, 8, 'ko')
    assert.equal(typeof korean, 'string', `no Korean sentence for ${code}`)
    assert.notEqual(korean.trim(), '', `empty Korean sentence for ${code}`)
    assert.notEqual(korean, layoutRefusalSentence(code, 8, 'en'), `Korean sentence for ${code} is the English one`)
  })
}
test('layout refusal large_ring_in_layout_set shows the service limit in English', () => {
  assert.equal(layoutRefusalSentence('large_ring_in_layout_set', 8), 'Rings of more than 8 atoms are not laid out yet.')
})
test('layout refusal large_ring_in_layout_set shows the service limit in Korean', () => {
  const eight = layoutRefusalSentence('large_ring_in_layout_set', 8, 'ko')
  assert.ok(eight?.includes('8'), `Korean sentence with limit 8: ${eight}`)
  const defaultLimit = layoutRefusalSentence('large_ring_in_layout_set', null, 'ko')
  assert.ok(defaultLimit?.includes('12'), `Korean sentence with the default limit: ${defaultLimit}`)
})
for (const code of UNKNOWN_REFUSAL_CODES) {
  test(`unknown layout refusal ${code} gives null in both languages`, () => {
    assert.equal(layoutRefusalSentence(code, null), null)
    assert.equal(layoutRefusalSentence(code, null, 'ko'), null)
  })
}

/** How a rejected runtime read is classified for the runtime card, and the sentence each failure shows. */
test('a runtime read that timed out is a timeout', () => {
  assert.deepEqual(runtimeFailureOf(new DOMException('The operation timed out.', 'TimeoutError')), { kind: 'timeout' })
})
test('a runtime read the service never answered is unreachable', () => {
  assert.deepEqual(runtimeFailureOf(new TypeError('Failed to fetch')), { kind: 'unreachable' })
})
test('a runtime read that failed with a value other than an error is unreachable', () => {
  assert.deepEqual(runtimeFailureOf('network down'), { kind: 'unreachable' })
})
test('another runtime read error keeps its message', () => {
  assert.deepEqual(runtimeFailureOf(new Error('The local service returned HTTP 500.')), {
    kind: 'other',
    message: 'The local service returned HTTP 500.',
  })
})
test('the timeout sentence is the English one in English', () => {
  assert.equal(runtimeFailureSentence({ kind: 'timeout' }, 'en'), 'The local service did not respond within 5 seconds.')
})
test('the timeout sentence is Korean in Korean', () => {
  assert.equal(runtimeFailureSentence({ kind: 'timeout' }, 'ko'), '로컬 서비스가 5초 안에 응답하지 않았습니다.')
})
test('the unreachable sentence is the English one in English', () => {
  assert.equal(runtimeFailureSentence({ kind: 'unreachable' }, 'en'), 'The local service could not be reached.')
})
test('the unreachable sentence is Korean in Korean', () => {
  assert.equal(runtimeFailureSentence({ kind: 'unreachable' }, 'ko'), '로컬 서비스에 연결할 수 없습니다.')
})
test('an other failure shows its own message in English', () => {
  assert.equal(
    runtimeFailureSentence({ kind: 'other', message: 'The local service returned HTTP 500.' }, 'en'),
    'The local service returned HTTP 500.',
  )
})

test('a preferences reply without a language is accepted', () => {
  assert.equal(isPreferencesResponse(preferences()), true)
})
for (const language of ['system', 'en', 'ko']) {
  test(`a preferences reply with language ${language} is accepted`, () => {
    assert.equal(isPreferencesResponse(preferences({ ui: { theme: 'dark', language } })), true)
  })
}
for (const language of ['fr', 'KO', null, 1]) {
  test(`a preferences reply with language ${language} is refused`, () => {
    assert.equal(isPreferencesResponse(preferences({ ui: { theme: 'dark', language } })), false)
  })
}

const EFFECTIVE_THEME_CASES = [
  ['system follows a dark operating system', 'system', true, 'dark'],
  ['system follows a light operating system', 'system', false, 'light'],
  ['an explicit light theme ignores a dark operating system', 'light', true, 'light'],
  ['an explicit dark theme ignores a light operating system', 'dark', false, 'dark'],
]
for (const [name, theme, systemDark, expected] of EFFECTIVE_THEME_CASES) {
  test(`effectiveTheme: ${name}`, () => {
    assert.equal(effectiveTheme(theme, systemDark), expected)
  })
}

/** The header's theme toggle: the theme the page shows (with the operating system's flag) and the explicit theme it stores. */
const THEME_TOGGLE_CASES = [
  ['system shown dark stores light', 'system', true, 'light'],
  ['system shown light stores dark', 'system', false, 'dark'],
  ['light stored stores dark', 'light', true, 'dark'],
  ['dark stored stores light', 'dark', false, 'light'],
]
for (const [name, theme, systemDark, expected] of THEME_TOGGLE_CASES) {
  test(`theme toggle: ${name}`, () => {
    const target = effectiveTheme(theme, systemDark) === 'dark' ? 'light' : 'dark'
    assert.equal(target, expected)
    const latest = preferences({ ui: { theme }, new_documents: { label_font: 'serif', future_field: 1 } })
    const change = uiChange(latest, { theme: target })
    assert.deepEqual(change, { ui: { theme: expected }, new_documents: { label_font: 'serif' } })
    assert.equal('language' in change.ui, false, 'the language is left to the service')
    assert.equal('computation' in change, false, 'the computation is not part of a theme write')
  })
}

test('theme toggle: a revision conflict retry writes the theme fixed at the click, not the opposite of the reloaded one', async () => {
  // The page showed light (stored light); the click fixes dark. Another client stored dark meanwhile, then light again before the retry.
  const target = 'dark'
  const stale = preferences({ ui: { theme: 'light' }, revision: 1 })
  const fresh = preferences({ ui: { theme: 'light' }, revision: 3 })
  const sent = []
  const conflict = new ApiError('revision_conflict', 'changed', 409)
  const result = await sendWithOneRetry(
    stale,
    (current) => {
      const next = uiChange(current, { theme: target })
      if (!next) return null
      sent.push([current.revision, next.ui.theme])
      return current.revision === 1 ? Promise.reject(conflict) : Promise.resolve(current)
    },
    () => Promise.resolve(fresh),
  )
  assert.deepEqual(sent, [[1, 'dark'], [3, 'dark']])
  assert.equal(result, fresh)
})
test('theme toggle: a retry sends nothing when another client already stored the target theme', async () => {
  const stale = preferences({ ui: { theme: 'light' }, revision: 1 })
  const fresh = preferences({ ui: { theme: 'dark' }, revision: 2 })
  const sent = []
  const result = await sendWithOneRetry(
    stale,
    (current) => {
      const next = uiChange(current, { theme: 'dark' })
      if (!next) return null
      sent.push(current.revision)
      return Promise.reject(new ApiError('revision_conflict', 'changed', 409))
    },
    () => Promise.resolve(fresh),
  )
  assert.deepEqual(sent, [1])
  assert.equal(result, fresh)
})

test('uiChange language stores the language with the theme and the known new-document settings', () => {
  const latest = preferences({ ui: { theme: 'dark', language: 'system' }, new_documents: { label_font: 'serif', future_field: 1 } })
  assert.deepEqual(uiChange(latest, { language: 'ko' }), { ui: { theme: 'dark', language: 'ko' }, new_documents: { label_font: 'serif' } })
})
test('uiChange language is null when the language is stored already', () => {
  assert.equal(uiChange(preferences({ ui: { theme: 'dark', language: 'system' } }), { language: 'system' }), null)
})
test('uiChange language counts a reply without a language as system', () => {
  const latest = preferences()
  assert.equal(uiChange(latest, { language: 'system' }), null)
  assert.deepEqual(uiChange(latest, { language: 'en' }), { ui: { theme: 'dark', language: 'en' }, new_documents: { bond_length_pt: 40 } })
})

/** A `send` that answers each call with the next scripted outcome and records the preferences it was given. */
function scriptedSend(outcomes) {
  const received = []
  const send = (current) => {
    received.push(current)
    const next = outcomes.shift()
    if (next === undefined) throw new Error('send was called more often than the script allows')
    return next()
  }
  return { received, send }
}

/** A `reload` that answers with `fresh` and counts its calls. */
function reloadingWith(fresh) {
  const reloads = { count: 0 }
  const reload = async () => {
    reloads.count += 1
    return fresh
  }
  return { reload, reloads }
}

const revisionConflict = () => new ApiError('revision_conflict', 'The preferences changed on the service.', 409)

test('sendWithOneRetry sends once and reloads nothing when the first send succeeds', async () => {
  const latest = preferences({ revision: 2 })
  const saved = preferences({ revision: 3 })
  const { received, send } = scriptedSend([() => Promise.resolve(saved)])
  const { reload, reloads } = reloadingWith(preferences({ revision: 5 }))
  assert.equal(await sendWithOneRetry(latest, send, reload), saved)
  assert.equal(received.length, 1)
  assert.equal(received[0], latest)
  assert.equal(reloads.count, 0)
})
test('sendWithOneRetry retries once from the reloaded preferences after a revision conflict', async () => {
  const latest = preferences({ revision: 2 })
  const fresh = preferences({ revision: 5 })
  const saved = preferences({ revision: 6 })
  const { received, send } = scriptedSend([() => Promise.reject(revisionConflict()), () => Promise.resolve(saved)])
  const { reload, reloads } = reloadingWith(fresh)
  assert.equal(await sendWithOneRetry(latest, send, reload), saved)
  assert.equal(received.length, 2)
  assert.equal(received[1], fresh)
  assert.equal(reloads.count, 1)
})
test('sendWithOneRetry rejects with the conflict when the retry conflicts too', async () => {
  const { received, send } = scriptedSend([() => Promise.reject(revisionConflict()), () => Promise.reject(revisionConflict())])
  const { reload, reloads } = reloadingWith(preferences({ revision: 5 }))
  await assert.rejects(sendWithOneRetry(preferences(), send, reload), { code: 'revision_conflict' })
  assert.equal(received.length, 2)
  assert.equal(reloads.count, 1)
})
test('sendWithOneRetry rethrows another failure without reloading', async () => {
  const failure = new ApiError('unavailable', 'The service is not reachable.', 503)
  const { received, send } = scriptedSend([() => Promise.reject(failure)])
  const { reload, reloads } = reloadingWith(preferences({ revision: 5 }))
  await assert.rejects(sendWithOneRetry(preferences(), send, reload), (error) => error === failure)
  assert.equal(received.length, 1)
  assert.equal(reloads.count, 0)
})
test('sendWithOneRetry returns null without reloading when the first call sends nothing', () => {
  const { received, send } = scriptedSend([() => null])
  const { reload, reloads } = reloadingWith(preferences({ revision: 5 }))
  assert.equal(sendWithOneRetry(preferences(), send, reload), null)
  assert.equal(received.length, 1)
  assert.equal(reloads.count, 0)
})
test('sendWithOneRetry gives the reloaded preferences when the retry sends nothing', async () => {
  const fresh = preferences({ revision: 5 })
  const { received, send } = scriptedSend([() => Promise.reject(revisionConflict()), () => null])
  const { reload, reloads } = reloadingWith(fresh)
  assert.equal(await sendWithOneRetry(preferences(), send, reload), fresh)
  assert.equal(received[1], fresh)
  assert.equal(reloads.count, 1)
})
