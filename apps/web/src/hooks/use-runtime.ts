import { useEffect, useState } from 'react'

import { readRuntime, type RuntimeSnapshot } from '@/lib/contract'
import { runtimeFailureOf, type RuntimeFailure } from '@/lib/runtime-failure'

export type RuntimeState =
  | { kind: 'loading' }
  | { kind: 'ready'; snapshot: RuntimeSnapshot }
  | { kind: 'error'; failure: RuntimeFailure }

export function useRuntime() {
  const [state, setState] = useState<RuntimeState>({ kind: 'loading' })
  const [attempt, setAttempt] = useState(0)

  useEffect(() => {
    const controller = new AbortController()
    void readRuntime(controller.signal)
      .then((snapshot) => {
        if (!controller.signal.aborted) setState({ kind: 'ready', snapshot })
      })
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setState({ kind: 'error', failure: runtimeFailureOf(error) })
      })
    return () => controller.abort()
  }, [attempt])

  function refresh() {
    setState({ kind: 'loading' })
    setAttempt((previous) => previous + 1)
  }

  return { state, refresh }
}
