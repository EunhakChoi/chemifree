// Korean and English interface in the browser (P90 S1). The header's language select and theme toggle write the service
// preferences at once, and the page follows them (html lang and the dark class); a reload keeps both. The Korean header,
// navigation, workspace title, toolbar and side-panel tab names show, and the Preferences dialog shows the stored language.
// At 1440x900 and 390x844 the workspace header, toolbar, canvas area and side panel do not overlap and the canvas help stays
// in the canvas area; the drawing is at least 480 px tall on desktop and 320 px on a phone, and nothing scrolls sideways at
// 390 or 320 px. Each side-panel tab holds its cards, and text typed in the Import card survives a tab switch. A header write
// that meets a revision conflict reloads the preferences and sends once more; a second conflict shows the alert and stores nothing.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { register } from 'node:module'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import { chromium } from 'playwright-core'
import { showSidePanelTab } from './lib/side-panel-tab.mjs'

register('./lib/web-alias-hooks.mjs', import.meta.url)
const { ko } = await import('../apps/web/src/lib/i18n/ko.ts')

const DESKTOP = { width: 1440, height: 900 }
const PHONE = { width: 390, height: 844 }
const NARROW = { width: 320, height: 800 }
const PREFERENCES = '/api/v1/preferences'
const REPOSITORY_URL = 'https://github.com/EunhakChoi/chemifree'
const TABS = ['inspect', 'files', 'layout', 'scene']
/** Each side-panel card, the tab that holds it, and the role and accessible name its section or aside gives it. */
const CARDS = [
  { tab: 'inspect', role: 'complementary', name: 'Selection' },
  { tab: 'inspect', role: 'region', name: 'Stereo' },
  { tab: 'inspect', role: 'complementary', name: 'Valence inspection' },
  { tab: 'inspect', role: 'region', name: 'Molecular properties' },
  { tab: 'inspect', role: 'region', name: 'Rings and aromaticity' },
  { tab: 'inspect', role: 'region', name: 'Graph identity' },
  { tab: 'inspect', role: 'region', name: 'Substructure search' },
  { tab: 'files', role: 'region', name: 'Import' },
  { tab: 'files', role: 'region', name: 'Export' },
  { tab: 'files', role: 'region', name: 'Page setup' },
  { tab: 'files', role: 'region', name: 'Native fragment clipboard' },
  { tab: 'files', role: 'region', name: 'User graph templates' },
  { tab: 'files', role: 'region', name: 'Scene graphics clipboard' },
  { tab: 'layout', role: 'region', name: 'Chain and ring layout' },
  { tab: 'layout', role: 'region', name: 'Placements' },
  { tab: 'scene', role: 'region', name: 'Scene' },
  { tab: 'scene', role: 'region', name: 'Ethyl abbreviation' },
  { tab: 'scene', role: 'region', name: 'Fragment display' },
  { tab: 'scene', role: 'region', name: 'Captions' },
]
/** The workspace regions that must not overlap, as keys of the boxes `workspaceBoxes` returns. */
const REGION_PAIRS = [['header', 'toolbar'], ['header', 'canvas'], ['header', 'panel'], ['toolbar', 'canvas'], ['toolbar', 'panel'], ['canvas', 'panel']]

const isPreferences = (url) => new URL(url).pathname === PREFERENCES

/** Whether two boxes share some area; edges that only touch, within half a pixel, do not count. */
function intersects(a, b) {
  return a.x < b.x + b.width - 0.5 && b.x < a.x + a.width - 0.5 && a.y < b.y + b.height - 0.5 && b.y < a.y + a.height - 0.5
}

/** Whether `inner` lies within `outer`, with half a pixel of tolerance. */
function inside(inner, outer) {
  return inner.x >= outer.x - 0.5 && inner.y >= outer.y - 0.5 && inner.x + inner.width <= outer.x + outer.width + 0.5 && inner.y + inner.height <= outer.y + outer.height + 0.5
}

