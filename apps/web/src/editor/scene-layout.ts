/**
 * The web editor's scene layout: which `render.scene` answer is painted, when the service is asked
 * for it, and what the canvas keeps showing while a request is pending, has failed, or is held after
 * a gesture. It is a plain class with no React and no timers, so every ordering runs in a node test;
 * the hook (`hooks/use-scene-layout.ts`) only wires it to React.
 */
import type { TwoPointGraphicObject } from '@/editor/graphic-points'
import type { DocumentView, GraphicMark, Position, RenderScene, SceneObjectLayout, ScenePages } from '@/lib/document-contract'
import type { GraphicDash } from '@/lib/document-contract/model'
import type { MeasurementMark, SymbolMark } from '@/lib/document-contract/render-scene'

/** A graphic of the layout, as `render.scene` lists it. */
export type GraphicLayout = Extract<SceneObjectLayout, { kind: 'graphic' }>

/** An image of the layout, as `render.scene` lists it. */
export type ImageLayout = Extract<SceneObjectLayout, { kind: 'image' }>

/** A symbol of the layout, as `render.scene` lists it. */
export type SymbolLayout = Extract<SceneObjectLayout, { kind: 'symbol' }>

/** An orbital of the layout, as `render.scene` lists it. */
export type OrbitalLayout = Extract<SceneObjectLayout, { kind: 'orbital' }>

/** A geometry object of the layout, as `render.scene` lists it. */
export type GeometryLayout = Extract<SceneObjectLayout, { kind: 'geometry' }>

/** A measurement of the layout, as `render.scene` lists it. */
export type MeasurementLayout = Extract<SceneObjectLayout, { kind: 'measurement' }>

/** The snapshot that a layout or a failure belongs to: the document, its revision and the service process. */
export interface SceneSnapshotKey {
  documentId: string
  revision: number
  generation: number
}

/** The graphics, images, symbols, orbitals, geometry objects and measurements of one answered snapshot, by object id, and its page grid. */
export interface LaidOutScene extends SceneSnapshotKey {
  graphics: ReadonlyMap<string, GraphicLayout>
  images: ReadonlyMap<string, ImageLayout>
  symbols: ReadonlyMap<string, SymbolLayout>
  orbitals: ReadonlyMap<string, OrbitalLayout>
  geometries: ReadonlyMap<string, GeometryLayout>
  measurements: ReadonlyMap<string, MeasurementLayout>
  /** The page grid of the answer, or null without a page setup. */
  pages: ScenePages | null
}

/** The last request that failed, for the snapshot it asked about. */
export interface SceneLayoutFailure extends SceneSnapshotKey {
  message: string
}

/** The last answered layout and the last failure; either may be absent. */
export interface SceneLayoutState {
  layout: LaidOutScene | null
  failure: SceneLayoutFailure | null
}

/** What the runner is told on every render. */
export interface SceneLayoutSource {
  /** The drawing on screen. */
  document: DocumentView
  /** Changes when the service process does: a reply from another process is not used. */
  generation: number
  /**
   * Asks the service for the layout of the document; the reply names the snapshot it lays out. It must be
   * answered by the client whose restarts move `generation`: the reply check below compares generations only.
   */
  render: (documentId: string) => Promise<RenderScene>
}

/** The answer of one request: the layout the service sent, or the reason it sent none. */
type SceneReply = { kind: 'ok'; scene: RenderScene } | { kind: 'failed'; message: string }

/** The state with no layout and no failure. */
export const EMPTY_SCENE_LAYOUT: SceneLayoutState = { layout: null, failure: null }

/** The parts of a drawing that `render.scene` lays out: its graphics, images, symbols, orbitals, geometry objects and measurements, and its page grid. */
export interface LayoutParts {
  graphics: boolean
  pages: boolean
}

/**
 * The parts of the drawing that `render.scene` is asked for: a graphic, an image, a symbol, an orbital, a geometry object or a measurement,
 * and a page setup (the page grid is drawn from `pages`). The kinds (graphic, image, symbol, orbital, geometry, measurement) are the ones
 * the web paints from `render.scene` (docs/CONTRACT.md, the `render.scene` row; docs/ARCHITECTURE.md, "## Rendering"), and they must change with them.
 */
export function layoutPartsOf(document: DocumentView): LayoutParts {
  return {
    graphics: document.scene?.objects?.some((object) => object.kind === 'graphic' || object.kind === 'image' || object.kind === 'symbol' || object.kind === 'orbital' || object.kind === 'geometry' || object.kind === 'measurement') ?? false,
    pages: document.page_setup !== undefined && document.page_setup !== null,
  }
}

