import { createContext, useCallback, useContext } from 'react'
import type { MessageKey } from '@/lib/i18n/en'
import { translate, type MessageValues, type UiLanguage } from '@/lib/i18n/translate'

/** The page's resolved language; the provider is `<I18nContext value={language}>`. English without a provider (component harnesses). */
export const I18nContext = createContext<UiLanguage>('en')
export type Translate = (key: MessageKey, values?: MessageValues) => string
export function useUiLanguage(): UiLanguage {
  return useContext(I18nContext)
}
/** The translator for the page's language; its identity changes only when that language does. */
export function useT(): Translate {
  const language = useUiLanguage()
  return useCallback<Translate>((key, values) => translate(language, key, values), [language])
}
