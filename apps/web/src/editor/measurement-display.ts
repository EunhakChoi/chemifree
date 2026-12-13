// Display helpers for measurements (P37 S3c): a value with its unit, the text of one space, and the rule that decides whether
// a document.geometry_inspect reply may be shown for a measurement. The service evaluates measurements; these helpers only
// format the values and states it returned.
import { geometryStateLabel, inspectionRowText, inspectionView, type GeometryInspectionOutcome, type InspectionView } from '@/editor/geometry-display'
import type { DocumentView } from '@/lib/document-contract'
import type { MeasurementInspectionItem, MeasurementSpace, MeasurementUnit } from '@/lib/document-contract/geometry-inspection'

/**
 * A measurement value with its unit: distances to 2 decimals and " Å", angles and dihedrals to 1 decimal and "°". Negative
 * zero is written unsigned; other negative values keep the ASCII minus sign. Units and precision follow docs/CONTRACT.md,
 * Measurement drawing.
 */
export function formatMeasurementValue(value: number, unit: MeasurementUnit): string {
  switch (unit) {
    case 'angstrom': {
      const text = value.toFixed(2)
      return `${text === '-0.00' ? '0.00' : text} Å`
    }
    case 'degree': {
      const text = value.toFixed(1)
      return `${text === '-0.0' ? '0.0' : text}°`
    }
    default: {
      const unhandled: never = unit
      throw new Error(`Unhandled measurement unit ${String(unhandled)}`)
    }
  }
}

/**
 * The bare value with its unit in state ok (no "OK:" prefix), otherwise the state label. A value is never shown for another
 * state.
 */
export function measurementSpaceText(space: MeasurementSpace): string {
  if (space.state === 'ok' && space.value !== null) return formatMeasurementValue(space.value, space.unit)
  return geometryStateLabel(space.state)
}

export type MeasurementInspectionView = InspectionView<MeasurementInspectionItem>

/**
 * The inspection to show for one measurement, by the rules of inspectionView. The reply lists measurements in
 * `measurements`, not in `objects`, so the item is read from there.
 */
export function measurementInspectionView(
  document: DocumentView,
  objectId: string,
  generation: number,
  outcome: GeometryInspectionOutcome | null,
): MeasurementInspectionView {
  return inspectionView(document, objectId, generation, outcome, (inspection) => inspection.measurements)
}

/** The row text of a measurement: the value with its unit, or the state label. */
export function measurementRowText(view: MeasurementInspectionView, space: 'd2' | 'd3'): string {
  return inspectionRowText(view, (item) => measurementSpaceText(item[space]))
}
