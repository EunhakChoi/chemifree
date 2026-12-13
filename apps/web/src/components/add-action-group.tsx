import { Button } from '@/components/ui/button'

/**
 * The add buttons of a scene-object card, with the reason of each unavailable one as its title and in the list below the
 * buttons, because disabled buttons receive no pointer events. `label` names the object ("geometry", "measurement").
 */
export function AddActionGroup<K extends string>({ label, actions, locked, onAdd }: {
  label: string
  actions: ReadonlyArray<{ kind: K; label: string; reason: string | null }>
  locked: boolean
  onAdd: (kind: K) => void
}) {
  return (
    <>
      <div role="group" aria-label={`Add ${label}`} className="flex flex-wrap gap-1">
        {actions.map(({ kind, label: text, reason }) => (
          <Button key={kind} type="button" size="sm" variant="outline" title={reason ?? undefined} disabled={locked || reason !== null} onClick={() => onAdd(kind)}>{text}</Button>
        ))}
      </div>
      {actions.some((action) => action.reason !== null) && (
        <ul aria-label={`Unavailable ${label} actions`} className="flex flex-col gap-0.5 text-xs text-muted-foreground">
          {actions.map(({ kind, label: text, reason }) => reason === null ? null : <li key={kind}>{text}: {reason}</li>)}
        </ul>
      )}
    </>
  )
}
