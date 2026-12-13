import { useId } from 'react'
import { AddActionGroup } from '@/components/add-action-group'
import { MEASUREMENT_ADD_ACTIONS, MEASUREMENT_ADD_DESCRIPTION, measurementAddCommands, measurementAddPress, measurementAddReason } from '@/editor/measurement-creation'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { DocumentView } from '@/lib/document-contract'
import type { MeasurementKind } from '@/lib/document-contract/model'

/**
 * The Measurement card: one button per measurement kind, each sending one add_measurement built from the selection in its
 * order (CONTRACT.md "Measurements (P37 S3a)"). A disabled button gives its reason as a title and in the list below the
 * buttons, because disabled buttons receive no pointer events. The card draws nothing; the canvas shows the new object when
 * the edit lands, and the new measurement is not selected.
 */
export function MeasurementAddCard({ document, editor, selected, activePlacement }: { document: DocumentView; editor: DocumentEditor; selected: readonly string[]; activePlacement: string | null }) {
  const id = useId()
  const locked = editor.busy
  const actions = MEASUREMENT_ADD_ACTIONS.map((action) => ({ ...action, reason: measurementAddReason(document, selected, activePlacement, action.kind) }))
  // The press is planned from the document shown now. editor.apply re-plans it from the latest document and sends nothing
  // when the revision or the basis has changed.
  const add = (kind: MeasurementKind) => {
    if (locked) return
    const press = measurementAddPress(document, selected, activePlacement, kind)
    if (press) void editor.apply((latest) => measurementAddCommands(latest, press))
  }
  return (
    <section aria-labelledby={`${id}-heading`} className="flex flex-col gap-2 rounded-md border p-2">
      <h4 id={`${id}-heading`} className="text-sm font-medium">Measurement</h4>
      <p className="text-xs text-muted-foreground">{MEASUREMENT_ADD_DESCRIPTION}</p>
      <AddActionGroup label="measurement" actions={actions} locked={locked} onAdd={add} />
    </section>
  )
}
