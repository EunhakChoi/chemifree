/**
 * The editor's side panel keeps its cards in four tabs (`inspect`, `files`, `layout` and `scene`). Every tab stays mounted,
 * but the tabs that are not selected are hidden, so a check selects the tab that holds a card before it uses the card.
 */
/** Shows one tab of the side panel and waits until it is selected. */
export async function showSidePanelTab(page, tab) {
  await page.getByTestId(`side-tab-${tab}`).click()
  await page.waitForFunction((id) =>
    document.querySelector(`[data-testid="side-tab-${id}"]`)?.getAttribute('aria-selected') === 'true', tab)
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

/** Whether `locator` matches a visible element now. */
async function shown(locator) {
  return (await locator.count()) > 0 && (await locator.first().isVisible())
}

/**
 * `recipe` (the calls that built a locator from the page) replayed so that role queries also match hidden elements, which
 * is how an element in a tab that is not selected is found.
 */
function withHidden(page, recipe) {
  let locator = page
  for (const [method, args] of recipe) {
    locator = method === 'getByRole' ? locator.getByRole(args[0], { ...args[1], includeHidden: true }) : locator[method](...args)
  }
  return locator
}

/**
 * Makes `locator` visible by showing the side-panel tab that holds it. Returns true when the element is visible; false
 * when it is not (yet) there, or is hidden for another reason, in which case no tab is changed.
 */
async function reveal(page, locator, recipe) {
  if (await shown(locator)) return true
  // An open dialog or popup blocks the tabs, and what it shows is not in the side panel.
  if (await page.evaluate(() => document.querySelector('[role="dialog"], [role="alertdialog"], [role="listbox"], [role="menu"], [data-base-ui-inert]') !== null)) return false
  const hidden = withHidden(page, recipe)
  if ((await hidden.count()) === 0) return false
  const trigger = await hidden.first().evaluate((element) => element.closest('[role="tabpanel"]')?.getAttribute('aria-labelledby') ?? null)
  if (trigger === null) return false
  await page.locator(`[id="${trigger}"]`).click()
  await page.waitForFunction((id) => document.getElementById(id)?.getAttribute('aria-selected') === 'true', trigger)
  return shown(locator)
}

/** Methods that need their element visible; a locator that is hidden in another tab is revealed first. */
const REVEALING = new Set([
  'click', 'dblclick', 'tap', 'fill', 'clear', 'press', 'pressSequentially', 'type', 'check', 'uncheck', 'setChecked',
  'selectOption', 'selectText', 'hover', 'focus', 'blur', 'setInputFiles', 'dragTo', 'scrollIntoViewIfNeeded',
  'isDisabled', 'isEnabled', 'isChecked', 'isEditable', 'innerText', 'textContent', 'getAttribute', 'inputValue', 'boundingBox', 'screenshot',
])
const LOCATOR_BUILDERS = ['locator', 'getByRole', 'getByText', 'getByLabel', 'getByTestId', 'getByPlaceholder', 'getByTitle', 'getByAltText']
/** Methods that build another locator from this one, whose result is wrapped too. */
const DERIVING = new Set([...LOCATOR_BUILDERS, 'first', 'last', 'nth', 'filter', 'and', 'or'])
const PAGE_DERIVING = new Set(LOCATOR_BUILDERS)

function wrapLocator(page, locator, recipe) {
  return new Proxy(locator, {
    get(target, property) {
      const value = Reflect.get(target, property, target)
      if (typeof value !== 'function') return value
      if (DERIVING.has(property)) return (...args) => wrapLocator(page, value.apply(target, args), [...recipe, [property, args]])
      if (REVEALING.has(property)) {
        return async (...args) => {
          // The element may not be there yet, so reveal it as soon as it is, within the time an action waits anyway.
          const deadline = Date.now() + (args.at(-1)?.timeout ?? 30_000)
          while (Date.now() < deadline && !(await reveal(page, target, recipe))) await sleep(150)
          return value.apply(target, args)
        }
      }
      if (property === 'waitFor') {
        return async (options = {}) => {
          const state = options.state ?? 'visible'
          const deadline = Date.now() + (options.timeout ?? 30_000)
          if (state === 'visible') {
            while (Date.now() < deadline && !(await reveal(page, target, recipe))) await sleep(150)
          }
          return value.call(target, { ...options, timeout: Math.max(1, deadline - Date.now()) })
        }
      }
      return value.bind(target)
    },
  })
}

/**
 * `page` with every locator it builds revealing the side-panel tab that holds its element before it is used, so a
 * check does not name the tab for each card. Locators of elements outside the side panel are not affected.
 */
export function revealingSidePanel(page) {
  return new Proxy(page, {
    get(target, property) {
      const value = Reflect.get(target, property, target)
      if (typeof value !== 'function') return value
      if (PAGE_DERIVING.has(property)) return (...args) => wrapLocator(target, value.apply(target, args), [[property, args]])
      return value.bind(target)
    },
  })
}