const work = mkdtempSync(join(tmpdir(), 'chemifree-i18n-'))
const storedPath = join(work, 'preferences.json')
let api
let server
let browser
let log = ''
let stage = 'build'
let passed = false
try {
  execFileSync('cargo', ['build', '--locked', '--package', 'chemifree-api'], { stdio: 'inherit' })
  const metadata = JSON.parse(execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked'], { encoding: 'utf8' }))
  const env = { ...process.env, CHEMIFREE_DATA_DIR: work }
  delete env.CHEMIFREE_MODEL_DATA_ROOT
  delete env.CHEMIFREE_MODEL_TRUSTED_REGISTRY
  api = spawn(resolve(metadata.target_directory, 'debug', `chemifree-api${process.platform === 'win32' ? '.exe' : ''}`), ['--port', '0'], { env, stdio: ['ignore', 'ignore', 'pipe'] })
  const base = await new Promise((ready, reject) => {
    const timer = setTimeout(() => reject(new Error(`API startup timed out: ${log}`)), 15_000)
    api.once('error', (error) => { clearTimeout(timer); reject(error) })
    api.once('exit', (code) => { clearTimeout(timer); reject(new Error(`API exited (${code}): ${log}`)) })
    api.stderr.on('data', (data) => {
      log += data.toString()
      const match = log.match(/listening on (http:\/\/127\.0\.0\.1:\d+)/)
      if (match) { clearTimeout(timer); ready(match[1]) }
    })
  })
  const token = await (await fetch(`${base}/api/v1/session`)).json()
  const headers = { 'content-type': 'application/json', [token.header]: token.token, origin: base }
  const put = (body) => fetch(`${base}${PREFERENCES}`, { method: 'PUT', headers, body: JSON.stringify(body) })
  const served = async () => (await fetch(`${base}${PREFERENCES}`)).json()
  /** The preferences as the service stored them: the file is written before the service replies to a write. */
  const onDisk = () => JSON.parse(readFileSync(storedPath, 'utf8'))

  stage = 'seed the preferences (system theme, serif new-document labels) and a drawing with two atoms and a bond'
  const seeded = await put({ request_id: 'seed', expected_revision: 0, ui: { theme: 'system' }, new_documents: { label_font: 'serif' } })
  assert.equal(seeded.status, 200, await seeded.text())
  const create = await fetch(`${base}/api/v1/documents`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'doc', title: 'I18n drawing' }) })
  const createdText = await create.text()
  assert.equal(create.status, 201, createdText)
  const created = JSON.parse(createdText).document
  const id = created.id
  const drawn = await fetch(`${base}/api/v1/documents/${id}/transactions`, { method: 'POST', headers, body: JSON.stringify({ request_id: 'doc-atoms', expected_revision: created.revision, commands: [
    { op: 'add_atom', element: 'O', position: { x: 100, y: 100 } },
    { op: 'add_atom', element: 'C', position: { x: 130, y: 100 }, bond_to: { atom: '$0', order: 'single' } },
  ] }) })
  assert.equal(drawn.status, 200, await drawn.text())

  server = await createServer({
    root: fileURLToPath(new URL('../apps/web', import.meta.url)),
    configFile: fileURLToPath(new URL('../apps/web/vite.config.ts', import.meta.url)),
    server: { host: '127.0.0.1', port: 5173, strictPort: true, proxy: { '/api': base } },
  })
  await server.listen()
  browser = await chromium.launch({ executablePath: process.env.CHEMIFREE_BROWSER, headless: true })
  const context = await browser.newContext({ viewport: DESKTOP, locale: 'en-US' })
  const page = await context.newPage()
  page.setDefaultTimeout(10_000)
  const errors = []
  // Every preferences write the page sends, and every reply to a request on the preferences path, in order.
  const writes = []
  const replies = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('request', (request) => { if (request.method() === 'PUT' && isPreferences(request.url())) writes.push(request.postDataJSON()) })
  page.on('response', (response) => { if (isPreferences(response.url())) replies.push(`${response.request().method()} ${response.status()}`) })

  const header = page.getByTestId('app-header')
  const toggle = page.getByTestId('theme-toggle')
  const languageSelect = page.getByTestId('language-select')
  const sidePanel = page.getByTestId('side-panel')
  const canvas = page.locator('svg[data-structure-canvas]')

  /** Runs `action`, which sends one preferences write, and returns the body the page sent; the service must save it. */
  async function saves(action) {
    const [reply] = await Promise.all([
      page.waitForResponse((response) => response.request().method() === 'PUT' && isPreferences(response.url())),
      action(),
    ])
    assert.equal(reply.status(), 200, await reply.text())
    return writes.at(-1)
  }
  /** Waits up to 10 s for the page's dark class to be `dark`, then asserts it. */
  async function darkIs(dark) {
    await page.waitForFunction((expected) => document.documentElement.classList.contains('dark') === expected, dark).catch(() => {})
    assert.equal(await page.evaluate(() => document.documentElement.classList.contains('dark')), dark, `the page is ${dark ? 'dark' : 'light'}`)
  }
  /** Waits up to 10 s for the html lang to be `language`, then asserts it. */
  async function langIs(language) {
    await page.waitForFunction((expected) => document.documentElement.lang === expected, language).catch(() => {})
    assert.equal(await page.evaluate(() => document.documentElement.lang), language, `html lang is ${language}`)
  }
  /** Waits up to 10 s for the element with `testId` to carry the attribute `name` as `value`, then asserts it. */
  async function attributeIs(testId, name, value) {
    await page.waitForFunction(([id, attribute, expected]) => document.querySelector(`[data-testid="${id}"]`)?.getAttribute(attribute) === expected, [testId, name, value]).catch(() => {})
    assert.equal(await page.getByTestId(testId).getAttribute(name), value, `${testId} has ${name} "${value}"`)
  }
  /** The box of `locator` in the viewport; the element must be shown. */
  async function boxOf(locator, what) {
    await locator.waitFor()
    const box = await locator.boundingBox()
    assert.notEqual(box, null, `${what} is shown`)
    return box
  }
  /** Sets the viewport, then asserts that the workspace regions do not overlap and that the canvas help lies in the canvas area. */
  async function workspaceBoxes(viewport) {
    await page.setViewportSize(viewport)
    const boxes = {
      header: await boxOf(page.getByTestId('workspace-header'), 'the workspace header'),
      toolbar: await boxOf(page.getByTestId('workspace-toolbar'), 'the workspace toolbar'),
      canvas: await boxOf(page.getByTestId('canvas-area'), 'the canvas area'),
      panel: await boxOf(sidePanel, 'the side panel'),
    }
    const size = `${viewport.width}x${viewport.height}`
    for (const [first, second] of REGION_PAIRS) {
      assert.equal(intersects(boxes[first], boxes[second]), false, `${size}: ${first} ${JSON.stringify(boxes[first])} and ${second} ${JSON.stringify(boxes[second])} do not overlap`)
    }
    const help = await boxOf(page.locator('#canvas-view-help'), 'the canvas help')
    assert.equal(inside(help, boxes.canvas), true, `${size}: the canvas help ${JSON.stringify(help)} lies in the canvas area ${JSON.stringify(boxes.canvas)}`)
    return boxes
  }
  /** Pixels the page scrolls sideways beyond the viewport; zero or less when nothing overflows. */
  const sidewaysOverflow = () => page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)
  /** Opens the seeded drawing from the document list (its button stays English) and waits for its canvas. */
  async function openDocument() {
    await page.locator(`li[data-document-id="${id}"]`).getByRole('button', { name: 'Open', exact: true }).click()
    await canvas.waitFor()
  }

  stage = 'the header shows the language select and theme toggle before the GitHub link, in English; system dark shows the light switch'
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.goto('http://127.0.0.1:5173/')
  await page.waitForFunction(() => document.querySelector('[data-testid="theme-toggle"]')?.disabled === false)
  await darkIs(true)
  await langIs('en')
  assert.equal(await languageSelect.getAttribute('aria-label'), 'Language', 'the language select is labelled in English')
  assert.equal((await languageSelect.locator('[data-slot="select-value"]').textContent()).trim(), 'English', 'the language select shows the browser language')
  assert.equal(await toggle.getAttribute('aria-label'), 'Switch to light theme', 'the system dark theme offers the light switch')
  assert.equal(await header.getByRole('link', { name: 'GitHub', exact: true }).count(), 1, 'the GitHub link is in the header')
  const toggleBeforeGitHub = await page.evaluate((url) => {
    const theme = document.querySelector('[data-testid="app-header"] [data-testid="theme-toggle"]')
    const github = document.querySelector(`[data-testid="app-header"] a[href="${url}"]`)
    return theme !== null && github !== null && (theme.compareDocumentPosition(github) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0
  }, REPOSITORY_URL)
  assert.equal(toggleBeforeGitHub, true, 'the theme toggle comes before the GitHub link in the header')

  stage = 'with system dark, the theme toggle stores the explicit opposite (light) and omits the language, which the service keeps'
  const beforeTheme = onDisk()
  const themeWrite = await saves(() => toggle.click())
  assert.equal(themeWrite.expected_revision, beforeTheme.revision, 'the write carries the revision on screen')
  assert.deepEqual(themeWrite.ui, { theme: 'light' }, 'the toggle sends no language')
  assert.deepEqual(themeWrite.new_documents, { label_font: 'serif' }, 'the toggle keeps the new-document settings')
  await darkIs(false)
  await attributeIs('theme-toggle', 'aria-label', 'Switch to dark theme')
  assert.deepEqual(onDisk().ui, { theme: 'light' }, 'the stored theme is light, and the system language is not stored')
  assert.deepEqual(onDisk().new_documents, { label_font: 'serif' }, 'the new-document settings survive the write')
  assert.equal(onDisk().revision, beforeTheme.revision + 1, 'one write is one revision')

  stage = 'the language select writes ui.language with the revision on screen and applies at once'
  const beforeLanguage = onDisk()
  await languageSelect.click()
  const languageWrite = await saves(() => page.getByRole('option', { name: '한국어', exact: true }).click())
  assert.equal(languageWrite.expected_revision, beforeLanguage.revision, 'the language write carries the revision on screen')
  assert.deepEqual(languageWrite.ui, { theme: 'light', language: 'ko' }, 'the language write names the language and keeps the theme')
  assert.deepEqual(languageWrite.new_documents, { label_font: 'serif' }, 'the language write keeps the new-document settings')
  await langIs('ko')
  await attributeIs('language-select', 'aria-label', ko['header.language'])
  await attributeIs('theme-toggle', 'aria-label', ko['header.themeToDark'])
  assert.equal((await languageSelect.locator('[data-slot="select-value"]').textContent()).trim(), '한국어', 'the select shows the language name in that language')
  assert.deepEqual(onDisk().ui, { theme: 'light', language: 'ko' }, 'the language is stored with the theme')

  stage = 'in Korean the theme toggle stores dark and keeps the language'
  const darkWrite = await saves(() => toggle.click())
  assert.deepEqual(darkWrite.ui, { theme: 'dark' }, 'the toggle sends no language, so the stored language stays ko')
  await darkIs(true)
  await attributeIs('theme-toggle', 'aria-label', ko['header.themeToLight'])
  assert.deepEqual(onDisk().ui, { theme: 'dark', language: 'ko' }, 'the stored theme is dark and the language stays ko')

  stage = 'the Korean navigation, workspace title and document list show, and the drawing opens'
  for (const key of ['nav.workspace', 'nav.runtime', 'nav.capabilities']) {
    await page.getByRole('link', { name: ko[key], exact: true }).waitFor()
  }
  await page.getByRole('link', { name: ko['shell.brandLabel'], exact: true }).waitFor()
  await page.getByRole('heading', { name: ko['workspace.title'], exact: true }).waitFor()
  await openDocument()
  await page.getByTestId('workspace-header').getByText(ko['workspace.descriptionOpen'], { exact: true }).waitFor()

  stage = 'the Korean toolbar names its tool group and the select tool, the header actions have Korean names and a Korean tooltip, and the side-panel tabs have Korean names'
  const toolbar = page.getByTestId('workspace-toolbar')
  await toolbar.getByRole('group', { name: ko['toolbar.tool'], exact: true }).waitFor()
  await toolbar.getByRole('button', { name: ko['tool.select'], exact: true }).waitFor()
  for (const key of ['document.saveAsCopy', 'document.closeDocument', 'document.style', 'workspace.preferences']) {
    await page.getByRole('button', { name: ko[key], exact: true }).waitFor()
  }
  await page.getByRole('button', { name: ko['document.saveAsCopy'], exact: true }).hover()
  await page.getByText(ko['document.saveAsCopy'], { exact: true }).waitFor()
  await page.mouse.move(0, 0)
  for (const key of ['sidePanel.inspect', 'sidePanel.files', 'sidePanel.layout', 'sidePanel.scene']) {
    await page.getByRole('tab', { name: ko[key], exact: true }).waitFor()
  }

  stage = 'each side-panel tab shows its own cards and hides the cards of the other tabs'
  for (const tab of TABS) {
    await showSidePanelTab(page, tab)
    for (const card of CARDS) {
      // A card is shown while its tab is selected; the other tabs stay mounted but hidden.
      await sidePanel.getByRole(card.role, { name: card.name, exact: true }).waitFor({ state: card.tab === tab ? 'visible' : 'hidden' })
    }
  }

  stage = 'text typed in the Import card survives a switch to another tab and back'
  await showSidePanelTab(page, 'files')
  const importText = sidePanel.getByRole('region', { name: 'Import', exact: true }).getByLabel('Text to import', { exact: true })
  await importText.fill('CCO')
  await showSidePanelTab(page, 'inspect')
  await showSidePanelTab(page, 'files')
  assert.equal(await importText.inputValue(), 'CCO', 'the Import text is kept while its tab is hidden')

  stage = 'the Preferences dialog shows the language row with the stored language'
  await page.getByRole('button', { name: ko['workspace.preferences'], exact: true }).click()
  const dialog = page.getByRole('dialog', { name: 'Preferences', exact: true })
  await dialog.waitFor()
  const dialogLanguage = dialog.locator('#preferences-language')
  await dialogLanguage.waitFor()
  assert.equal((await dialogLanguage.locator('[data-slot="select-value"]').textContent()).trim(), '한국어', 'the dialog language row shows the stored language')
  await dialog.getByRole('button', { name: 'Done', exact: true }).click()
  await dialog.waitFor({ state: 'hidden' })

  stage = 'at 1440x900 the regions do not overlap, the canvas help stays in the canvas area, and the drawing is at least 480 px tall and fills the viewport'
  await showSidePanelTab(page, 'inspect')
  const desktop = await workspaceBoxes(DESKTOP)
  const drawing = await boxOf(canvas, 'the drawing')
  assert.ok(drawing.height >= 480, `the drawing is ${drawing.height} px tall at 1440x900`)
  const innerHeight = await page.evaluate(() => window.innerHeight)
  assert.ok(desktop.canvas.height >= innerHeight - 160, `the canvas area is ${desktop.canvas.height} px tall in a ${innerHeight} px viewport`)

  stage = 'at 390x844 the regions do not overlap, the drawing is at least 320 px tall, and nothing scrolls sideways'
  await workspaceBoxes(PHONE)
  const phoneDrawing = await boxOf(canvas, 'the drawing')
  assert.ok(phoneDrawing.height >= 320, `the drawing is ${phoneDrawing.height} px tall at 390x844`)
  assert.ok(await sidewaysOverflow() <= 0, 'the page does not scroll sideways at 390 px')

  stage = 'at 320x800 nothing scrolls sideways'
  await page.setViewportSize(NARROW)
  assert.ok(await sidewaysOverflow() <= 0, 'the page does not scroll sideways at 320 px')

  stage = 'a reload keeps the language and the theme, and the page follows them'
  await page.setViewportSize(DESKTOP)
  await page.reload()
  await openDocument()
  await langIs('ko')
  await darkIs(true)
  assert.equal((await languageSelect.locator('[data-slot="select-value"]').textContent()).trim(), '한국어', 'the language select shows the kept language after a reload')
  assert.deepEqual(onDisk().ui, { theme: 'dark', language: 'ko' }, 'the reload finds the stored choice')

  stage = 'a header write that meets a revision conflict reloads the preferences and sends once more, with no alert'
  const current = await served()
  const bump = await put({ request_id: 'bump', expected_revision: current.revision, ui: { theme: current.ui.theme }, new_documents: { label_font: 'serif', bond_length_pt: 40 } })
  assert.equal(bump.status, 200, await bump.text())
  replies.length = 0
  writes.length = 0
  const saved = page.waitForResponse((response) => response.request().method() === 'PUT' && isPreferences(response.url()) && response.status() === 200).then(() => 'saved', () => 'not saved')
  await toggle.click()
  const outcome = await Promise.race([saved, header.getByTestId('header-preferences-error').waitFor().then(() => 'alert shown')])
  assert.equal(outcome, 'saved', 'the retry saves the write, and no alert is shown')
  assert.deepEqual(replies, ['PUT 409', 'GET 200', 'PUT 200'], 'the conflict is answered by a reload and one more write')
  assert.deepEqual(writes.map((body) => body.expected_revision), [current.revision, current.revision + 1], 'the retry is built from the fresh revision')
  await darkIs(false)
  assert.deepEqual(onDisk().ui, { theme: 'light', language: 'ko' }, 'the retry stores the opposite of the fresh theme and keeps the language')
  assert.deepEqual(onDisk().new_documents, { label_font: 'serif', bond_length_pt: 40 }, 'the retry keeps the fresh new-document settings')
  assert.equal(await header.getByTestId('header-preferences-error').count(), 0, 'no alert is left after the retry')

  stage = 'a second revision conflict shows the conflict alert and stores nothing'
  const beforeConflict = onDisk()
  let conflicts = 0
  await page.route('**/api/v1/preferences', async (route) => {
    if (route.request().method() === 'PUT' && conflicts < 2) {
      conflicts += 1
      await route.fulfill({ status: 409, contentType: 'application/json', body: JSON.stringify({ code: 'revision_conflict', message: 'Preferences changed elsewhere.', current_revision: beforeConflict.revision }) })
      return
    }
    await route.continue()
  })
  await toggle.click()
  const conflict = header.getByTestId('header-preferences-error')
  await conflict.waitFor()
  await conflict.getByText(ko['preferences.conflictTitle'], { exact: true }).waitFor()
  await page.unroute('**/api/v1/preferences')
  assert.equal(conflicts, 2, 'both writes met the conflict')
  assert.deepEqual(onDisk(), beforeConflict, 'nothing is stored after the two conflicts')
  await darkIs(false)

  stage = 'no page errors'
  assert.deepEqual(errors, [])
  passed = true
  console.log('Korean and English interface: header controls, language and theme writes, reload, retry and conflict, Korean shell and tab names, the Preferences language row, side-panel tabs and the layout at 1440x900, 390x844 and 320x800 passed.')
} finally {
  await browser?.close()
  await server?.close()
  if (api?.pid && api.exitCode === null && api.signalCode === null) { const exited = once(api, 'exit'); api.kill('SIGTERM'); const force = setTimeout(() => api.kill('SIGKILL'), 5000); await exited; clearTimeout(force) }
  if (passed) rmSync(work, { recursive: true, force: true })
  else console.error(`Interface language browser check failed at ${stage}; artifacts: ${work}\n${log}`)
}
