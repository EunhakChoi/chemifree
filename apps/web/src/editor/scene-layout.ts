/**
 * The web editor's scene layout: which `render.scene` answer is painted, when the service is asked
 * for it, and what the canvas keeps showing while a request is pending, has failed, or is held after
 * a gesture. It is a plain class with no React and no timers, so every ordering runs in a node test;
 * the hook (`hooks/use-scene-layout.ts`) only wires it to React.
 */
import type { TwoPointGraphicObject } from '@/editor/graphic-points'
import type { DocumentView, GraphicMark, Position, RenderScene, SceneObjectLayout } from '@/lib/document-contract'

/** A graphic of the layout, as `render.scene` lists it. */
export type GraphicLayout = Extract<SceneObjectLayout, { kind: 'graphic' }>

/** An image of the layout, as `render.scene` lists it. */
export type ImageLayout = Extract<SceneObjectLayout, { kind: 'image' }>

/** The snapshot that a layout or a failure belongs to: the document, its revision and the service process. */
export interface SceneSnapshotKey {
  documentId: string
  revision: number
  generation: number
}

/** The graphics and images of one answered snapshot, by object id. */
export interface LaidOutScene extends SceneSnapshotKey {
  graphics: ReadonlyMap<string, GraphicLayout>
  images: ReadonlyMap<string, ImageLayout>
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

const EMPTY: SceneLayoutState = { layout: null, failure: null }

/**
 * Whether the drawing has a graphic or an image; only then is `render.scene` asked for. The kinds (graphic, image)
 * are the ones the web paints from `render.scene` (docs/CONTRACT.md, the `render.scene` row; docs/ARCHITECTURE.md,
 * "## Rendering"), and they must change with them.
 */
export function wantsSceneLayout(document: DocumentView): boolean {
  return document.scene?.objects?.some((object) => object.kind === 'graphic' || object.kind === 'image') ?? false
}

/** Whether two snapshot keys name the same revision of the same document from the same service process. */
function sameKey(a: SceneSnapshotKey, b: SceneSnapshotKey): boolean {
  return a.documentId === b.documentId && a.revision === b.revision && a.generation === b.generation
}

/** Whether a snapshot entry belongs to the drawing on screen; a missing entry belongs to none. */
function onScreen(entry: SceneSnapshotKey | null, document: DocumentView): entry is SceneSnapshotKey {
  return entry !== null && entry.documentId === document.id
}

/** The graphics and images of an answer, by object id. The other objects stay in the TypeScript geometry. */
function layoutOf(key: SceneSnapshotKey, scene: RenderScene): LaidOutScene {
  const graphics = new Map<string, GraphicLayout>()
  const images = new Map<string, ImageLayout>()
  for (const object of scene.objects) {
    if (object.kind === 'graphic') graphics.set(object.id, object)
    else if (object.kind === 'image') images.set(object.id, object)
  }
  return { ...key, graphics, images }
}

/**
 * Asks the service for the layout of the drawing on screen: one request at a time, and one request per
 * snapshot. A reply is painted only when it lays out the snapshot on screen when it arrives. A request
 * that was retired (the document switched, the runner detached, no graphic or image is left) reports nothing.
 */
export class SceneLayoutRunner {
  private state: SceneLayoutState = EMPTY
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
      // Without a graphic or an image nothing is asked, and the layout of a deleted last graphic is cleared.
      this.retire()
      this.asked = null
      this.set(EMPTY)
      return
    }
    if (this.inFlight !== null && this.inFlight.documentId !== document.id) this.retire()
    // A document switch drops the layout and the failure of the document that was on screen before.
    if ([this.state.layout, this.state.failure].some((entry) => entry !== null && !onScreen(entry, document))) {
      this.set(EMPTY)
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

/** The status text of a failed layout, saying whether the last layout of the same document is shown. */
export function sceneLayoutFailureText(failure: { message: string; layoutShown: boolean }): string {
  const outcome = failure.layoutShown ? 'Their last layout is shown.' : 'They are not shown.'
  return `Graphics and images could not be laid out (${failure.message}). ${outcome}`
}

/** A graphic moved by `delta`, as a new layout: the answered layout is not changed. */
export function translatedGraphicLayout(graphic: GraphicLayout, delta: Position): GraphicLayout {
  return { kind: 'graphic', id: graphic.id, width: graphic.width, marks: graphic.marks.map((mark) => translatedMark(mark, delta)) }
}

/** An image moved by `delta`, as a new layout: the answered layout is not changed. */
export function translatedImageLayout(image: ImageLayout, delta: Position): ImageLayout {
  return { kind: 'image', id: image.id, x: image.x + delta.x, y: image.y + delta.y, width: image.width, height: image.height }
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
