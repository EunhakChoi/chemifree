import type { Command } from '@/lib/document-contract'

/** In-place edits built on a captured view: a restarted service never replays them, they lapse instead. */
export const RESTART_REFUSED_OPS: ReadonlySet<Command['op']> = new Set<Command['op']>([
  'contract_fragment', 'set_fragment_display_text', 'set_fragment_display_runs', 'expand_fragment', 'update_image_geometry', 'set_image_crop',
  'update_spline_points', 'update_polygon_vertices', 'update_graphic_points', 'set_graphic_line_width', 'set_graphic_arrow', 'set_graphic_style',
  'update_symbol', 'update_orbital', 'update_geometry', 'set_atom_coordinates_3d', 'update_measurement',
])