/** Whether `render.scene` is asked for the drawing: it has a graphic, an image, a symbol, an orbital, a geometry object, a measurement or a page setup (see `layoutPartsOf`). */
export function wantsSceneLayout(document: DocumentView): boolean {
  const parts = layoutPartsOf(document)
  return parts.graphics || parts.pages
}

/** Whether two snapshot keys name the same revision of the same document from the same service process. */
function sameKey(a: SceneSnapshotKey, b: SceneSnapshotKey): boolean {
  return a.documentId === b.documentId && a.revision === b.revision && a.generation === b.generation
}

/** Whether a snapshot entry belongs to the drawing on screen; a missing entry belongs to none. */
function onScreen(entry: SceneSnapshotKey | null, document: DocumentView): entry is SceneSnapshotKey {
  return entry !== null && entry.documentId === document.id
}

/** The graphics, images, symbols, orbitals, geometry objects and measurements of an answer, by object id. The other objects stay in the TypeScript geometry. */
function layoutOf(key: SceneSnapshotKey, scene: RenderScene): LaidOutScene {
  const graphics = new Map<string, GraphicLayout>()
  const images = new Map<string, ImageLayout>()
  const symbols = new Map<string, SymbolLayout>()
  const orbitals = new Map<string, OrbitalLayout>()
  const geometries = new Map<string, GeometryLayout>()
  const measurements = new Map<string, MeasurementLayout>()
  for (const object of scene.objects) {
    if (object.kind === 'graphic') graphics.set(object.id, object)
    else if (object.kind === 'image') images.set(object.id, object)
    else if (object.kind === 'symbol') symbols.set(object.id, object)
    else if (object.kind === 'orbital') orbitals.set(object.id, object)
    else if (object.kind === 'geometry') geometries.set(object.id, object)
    else if (object.kind === 'measurement') measurements.set(object.id, object)
  }
  return { ...key, graphics, images, symbols, orbitals, geometries, measurements, pages: scene.pages }
}

/**
 * Asks the service for the layout of the drawing on screen: one request at a time, and one request per
 * snapshot. A reply is painted only when it lays out the snapshot on screen when it arrives. A request
 * that was retired (the document switched, the runner detached, no graphic, image, symbol, orbital, geometry
 * object, measurement or page setup is left) reports nothing.
 */
export class SceneLayoutRunner {
  private state: SceneLayoutState = EMPTY_SCENE_LAYOUT
  private readonly listeners = new Set<() => void>()
  private source: SceneLayoutSource
  private attached = false
  /** Identifies the request allowed to report; retiring it drops its answer. */
  private run = 0
  private inFlight: SceneSnapshotKey | null = null
  /** The snapshot last asked about, or answered for; the same snapshot is not asked for again. */
  private asked: SceneSnapshotKey | null = null

  constructor(source: SceneLayoutSource) {
    this.source = source
  }

  readonly getState = () => this.state
  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  /** Starts asking for the drawing on screen. Asking starts again after every detach. */
  attach() {
    this.attached = true
    this.pump()
  }

  /** Stops asking and retires a request in flight, so that its answer is dropped. */
  detach() {
    this.attached = false
    this.retire()
    this.asked = null
  }

  /** The source of the render; asks for the snapshot on screen when it is not the one asked for. */
  update(source: SceneLayoutSource) {
    const unchanged = source.document === this.source.document && source.generation === this.source.generation
    this.source = source
    if (unchanged) return
    this.pump()
  }

  private set(next: SceneLayoutState) {
    if (next === this.state) return
    this.state = next
    for (const listener of this.listeners) listener()
  }

  private retire() {
    this.run += 1
    this.inFlight = null
  }

  private pump() {
    if (!this.attached) return
    const { document, generation } = this.source
    if (!wantsSceneLayout(document)) {
      // Without a graphic, an image, a symbol, an orbital, a geometry object, a measurement or a page setup nothing is asked, and the layout of the last one removed is cleared.
      this.retire()
      this.asked = null
      this.set(EMPTY_SCENE_LAYOUT)
      return
    }
    if (this.inFlight !== null && this.inFlight.documentId !== document.id) this.retire()
    // A document switch drops the layout and the failure of the document that was on screen before.
    if ([this.state.layout, this.state.failure].some((entry) => entry !== null && !onScreen(entry, document))) {
      this.set(EMPTY_SCENE_LAYOUT)
    }
    const wanted: SceneSnapshotKey = { documentId: document.id, revision: document.revision, generation }
    if (this.inFlight !== null || (this.asked !== null && sameKey(this.asked, wanted))) return
    this.asked = wanted
    this.inFlight = wanted
    const run = ++this.run
    void this.request(run, wanted)
  }

