import type { Command, DocumentView } from '@/lib/document-contract'

/**
 * The commands of one form press on a scene object, or null. Another document or revision, or an object that changed,
 * vanished or is of another kind since the press, sends nothing; otherwise `build` makes the single command, and none sends nothing.
 */
export function guardedObjectEdit(
  latest: DocumentView,
  edit: { documentId: string; revision: number; object: { id: string } },
  kind: 'geometry' | 'measurement',
  build: () => Command | null,
): Command[] | null {
  if (latest.id !== edit.documentId || latest.revision !== edit.revision) return null
  const current = latest.scene?.objects?.find((object) => object.id === edit.object.id)
  if (current?.kind !== kind || JSON.stringify(current) !== JSON.stringify(edit.object)) return null
  const command = build()
  return command ? [command] : null
}
