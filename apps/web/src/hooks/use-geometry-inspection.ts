import { useEffect, useState } from 'react'
import { geometryInspectionView, type GeometryInspectionOutcome, type GeometryInspectionView } from '@/editor/geometry-display'
import type { DocumentView } from '@/lib/document-contract'
import type { GeometryInspection } from '@/lib/document-contract/geometry-inspection'

interface InspectionParams {
  document: DocumentView
  objectId: string
  serviceGeneration: number
  inspect: (documentId: string, objects?: readonly string[]) => Promise<GeometryInspection>
}

/**
 * Asks document.geometry_inspect for one object whenever the drawing, the object or the service process changes, and returns
 * the settled outcome, or null until a reply or failure arrives. Each consumer turns it into its own view
 * (geometryInspectionView or measurementInspectionView), so geometry and measurement objects share one scheduling.
 */
export function useGeometryInspectionOutcome({ document, objectId, serviceGeneration, inspect }: InspectionParams): GeometryInspectionOutcome | null {
  const [outcome, setOutcome] = useState<GeometryInspectionOutcome | null>(null)
  useEffect(() => {
    // The reply or failure is stored only from its callback, never synchronously in the effect body. `current` drops a
    // request that a newer drawing, object or service process has superseded, and one that settles after unmount.
    let current = true
    const { id: documentId, revision } = document
    void inspect(documentId, [objectId]).then(
      (inspection) => {
        if (current) setOutcome({ kind: 'ok', generation: serviceGeneration, objectId, inspection })
      },
      (error: unknown) => {
        if (current) {
          setOutcome({
            kind: 'failed',
            generation: serviceGeneration,
            objectId,
            documentId,
            revision,
            message: error instanceof Error ? error.message : 'The local service could not inspect geometry.',
          })
        }
      },
    )
    return () => {
      current = false
    }
  }, [document, objectId, serviceGeneration, inspect])
  return outcome
}

/** Asks document.geometry_inspect for one geometry object and returns what to show (geometryInspectionView). */
export function useGeometryInspection(params: InspectionParams): GeometryInspectionView {
  const outcome = useGeometryInspectionOutcome(params)
  return geometryInspectionView(params.document, params.objectId, params.serviceGeneration, outcome)
}