  /** Asks the service. A failure is an answer too, including a `render` that throws instead of rejecting. */
  private async request(run: number, asked: SceneSnapshotKey): Promise<void> {
    let reply: SceneReply
    try {
      reply = { kind: 'ok', scene: await this.source.render(asked.documentId) }
    } catch (error: unknown) {
      reply = { kind: 'failed', message: error instanceof Error ? error.message : String(error) }
    }
    this.settle(run, asked, reply)
  }

  private settle(run: number, asked: SceneSnapshotKey, reply: SceneReply) {
    if (run !== this.run) return
    this.inFlight = null
    const { document, generation } = this.source
    const current: SceneSnapshotKey = { documentId: document.id, revision: document.revision, generation }
    if (reply.kind === 'ok') {
      const { scene } = reply
      // A reply is painted only for the snapshot on screen now, from the service process that is current.
      if (asked.generation === generation && scene.snapshot.documentId === document.id && scene.snapshot.revision === document.revision) {
        this.asked = current
        this.set({ layout: layoutOf(current, scene), failure: null })
      }
    } else if (sameKey(asked, current)) {
      // The last layout of the same document stays painted under the failure.
      this.set({ layout: this.state.layout, failure: { ...current, message: reply.message } })
    }
    this.pump()
  }
}

/** The layout to paint for the drawing on screen: the last answered layout, when it belongs to the same document. */
export function paintedLayout(state: SceneLayoutState, document: DocumentView): LaidOutScene | null {
  return onScreen(state.layout, document) ? state.layout : null
}

/**
 * The failure to show. It is shown only while it belongs to the snapshot on screen and to the current
 * service process; `layoutShown` says whether the last layout of the same document is still painted.
 */
export function shownFailure(
  state: SceneLayoutState,
  document: DocumentView,
  generation: number,
): { message: string; layoutShown: boolean } | null {
  const failure = state.failure
  if (!onScreen(failure, document) || failure.revision !== document.revision || failure.generation !== generation) {
    return null
  }
  return { message: failure.message, layoutShown: paintedLayout(state, document) !== null }
}

/**
 * The status text of a failed layout: what the layout is for (`parts`, from `layoutPartsOf`), why it failed, and whether
 * the last layout of the same document is still shown.
 */
export function sceneLayoutFailureText(failure: { message: string; layoutShown: boolean }, parts: LayoutParts): string {
  const outcome = failure.layoutShown ? 'Their last layout is shown.' : 'They are not shown.'
  return `${layoutSubject(parts)} could not be laid out (${failure.message}). ${outcome}`
}

/** The subject of a failure sentence. A failure exists only for a drawing that asks render.scene for a layout. */
function layoutSubject({ graphics, pages }: LayoutParts): string {
  if (graphics && pages) return 'Graphics, images and pages'
  return pages ? 'The pages' : 'Graphics and images'
}

/**
 * What the page list of the drawing on screen shows: the pages of its last answered layout or, while there are none,
 * the failure of their request or the wait for the first answer.
 */
export type PageListView = { kind: 'pages'; pages: ScenePages } | { kind: 'status'; text: string }

/** The page list of the drawing on screen (see `PageListView`). A failure is shown only while it belongs to the snapshot on screen. */
export function pageListView(state: SceneLayoutState, document: DocumentView, generation: number): PageListView {
  const pages = paintedLayout(state, document)?.pages ?? null
  if (pages !== null) return { kind: 'pages', pages }
  const failure = shownFailure(state, document, generation)
  return { kind: 'status', text: failure === null ? 'Laying out the pages…' : `The pages could not be laid out (${failure.message}).` }
}

/** A graphic moved by `delta`, as a new layout: the answered layout is not changed. */
export function translatedGraphicLayout(graphic: GraphicLayout, delta: Position): GraphicLayout {
  return {
    kind: 'graphic',
    id: graphic.id,
    width: graphic.width,
    marks: graphic.marks.map((mark) => translatedMark(mark, delta)),
    style: graphic.style,
  }
}

/** An image moved by `delta`, as a new layout: the answered layout is not changed. */
export function translatedImageLayout(image: ImageLayout, delta: Position): ImageLayout {
  return {
    kind: 'image',
    id: image.id,
    x: image.x + delta.x,
    y: image.y + delta.y,
    width: image.width,
    height: image.height,
    orientation: image.orientation,
    crop: image.crop,
  }
}

