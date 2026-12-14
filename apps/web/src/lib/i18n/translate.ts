// Pure helpers: no React and no window, so Node checks can import this module.
import type { Language } from '@/lib/document-contract'
import { en, type MessageKey } from '@/lib/i18n/en'
import { ko } from '@/lib/i18n/ko'

/** A language the interface is shown in. */
export type UiLanguage = 'en' | 'ko'
export const UI_LANGUAGES: readonly UiLanguage[] = ['en', 'ko']
/** Each language's name in that language, for the language choice. */
export const LANGUAGE_NAMES: Record<UiLanguage, string> = { en: 'English', ko: '한국어' }
export type MessageValues = Readonly<Record<string, string | number>>

const CATALOGUES: Record<UiLanguage, Record<MessageKey, string>> = { en, ko }
const PLACEHOLDER = /\{(\w+)\}/g

/** The language a preference shows: `system` is Korean only when the browser's first language is Korean. */
export function resolveLanguage(preference: Language, browserLanguages: readonly string[]): UiLanguage {
  if (preference !== 'system') return preference
  const first: string | undefined = browserLanguages[0]
  return first !== undefined && first.split('-')[0].toLowerCase() === 'ko' ? 'ko' : 'en'
}

/** The placeholder names of `template`, sorted and without repeats. */
export function placeholders(template: string): string[] {
  return [...new Set(Array.from(template.matchAll(PLACEHOLDER), (match) => match[1]))].sort()
}

/** The text of `key` in `language`, with each `{name}` replaced by `values[name]`; a name without a value stays as written. */
export function translate(language: UiLanguage, key: MessageKey, values?: MessageValues): string {
  const template = CATALOGUES[language][key]
  if (!values) return template
  return template.replace(PLACEHOLDER, (match, name: string) => (Object.hasOwn(values, name) ? String(values[name]) : match))
}
