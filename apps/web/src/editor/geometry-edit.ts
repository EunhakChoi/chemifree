import { geometryTakesValue, geometryValueValid, type GeometryObject } from '@/editor/geometry-creation'
import { isCaptionColor, type Command, type DocumentView } from '@/lib/document-contract'

type UpdateGeometryCommand = Extract<Command, { op: 'update_geometry' }>

/** One Apply of the geometry form, captured at the press. */
export interface GeometryEdit {
  documentId: string
  revision: number
  /** The object as it was at the press. */
  object: GeometryObject
  value: number | null
  color: string | null
}

/**
 * One update_geometry naming only the keys that change (CONTRACT.md "Geometry objects (P37 S2a1)"), or null when nothing
 * changes or the value or colour is invalid. The value counts only for point_at kinds; a null colour clears the stored one.
 */
export function geometryUpdateCommand(object: GeometryObject, value: number | null, color: string | null): Command | null {
  if (color !== null && !isCaptionColor(color)) return null
  const kind = object.geometry
  const command: UpdateGeometryCommand = { op: 'update_geometry', object: object.id }
  let changed = false
  if (geometryTakesValue(kind) && value !== object.value) {
    if (value === null || !geometryValueValid(kind, value)) return null
    command.value = value
    changed = true
  }
  if (color !== object.color) {
    command.color = color
    changed = true
  }
  return changed ? command : null
}

/**
 * The single update_geometry a press sends. Another document or revision, or an object that changed or vanished since the
 * press, sends nothing.
 */
export function geometryEditCommands(latest: DocumentView, edit: GeometryEdit): Command[] | null {
  if (latest.id !== edit.documentId || latest.revision !== edit.revision) return null
  const current = latest.scene?.objects?.find((object) => object.id === edit.object.id)
  if (current?.kind !== 'geometry' || JSON.stringify(current) !== JSON.stringify(edit.object)) return null
  const command = geometryUpdateCommand(edit.object, edit.value, edit.color)
  return command ? [command] : null
}
