// The formats of the web Export card (P48 S5, PNG in P39 S2, PDF in P40 S4b), in the Import card's order with the
// export-only SVG and PNG pictures and the PDF document last, and the download name of each prepared file. Pure: no React, no app imports.

export type ExportFormat = 'smiles' | 'mol' | 'sdf' | 'cdxml' | 'cdx' | 'svg' | 'png' | 'pdf'

/** The formats written as a file. SMILES is written as text only. */
export type FileExportFormat = Exclude<ExportFormat, 'smiles'>

export const EXPORT_FORMATS: ReadonlyArray<{ id: ExportFormat; label: string }> = [
  { id: 'smiles', label: 'SMILES' },
  { id: 'mol', label: 'MOL' },
  { id: 'sdf', label: 'SDF' },
  { id: 'cdxml', label: 'CDXML' },
  { id: 'cdx', label: 'CDX' },
  { id: 'svg', label: 'SVG picture' },
  { id: 'png', label: 'PNG picture' },
  { id: 'pdf', label: 'PDF document' },
]

/** The form value as a format, or null for '' and anything unknown (never sent). */
export function parseExportFormat(value: string): ExportFormat | null {
  return EXPORT_FORMATS.find((format) => format.id === value)?.id ?? null
}

/** The download name of a prepared file. SMILES has no file: it is written as text. */
export function exportFileName(format: FileExportFormat): string {
  return `chemifree.${format}`
}

/** The bytes of canonical base64 `content` as a Blob of `type`, for a download or the clipboard. */
export function base64Blob(content: string, type: string): Blob {
  return new Blob([Uint8Array.from(atob(content), (character) => character.charCodeAt(0))], { type })
}
