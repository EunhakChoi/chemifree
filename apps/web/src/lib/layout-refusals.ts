import type { MessageKey } from '@/lib/i18n/en'
import { translate, type UiLanguage } from '@/lib/i18n/translate'

const REASONS: Readonly<Record<string, MessageKey>> = {
  object_selection: 'layout.refusal.object_selection',
  ring_partly_in_layout_set: 'layout.refusal.ring_partly_in_layout_set',
  fused_ring_in_layout_set: 'layout.refusal.fused_ring_in_layout_set',
  spiro_ring_in_layout_set: 'layout.refusal.spiro_ring_in_layout_set',
  large_ring_in_layout_set: 'layout.refusal.large_ring_in_layout_set',
  ring_core_not_regular: 'layout.refusal.ring_core_not_regular',
  ring_analysis_failed: 'layout.refusal.ring_analysis_failed',
  stereo_in_layout: 'layout.refusal.stereo_in_layout',
  display_in_layout_set: 'layout.refusal.display_in_layout_set',
  multiple_attachments: 'layout.refusal.multiple_attachments',
  coincident_fixed_atoms: 'layout.refusal.coincident_fixed_atoms',
  coordinate_out_of_range: 'layout.refusal.coordinate_out_of_range',
}

/**
 * The sentence the layout panel shows for a `layout_unsupported` reason (CONTRACT.md "Chain and simple
 * ring layout"). Returns null for a reason this table does not know, so the caller shows the service's
 * own message instead. `limit` is the ring-size bound the service named, or null when it named none.
 * `language` picks the catalogue (English by default, so existing two-argument callers keep the English
 * sentences).
 */
export function layoutRefusalSentence(reason: string, limit: number | null, language: UiLanguage = 'en'): string | null {
  const key = Object.hasOwn(REASONS, reason) ? REASONS[reason] : undefined
  return key === undefined ? null : translate(language, key, { limit: limit ?? 12 })
}
