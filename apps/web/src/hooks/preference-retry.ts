import { ApiError, type PreferencesResponse } from '@/lib/document-contract'

/**
 * Sends `send(latest)`. On a revision conflict it re-reads the preferences with `reload` and sends once
 * more from them, giving the fresh preferences when nothing is left to change; another failure, or a
 * second conflict, is thrown. Null when the first call sends nothing.
 */
export function sendWithOneRetry(
  latest: PreferencesResponse,
  send: (current: PreferencesResponse) => Promise<PreferencesResponse> | null,
  reload: () => Promise<PreferencesResponse>,
): Promise<PreferencesResponse> | null {
  const first = send(latest)
  if (!first) return null
  return first.catch(async (failure: unknown) => {
    if (!(failure instanceof ApiError) || failure.code !== 'revision_conflict') throw failure
    const fresh = await reload()
    return (await send(fresh)) ?? fresh
  })
}
