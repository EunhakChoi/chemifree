import { useEffect, useState, useSyncExternalStore } from 'react'

import { SceneLayoutRunner, type SceneLayoutState } from '@/editor/scene-layout'
import { documentClient } from '@/lib/document-client'
import type { DocumentView } from '@/lib/document-contract'

// The page's document client, which the editor also uses: the layout is keyed on the editor's service
// generation, so both must observe the same restarts.
const render = (documentId: string) => documentClient.renderScene(documentId)

/**
 * The `render.scene` layout of the drawing on screen, asked for as `SceneLayoutRunner` decides.
 * Detaching (unmount) retires a request in flight; attaching again asks again.
 */
export function useSceneLayout(document: DocumentView, generation: number): SceneLayoutState {
  const [runner] = useState(() => new SceneLayoutRunner({ document, generation, render }))
  // Declared first, so the update of a render finds the runner attached.
  useEffect(() => {
    runner.attach()
    return () => runner.detach()
  }, [runner])
  useEffect(() => {
    runner.update({ document, generation, render })
  })
  // The server snapshot is the same: a static render (web-caption-client-check) paints no layout.
  return useSyncExternalStore(runner.subscribe, runner.getState, runner.getState)
}
