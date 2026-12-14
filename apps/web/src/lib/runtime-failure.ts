import { translate, type UiLanguage } from '@/lib/i18n/translate'

/**
 * Why a runtime read failed. The page words `timeout` and `unreachable` from its catalogue. `other` keeps the
 * error's own message (English), since the page cannot classify that failure any further.
 */
export type RuntimeFailure =
  | { kind: 'timeout' }
  | { kind: 'unreachable' }
  | { kind: 'other'; message: string }

/**
 * Classifies the error a runtime read rejected with: a timeout, a connection the service never answered
 * (fetch reports that as a TypeError), or any other error, which keeps its message. A value that is not an
 * Error counts as unreachable.
 */
export function runtimeFailureOf(error: unknown): RuntimeFailure {
  if (error instanceof Error && error.name === 'TimeoutError') return { kind: 'timeout' }
  if (error instanceof Error && !(error instanceof TypeError)) return { kind: 'other', message: error.message }
  return { kind: 'unreachable' }
}

/** The sentence the runtime card shows for a failure in `language`. An `other` failure shows its message as it is. */
export function runtimeFailureSentence(failure: RuntimeFailure, language: UiLanguage): string {
  switch (failure.kind) {
    case 'timeout':
      return translate(language, 'runtime.error.timeout')
    case 'unreachable':
      return translate(language, 'runtime.error.unreachable')
    case 'other':
      return failure.message
    default: {
      const unhandled: never = failure
      return unhandled
    }
  }
}
