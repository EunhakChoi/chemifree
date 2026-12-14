import { useCallback, useEffect, useRef, useState } from 'react'

import { sendWithOneRetry } from '@/hooks/preference-retry'
import { ApiError, DocumentClient, type PreferencesChange, type PreferencesResponse } from '@/lib/document-contract'
import { applyTheme } from '@/lib/theme'

export type PreferencesState =
  | { kind: 'loading' }
  | { kind: 'ready'; preferences: PreferencesResponse }
  | { kind: 'error'; message: string }

/**
 * Builds a write from the latest preferences when the queued request runs, with their
 * revision; returning null sends nothing (the change no longer changes anything).
 */
export type PreferencesWrite = (latest: PreferencesResponse) => Promise<PreferencesResponse> | null

const client = new DocumentClient()

function asApiError(error: unknown) {
  return error instanceof ApiError ? error : new ApiError('unexpected', 'The request failed unexpectedly.', 0)
}

/**
 * The service's preferences: the theme the page uses and the settings new documents start
 * from. Writes run one at a time, each built from the latest preferences; a revision conflict
 * (another client or process wrote first) re-reads them and is reported.
 */
export function usePreferences() {
  const [state, setState] = useState<PreferencesState>({ kind: 'loading' })
  const [error, setError] = useState<ApiError | null>(null)
  const [pending, setPending] = useState(0)
  const latest = useRef<PreferencesResponse | null>(null)
  const queue = useRef<Promise<void>>(Promise.resolve())
  const loading = useRef(false)

  const show = useCallback((preferences: PreferencesResponse) => {
    latest.current = preferences
    setState({ kind: 'ready', preferences })
    applyTheme(preferences.ui.theme)
  }, [])

  /** Reads the preferences; a failure after they were shown keeps them and is reported. */
  const load = useCallback(async () => {
    if (loading.current) return
    loading.current = true
    if (latest.current === null) setState({ kind: 'loading' })
    try {
      show(await client.preferences())
    } catch (failure) {
      if (latest.current === null) setState({ kind: 'error', message: asApiError(failure).message })
      else setError(asApiError(failure))
    } finally {
      loading.current = false
    }
  }, [show])

  useEffect(() => {
    let mounted = true
    client.preferences().then(
      (preferences) => mounted && show(preferences),
      (failure: unknown) => mounted && setState({ kind: 'error', message: asApiError(failure).message }),
    )
    return () => {
      mounted = false
    }
  }, [show])

  /** Queues `make`; resolves with the error the write reported, or null when it succeeded or sent nothing. */
  const write = useCallback(
    (make: PreferencesWrite) => {
      setPending((count) => count + 1)
      const next: Promise<ApiError | null> = queue.current
        .then(async () => {
          const current = latest.current
          const request = current && make(current)
          if (!request) return null
          try {
            show(await request)
            setError(null)
            return null
          } catch (failure) {
            const reported = asApiError(failure)
            setError(reported)
            if (reported.code === 'revision_conflict') await load()
            return reported
          }
        })
        .catch((failure: unknown) => {
          const reported = asApiError(failure)
          setError(reported)
          return reported
        })
        .finally(() => setPending((count) => count - 1))
      queue.current = next.then(() => undefined)
      return next
    },
    [load, show],
  )

  return {
    state,
    error,
    busy: pending > 0,
    retry: load,
    dismissError: useCallback(() => setError(null), []),
    /**
     * Replaces the preferences with what `change` makes of the latest ones (null: nothing).
     * Resolves with nothing; a failure shows in `error`.
     */
    set: useCallback(
      (change: (latest: PreferencesResponse) => PreferencesChange | null) =>
        write((current) => {
          const next = change(current)
          return next && client.setPreferences(current.revision, next)
        }).then(() => undefined),
      [write],
    ),
    /** Like `set`, but a revision conflict re-reads the preferences and sends once more (the header's controls). */
    setWithRetry: useCallback(
      (change: (latest: PreferencesResponse) => PreferencesChange | null) =>
        write((current) =>
          sendWithOneRetry(
            current,
            (fresh) => {
              const next = change(fresh)
              return next && client.setPreferences(fresh.revision, next)
            },
            () => client.preferences(),
          ),
        ),
      [write],
    ),
    reset: useCallback(() => write((current) => client.resetPreferences(current.revision)), [write]),
    /** New documents start from every setting of `documentId` as the service holds it. */
    fromDocument: useCallback(
      (documentId: string, documentReady: Promise<void>) => write(async (current) => {
        await documentReady
        return client.preferencesFromDocument(current.revision, documentId)
      }),
      [write],
    ),
  }
}

export type PreferencesEditor = ReturnType<typeof usePreferences>
