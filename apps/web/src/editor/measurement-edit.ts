import { parseGraphicCoordinate } from '@/editor/graphic-points'
import { guardedObjectEdit } from '@/editor/object-edit'
import { isCaptionColor, type Command, type DocumentView, type SceneObject } from '@/lib/document-contract'
import { LABEL_OFFSET_LIMIT, type LabelOffset } from '@/lib/document-contract/model'

/** A measurement scene object as the snapshot holds it (CONTRACT.md "Measurements (P37 S3a)"). */
export type MeasurementObject = Extract<SceneObject, { kind: 'measurement' }>

export const LABEL_OFFSET_DESCRIPTION = 'In pt from the default label position, from -1000 to 1000.'
export const LABEL_OFFSET_MESSAGE = 'Enter an offset from -1000 to 1000 pt.'

/** A finite offset component with |value| at most LABEL_OFFSET_LIMIT. */
export function labelOffsetValid(value: number): boolean {
  return Number.isFinite(value) && Math.abs(value) <= LABEL_OFFSET_LIMIT
}

/** A decimal or scientific offset in range; blank, non-numeric and out-of-range text is null, never 0. */
export function parseLabelOffset(text: string): number | null {
  const value = parseGraphicCoordinate(text)
  return value !== null && labelOffsetValid(value) ? value : null
}

/** One Apply of the measurement form, captured at the press. */
export interface MeasurementEdit {
  documentId: string
  revision: number
  /** The measurement as it was at the press. */
  object: MeasurementObject
  labelOffset: LabelOffset
  color: string | null
}

/**
 * One update_measurement naming only the keys that change (CONTRACT.md "Measurements (P37 S3a)"), or null when nothing
 * changes or the offset or colour is invalid. The label offset is sent whole, never null; a null colour clears the stored one.
 */
export function measurementUpdateCommand(object: MeasurementObject, labelOffset: LabelOffset, color: string | null): Command | null {
  if (color !== null && !isCaptionColor(color)) return null
  if (!labelOffsetValid(labelOffset.dx) || !labelOffsetValid(labelOffset.dy)) return null
  const command: Extract<Command, { op: 'update_measurement' }> = { op: 'update_measurement', object: object.id }
  let changed = false
  if (labelOffset.dx !== object.label_offset.dx || labelOffset.dy !== object.label_offset.dy) {
    command.label_offset = { dx: labelOffset.dx, dy: labelOffset.dy }
    changed = true
  }
  if (color !== object.color) {
    command.color = color
    changed = true
  }
  return changed ? command : null
}

/**
 * The single update_measurement a press sends. Another document or revision, or an object that changed or vanished since the
 * press, sends nothing.
 */
export function measurementEditCommands(latest: DocumentView, edit: MeasurementEdit): Command[] | null {
  return guardedObjectEdit(latest, edit, 'measurement', () => measurementUpdateCommand(edit.object, edit.labelOffset, edit.color))
}