/** A symbol moved by `delta`, as a new layout: the answered layout is not changed. */
export function translatedSymbolLayout(symbol: SymbolLayout, delta: Position): SymbolLayout {
  return { kind: 'symbol', id: symbol.id, marks: symbol.marks.map((mark) => translatedSymbolMark(mark, delta)), color: symbol.color }
}

/** One symbol mark moved by `delta`. Widths, radii and the colour are not positions, so they are copied unchanged. */
function translatedSymbolMark(mark: SymbolMark, delta: Position): SymbolMark {
  switch (mark.shape) {
    case 'line':
      return { shape: 'line', x1: mark.x1 + delta.x, y1: mark.y1 + delta.y, x2: mark.x2 + delta.x, y2: mark.y2 + delta.y, width: mark.width }
    case 'circle':
      return { shape: 'circle', cx: mark.cx + delta.x, cy: mark.cy + delta.y, r: mark.r, width: mark.width }
    case 'dot':
      return { shape: 'dot', cx: mark.cx + delta.x, cy: mark.cy + delta.y, r: mark.r }
    default: {
      const unhandled: never = mark
      throw new Error(`Unhandled symbol mark: ${JSON.stringify(unhandled)}`)
    }
  }
}

/** The linear part `[a, b, c, d]` of an SVG matrix `matrix(a b c d e f)`. */
type LinearPart = readonly [number, number, number, number]

/**
 * The linear part for each orientation that is not the identity, keyed `${quarter_turns}:${reflected}`: the PNG is
 * mirrored left-right when reflected, then turned clockwise (y down). Mirrors `orientation_matrix` in
 * crates/application/src/svg/writer.rs.
 */
const IMAGE_MATRICES: ReadonlyMap<string, LinearPart> = new Map<string, LinearPart>([
  ['1:false', [0, 1, -1, 0]], ['2:false', [-1, 0, 0, -1]], ['3:false', [0, -1, 1, 0]],
  ['0:true', [-1, 0, 0, 1]], ['1:true', [0, -1, -1, 0]], ['2:true', [1, 0, 0, -1]], ['3:true', [0, 1, 1, 0]],
])

/**
 * Where an image's stored PNG is painted: the rectangle it is drawn in and, unless the orientation is the identity,
 * the SVG `matrix(a b c d e f)` that maps that rectangle onto the displayed box.
 */
export interface ImagePaint {
  x: number
  y: number
  width: number
  height: number
  matrix: readonly [number, number, number, number, number, number] | null
}

/**
 * The identity paints the displayed box as it is. Another orientation paints a rectangle at the origin, width and
 * height swapped for an odd quarter turn, through the matrix whose translation is the box corner that the PNG's
 * origin lands on.
 */
export function imagePaint(image: ImageLayout): ImagePaint {
  const linear = IMAGE_MATRICES.get(`${image.orientation.quarter_turns}:${image.orientation.reflected}`)
  // The identity is the one orientation without an entry in the table.
  if (!linear) return { x: image.x, y: image.y, width: image.width, height: image.height, matrix: null }
  const [a, b, c, d] = linear
  const odd = image.orientation.quarter_turns % 2 === 1
  // Exactly one of a and c is non-zero, so `a + c` is its sign: a positive sign puts the PNG's origin on the
  // left edge of the box, a negative one on the right edge. `b + d` does the same for the top and bottom edges.
  const e = a + c > 0 ? image.x : image.x + image.width
  const f = b + d > 0 ? image.y : image.y + image.height
  return {
    x: 0,
    y: 0,
    width: odd ? image.height : image.width,
    height: odd ? image.width : image.height,
    matrix: [a, b, c, d, e, f],
  }
}

/** How a cropped image's stored PNG fills the rectangle of `imagePaint` (`cropped_image_lines`, crates/application/src/svg/writer.rs): a nested viewport whose `viewBox` is the crop in stored-PNG pixels, holding the whole PNG at its pixel size, so only the crop fills the rectangle. */
export interface ImageCropPaint {
  viewBox: string
  pixelWidth: number
  pixelHeight: number
}

/** The crop paint of `image`, whose stored PNG is `pixelWidth` x `pixelHeight` pixels, or null when the image is not cropped and `imagePaint` alone paints it. */
export function imageCropPaint(image: ImageLayout, pixelWidth: number, pixelHeight: number): ImageCropPaint | null {
  const crop = image.crop
  if (crop === null) return null
  return { viewBox: `${crop.x} ${crop.y} ${crop.width} ${crop.height}`, pixelWidth, pixelHeight }
}

