// The settings and bytes of the web PNG picture export (P39 S2). Pure: no React; its one runtime import is the pure export-formats module.

import type { PngBackground } from '@/lib/document-contract'
import { base64Blob } from '@/lib/export-formats'

/** The dpi a new PNG flow starts with, the service's default. */
export const DEFAULT_PNG_DPI = 96
export const MIN_PNG_DPI = 72
export const MAX_PNG_DPI = 600

/** The background choices, the default first. */
export const PNG_BACKGROUNDS: ReadonlyArray<{ id: PngBackground; label: string }> = [
  { id: 'transparent', label: 'Transparent' },
  { id: 'white', label: 'White' },
]

/**
 * The dpi of the form text, or null. Only a plain decimal (digits with an optional fraction, surrounding
 * spaces ignored) from 72 to 600 is a dpi; a sign, an exponent, hex and blank text are not.
 */
export function parsePngDpi(text: string): number | null {
  const trimmed = text.trim()
  if (!/^\d+(\.\d+)?$/.test(trimmed)) return null
  const value = Number(trimmed)
  return Number.isFinite(value) && value >= MIN_PNG_DPI && value <= MAX_PNG_DPI ? value : null
}

/** The form value as a background, or null for anything else (never sent). */
export function parsePngBackground(value: string): PngBackground | null {
  return PNG_BACKGROUNDS.find((background) => background.id === value)?.id ?? null
}

/** The PNG bytes of canonical base64 `content` as an image/png Blob, for the download and the clipboard. */
export function pngBlob(content: string): Blob {
  return base64Blob(content, 'image/png')
}
