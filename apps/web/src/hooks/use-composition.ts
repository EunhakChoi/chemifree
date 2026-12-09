import { useState } from 'react'

/** Whether an input method is composing in any of the inputs that spread `handlers`. */
export function useComposition() {
  const [composing, setComposing] = useState(false)
  return {
    composing,
    handlers: {
      onCompositionStart: () => setComposing(true),
      onCompositionEnd: () => setComposing(false),
    },
  }
}
