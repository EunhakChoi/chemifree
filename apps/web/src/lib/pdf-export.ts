// The bytes and page sizes of the web PDF document export (P40 S4b). Pure: no React.

import { formatLength } from '@/editor/settings'
import type { DisplayUnit } from '@/lib/document-contract'
import { base64Blob } from '@/lib/export-formats'

/** The PDF bytes of canonical base64 `content` as an application/pdf Blob, for the download. */
export function pdfBlob(content: string): Blob {
  return base64Blob(content, 'application/pdf')
}

/**
 * One page of a prepared PDF as the Export card shows it: `Page N: W × H` in the display unit. N counts from 1, as the
 * Page setup card counts its pages, so PDF page N is the card's Page N.
 */
export function pdfPageText(page: { index: number; width_pt: number; height_pt: number }, unit: DisplayUnit): string {
  return `Page ${page.index + 1}: ${formatLength(page.width_pt, unit)} × ${formatLength(page.height_pt, unit)}`
}