/**
 * The dash of a graphic's stroke as the drawing writes it (`graphic_dash`, crates/application/src/svg/writer.rs):
 * dashed is 3w on and 2w off with butt caps; dotted is a zero-length dash every 2w with round caps (true dots).
 * Each non-zero length is at least 0.5 pt and rounded to the hundredth, and `width` is the layout's effective width w.
 * Solid draws no dash, so it returns null.
 */
export function graphicDashPaint(dash: GraphicDash, width: number): { strokeDasharray: string; strokeLinecap: 'butt' | 'round' } | null {
  // Math.round on the hundredths is the writer's `round2` (js_round in crates/application/src/svg/geometry.rs).
  const length = (multiple: number): number => Math.round(Math.max(multiple * width, 0.5) * 100) / 100
  switch (dash) {
    case 'solid':
      return null
    case 'dashed':
      return { strokeDasharray: `${length(3)} ${length(2)}`, strokeLinecap: 'butt' }
    case 'dotted':
      return { strokeDasharray: `0 ${length(2)}`, strokeLinecap: 'round' }
    default: {
      const unhandled: never = dash
      throw new Error(`Unhandled graphic dash: ${JSON.stringify(unhandled)}`)
    }
  }
}

/** The points of a measurement connector in order: the first mark's start, then every mark's end. No mark gives no point. */
export function measurementConnectorPoints(marks: readonly MeasurementMark[]): Position[] {
  if (marks.length === 0) return []
  return [{ x: marks[0].x1, y: marks[0].y1 }, ...marks.map((mark) => ({ x: mark.x2, y: mark.y2 }))]
}

/** One mark moved by `delta`. Every point is copied, so the mark that was given is not changed. */
function translatedMark(mark: GraphicMark, delta: Position): GraphicMark {
  const move = (point: Position): Position => ({ x: point.x + delta.x, y: point.y + delta.y })
  // `map` keeps the length of a tuple, which is what the casts on the head and cubic points rely on.
  switch (mark.shape) {
    case 'line':
      return { shape: 'line', x1: mark.x1 + delta.x, y1: mark.y1 + delta.y, x2: mark.x2 + delta.x, y2: mark.y2 + delta.y }
    case 'head':
      return { shape: 'head', points: mark.points.map(move) as [Position, Position, Position] }
    case 'open_head':
      return { shape: 'open_head', points: mark.points.map(move) as [Position, Position, Position] }
    case 'rect':
      return { shape: 'rect', x: mark.x + delta.x, y: mark.y + delta.y, width: mark.width, height: mark.height }
    case 'ellipse':
      return { shape: 'ellipse', cx: mark.cx + delta.x, cy: mark.cy + delta.y, rx: mark.rx, ry: mark.ry }
    case 'polygon':
      return { shape: 'polygon', points: mark.points.map(move) }
    case 'cubic':
      return { shape: 'cubic', points: mark.points.map(move) as [Position, Position, Position, Position] }
    default: {
      const unhandled: never = mark
      throw new Error(`Unhandled graphic mark: ${JSON.stringify(unhandled)}`)
    }
  }
}

/**
 * A preview that stays on screen after its gesture was released, until the service answers for the edit
 * that the release made. `revision` is the revision the gesture was made on; the edit is the next one.
 */
export type HeldPreview =
  | { kind: 'move'; documentId: string; revision: number; objects: ReadonlySet<string>; delta: Position }
  | { kind: 'endpoint'; documentId: string; revision: number; graphic: TwoPointGraphicObject; points: [Position, Position] }

/** The highest revision that the state has answered (with a layout or a failure) for the drawing on screen, or null. */
export function settledRevision(state: SceneLayoutState, document: DocumentView): number | null {
  let settled: number | null = null
  for (const entry of [state.layout, state.failure]) {
    if (onScreen(entry, document) && (settled === null || entry.revision > settled)) settled = entry.revision
  }
  return settled
}

/**
 * Whether a held preview still paints. It ends once the service has answered for a revision after the
 * release. Without an edit after the release, it ends as soon as the editor is idle at the release
 * revision, which is the case when the edit was refused or dropped.
 */
export function heldPreviewActive(held: HeldPreview, document: DocumentView, settled: number | null, busy: boolean): boolean {
  if (held.documentId !== document.id) return false
  if (settled !== null && settled > held.revision) return false
  return busy || document.revision !== held.revision
}
