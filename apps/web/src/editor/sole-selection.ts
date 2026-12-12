import type { AtomView, DocumentView } from '@/lib/document-contract'
import type { SceneObject } from '@/lib/document-contract/model'

/** The one selected scene object when the selection is exactly that object and it has `kind`; otherwise null. */
export function soleSelectedObject<K extends SceneObject['kind']>(
  document: DocumentView,
  selection: ReadonlySet<string>,
  kind: K,
): Extract<SceneObject, { kind: K }> | null {
  if (selection.size !== 1) return null
  const only = document.scene?.objects?.find((object) => selection.has(object.id))
  return only !== undefined && only.kind === kind ? only as Extract<SceneObject, { kind: K }> : null
}

/** The one selected atom when the selection is exactly that atom and nothing else; otherwise null (the Inspector's single-atom rule). */
export function soleSelectedAtom(document: DocumentView, selected: readonly string[]): AtomView | null {
  if (selected.length !== 1) return null
  return document.atoms.find((atom) => atom.id === selected[0]) ?? null
}
