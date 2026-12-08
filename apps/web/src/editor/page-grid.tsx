import type { ScenePages } from '@/lib/document-contract'

/**
 * The page grid of `render.scene` `pages`, drawn under the chemistry: each cell's rectangle and its dashed printable
 * rectangle, in the destructive color when a unit crosses it. An overlay for the person looking, not part of the
 * drawing: no pointer events, hidden from assistive technology, and widths in screen pixels (`unitsPerPixel`), like
 * the editor's other overlays.
 */
export function PageGridLayer({ pages, unitsPerPixel }: { pages: ScenePages | null; unitsPerPixel: number }) {
  if (pages === null || pages.cells.length === 0) return null
  const dash = `${4 * unitsPerPixel} ${3 * unitsPerPixel}`
  return (
    <g data-editor-overlay="" data-page-grid="" pointerEvents="none" aria-hidden="true" fill="none">
      {pages.cells.map((cell) => (
        <g key={cell.index} data-page-cell={cell.index} data-page-crossing={cell.crossing.length}>
          <rect x={cell.rect.x} y={cell.rect.y} width={cell.rect.width} height={cell.rect.height} className="stroke-border" strokeWidth={unitsPerPixel} />
          <rect data-page-printable={cell.index} x={cell.printableRect.x} y={cell.printableRect.y} width={cell.printableRect.width} height={cell.printableRect.height}
            className={cell.crossing.length > 0 ? 'stroke-destructive' : 'stroke-muted-foreground'} strokeWidth={unitsPerPixel} strokeDasharray={dash} />
        </g>
      ))}
    </g>
  )
}
