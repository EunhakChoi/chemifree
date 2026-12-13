import type { StereoMark, StereoView } from '@/lib/stereo-contract'

/**
 * A bond's kind. `aromatic`, `dative` (from `begin`, the donor), `query`, and `unknown` were
 * added within v1. Recording is separate from bounded aromaticity inspection; no query matches.
 */
export type BondOrder = 'single' | 'double' | 'triple' | 'aromatic' | 'dative' | 'query' | 'unknown'
/** The kinds a query bond may list. */
export type QueryBondOrder = 'single' | 'double' | 'triple' | 'aromatic'

export interface Position {
  x: number
  y: number
}

/** Stored 3D coordinates of one placed atom, in angstrom (CONTRACT.md "Stored 3D coordinates (P37 S1a)"). */
export interface Coordinates3d {
  x: number
  y: number
  z: number
}

/** The largest magnitude of a stored 3D coordinate, in angstrom; the bound is inclusive ("Values are finite with |value| <= 10000"). */
export const COORDINATES_3D_LIMIT = 10_000

/** What a query atom stands for. `chem.substructure` matches it. */
export type QueryAtom =
  | { kind: 'any' | 'any_heavy' | 'heteroatom' | 'halogen' }
  | { kind: 'list'; elements: string[]; negated: boolean }

/** What a query bond stands for. `chem.substructure` matches it. */
export type BondQuery = { kind: 'any' } | { kind: 'list'; orders: QueryBondOrder[] }

/**
 * An atom's recorded hydrogen state. `inferred` stores no count; the separate valence
 * inspector can derive a count for supported states without changing this record.
 */
export type Hydrogens = { mode: 'inferred' } | { mode: 'unknown' } | { mode: 'specified'; count: number }

export type Radical = 'none' | 'singlet' | 'doublet' | 'triplet' | 'unknown'

/** The most hydrogens an atom can be stated to carry, and the attachment points it may have. */
export const MAX_STATED_HYDROGENS = 16
export const ATTACHMENT_POINTS = [1, 2, 3, 4] as const

export interface AtomView {
  id: string
  /**
   * The element symbol, or for a query atom its label (`*`, `A`, `Q`, `X`, `[N,O]`, `![N,O]`),
   * which is not a symbol: `kind` says which.
   */
  element: string
  charge: number
  isotope: number | null
  /** The atom's position in the first scene instance. */
  position: Position
  /** Stored 3D coordinates of the first placement, in angstrom; absent when none (P37 S1a: "xyz appears on atoms[] (first placement) ... only when present"). */
  xyz?: Coordinates3d
  /**
   * Recorded states, added within v1. A reply from before them leaves them out; the client
   * fills in the defaults (an element, inferred hydrogens, no radical, no attachment points).
   */
  kind: 'element' | 'query'
  query: QueryAtom | null
  hydrogens: Hydrogens
  radical: Radical
  /** Ascending, 1–4. */
  attachment_points: number[]
}

/** One atom's position in a scene instance. */
export interface InstancePosition {
  atom: string
  x: number
  y: number
  /** Stored 3D coordinates, in angstrom; absent when none. */
  xyz?: Coordinates3d
}

/** A molecule scene instance: the molecule drawn on a page, one position per atom. */
export interface InstanceView {
  id: string
  page: string
  molecule: string
  positions: InstancePosition[]
}

export type CaptionAlignment = 'left' | 'center' | 'right'

export interface CaptionRun { shadow?: boolean; outline?: boolean; underline?: boolean; color?: string | null; size_pt?: number | null; font?: LabelFont | null; text: string; script: 'baseline' | 'subscript' | 'superscript'; weight: 'normal' | 'bold'; style: 'normal' | 'italic' }

export type GraphicShape = 'line' | 'rectangle' | 'arrow' | 'ellipse'
export type SceneGraphicShape = GraphicShape | 'polygon' | 'spline'

export function isGraphicShape(value: unknown): value is GraphicShape {
  return value === 'line' || value === 'arrow' || value === 'rectangle' || value === 'ellipse'
}

export function isSceneGraphicShape(value: unknown): value is SceneGraphicShape {
  return isGraphicShape(value) || value === 'polygon' || value === 'spline'
}
export const MIN_POLYGON_VERTICES = 3
export const MAX_POLYGON_VERTICES = 64

/** Wire cardinality is shape-specific; multi-point graphics are never truncated into two-point graphics. */
export function graphicPointCountValid(shape: SceneGraphicShape, count: number): boolean {
  return shape === 'polygon' ? Number.isInteger(count) && count >= MIN_POLYGON_VERTICES && count <= MAX_POLYGON_VERTICES : count === (shape === 'spline' ? 4 : 2)
}

/** How an image's stored PNG is drawn in its displayed box (`origin`, `size_pt`): first mirrored left-right when `reflected`, then turned `quarter_turns` x 90 degrees clockwise about the box centre. */
export interface ImageOrientation {
  quarter_turns: 0 | 1 | 2 | 3
  reflected: boolean
}

/** Whether `value` is an `ImageOrientation`. Unknown extra fields are ignored. */
export function isImageOrientation(value: unknown): value is ImageOrientation {
  if (typeof value !== 'object' || value === null || !('quarter_turns' in value) || !('reflected' in value)) return false
  const turns = value.quarter_turns
  return (turns === 0 || turns === 1 || turns === 2 || turns === 3) && typeof value.reflected === 'boolean'
}

/** The part of an image's stored PNG drawn in its box (P36 S5a), in the PNG's pixels before orientation (x right, y down). The whole PNG is null. */
export interface ImageCrop {
  x: number
  y: number
  width: number
  height: number
}

function isWholeFrom(value: unknown, least: number): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= least
}

/** Whether `value` is an `ImageCrop`: whole-number x and y from 0, width and height from 1. Unknown extra fields are ignored. The one crop validator of the snapshot and `render.scene` readers. */
export function isImageCrop(value: unknown): value is ImageCrop {
  if (typeof value !== 'object' || value === null || !('x' in value) || !('y' in value) || !('width' in value) || !('height' in value)) return false
  return isWholeFrom(value.x, 0) && isWholeFrom(value.y, 0) && isWholeFrom(value.width, 1) && isWholeFrom(value.height, 1)
}

/** Whether `crop` lies inside a `pixelWidth` x `pixelHeight` PNG and is not the whole PNG, which is stored as null. */
export function imageCropFits(crop: ImageCrop, pixelWidth: number, pixelHeight: number): boolean {
  return crop.x + crop.width <= pixelWidth && crop.y + crop.height <= pixelHeight &&
    !(crop.x === 0 && crop.y === 0 && crop.width === pixelWidth && crop.height === pixelHeight)
}

/** One end's arrow head (CONTRACT.md set_graphic_arrow). Appearance only. */
export type ArrowHead = 'none' | 'full' | 'half_left' | 'half_right' | 'open'
export type ArrowVariant = 'single' | 'equilibrium' | 'retrosynthetic' | 'resonance'
export interface ArrowStyle { start: ArrowHead; end: ArrowHead; variant: ArrowVariant }
export const ARROW_HEADS: readonly ArrowHead[] = ['none', 'full', 'half_left', 'half_right', 'open']
export const ARROW_VARIANTS: readonly ArrowVariant[] = ['single', 'equilibrium', 'retrosynthetic', 'resonance']
/** A graphic's stroke dash (CONTRACT.md set_graphic_style). Appearance only. */
export type GraphicDash = 'solid' | 'dashed' | 'dotted'
/** A graphic's whole style: null colour follows the theme foreground; fill only on a rectangle, ellipse or polygon. */
export interface GraphicStyle { color: string | null; dash: GraphicDash; fill: string | null }
export const GRAPHIC_DASHES: readonly GraphicDash[] = ['solid', 'dashed', 'dotted']
/** A scientific symbol's glyph (CONTRACT.md add_symbol). Appearance only; no chemical meaning. */
export type SymbolKind = 'plus' | 'minus' | 'circled_plus' | 'circled_minus' | 'radical' | 'lone_pair' | 'dagger'
export const SYMBOL_KINDS: readonly SymbolKind[] = ['plus', 'minus', 'circled_plus', 'circled_minus', 'radical', 'lone_pair', 'dagger']

/** Whether `value` names a symbol kind. */
export function isSymbolKind(value: unknown): value is SymbolKind {
  return SYMBOL_KINDS.some((kind) => kind === value)
}

/** A scientific orbital's shape (CONTRACT.md add_orbital). Appearance only; no chemical meaning. */
export type OrbitalKind = 's' | 'oval' | 'lobe' | 'p' | 'hybrid_plus' | 'hybrid_minus' | 'dz2_plus' | 'dz2_minus' | 'dxy'
export const ORBITAL_KINDS: readonly OrbitalKind[] = ['s', 'oval', 'lobe', 'p', 'hybrid_plus', 'hybrid_minus', 'dz2_plus', 'dz2_minus', 'dxy']

/** Whether `value` names an orbital kind. */
export function isOrbitalKind(value: unknown): value is OrbitalKind {
  return ORBITAL_KINDS.some((kind) => kind === value)
}

/** An orbital's fill (CONTRACT.md add_orbital): unfilled, solid in the stroke colour, or a 30% tint of it. */
export type OrbitalFill = 'open' | 'filled' | 'shaded'
export const ORBITAL_FILLS: readonly OrbitalFill[] = ['open', 'filled', 'shaded']

/** Whether `value` names an orbital fill. */
export function isOrbitalFill(value: unknown): value is OrbitalFill {
  return ORBITAL_FILLS.some((fill) => fill === value)
}

/** The kinds that may be shaded (CONTRACT.md add_orbital). */
export const SHADED_ORBITAL_KINDS: readonly OrbitalKind[] = ['s', 'oval', 'lobe', 'p']

/** An orbital's size, the lobe length in pt, inclusive at both ends (CONTRACT.md add_orbital). */
export const ORBITAL_SIZE_RANGE: readonly [number, number] = [4, 200]

/** A geometry object's kind (P37 S2a1). Drawn since S2a2. */
export type GeometryKind = 'centroid' | 'point_at_distance' | 'point_at_fraction' | 'line' | 'plane' | 'normal'
export const GEOMETRY_KINDS: readonly GeometryKind[] = ['centroid', 'point_at_distance', 'point_at_fraction', 'line', 'plane', 'normal']
/** One ordered basis entry: an atom placement or a geometry object. */
export type GeometryBasis = { instance: string; atom: string } | { object: string }
/** A measurement's kind (P37 S3a). Not drawn until S3b. */
export type MeasurementKind = 'distance' | 'angle' | 'dihedral'
export const MEASUREMENT_KINDS: readonly MeasurementKind[] = ['distance', 'angle', 'dihedral']
/** A measurement label's offset in pt (CONTRACT add_measurement): each value finite with |value| <= LABEL_OFFSET_LIMIT. */
export interface LabelOffset { dx: number; dy: number }
export const LABEL_OFFSET_LIMIT = 1000

export type SceneObject =
  | { kind: 'instance'; id: string; parent: string | null; molecule: string }
  | { kind: 'group'; id: string; parent: string | null; children: string[] }
  | { kind: 'image'; id: string; parent: string | null; mime_type: 'image/png'; data_base64: string; origin: Position; size_pt: Position; orientation: ImageOrientation; crop: ImageCrop | null; pixel_width: number; pixel_height: number }
  | { kind: 'caption'; id: string; parent: string | null; anchor: Position; alignment: CaptionAlignment; runs: CaptionRun[] }
  | { kind: 'graphic'; id: string; parent: string | null; shape: GraphicShape; points: [Position, Position]; line_width_pt?: number | null; arrow?: ArrowStyle | null; style?: GraphicStyle | null }
  | { kind: 'graphic'; id: string; parent: string | null; shape: 'spline'; points: [Position, Position, Position, Position]; line_width_pt?: number | null; arrow?: ArrowStyle | null; style?: GraphicStyle | null }
  | { kind: 'graphic'; id: string; parent: string | null; shape: 'polygon'; points: Position[]; line_width_pt?: number | null; arrow?: null; style?: GraphicStyle | null }
  | { kind: 'symbol'; id: string; parent: string | null; symbol: SymbolKind; position: Position; angle_deg: number; color: string | null }
  | { kind: 'orbital'; id: string; parent: string | null; orbital: OrbitalKind; position: Position; size: number; angle_deg: number; fill: OrbitalFill; color: string | null }
  | { kind: 'geometry'; id: string; parent: string | null; geometry: GeometryKind; basis: GeometryBasis[]; value: number | null; color: string | null }
  | { kind: 'measurement'; id: string; parent: string | null; measurement: MeasurementKind; basis: GeometryBasis[]; label_offset: LabelOffset; color: string | null }

export interface ReferenceTarget {
  kind: 'object' | 'atom' | 'bond'
  id: string
}

export interface SceneReference {
  source: string
  target: ReferenceTarget
}

export interface SelectionView {
  objects: string[]
  atoms: string[]
  bonds: string[]
}

export interface SelectionSnapshots {
  before?: SelectionView
  after?: SelectionView
}

export interface SceneView {
  pages: { id: string }[]
  /** In order; the first one's positions are `atoms[].position`. */
  instances: InstanceView[]
  /** Both fields are absent when the service predates scene objects. */
  roots?: string[]
  objects?: SceneObject[]
  references?: SceneReference[]
}

export interface BondView {
  id: string
  begin: string
  end: string
  order: BondOrder
  /** With order `query`, what it stands for; null otherwise. Filled in as null for older replies. */
  query: BondQuery | null
  /**
   * How the bond is drawn; null for a plain bond, and filled in as null for older replies. A
   * drawing fact only: it states no configuration.
   */
  mark: StereoMark | null
}

/** The generic font family atom labels are drawn in. */
export type LabelFont = 'sans-serif' | 'serif' | 'monospace'
/** Chemical label weight, independent of caption run weights. */
export type LabelWeight = 'normal' | 'bold'
export type LabelStyle = 'normal' | 'italic'
/** `default`: a bonded carbon recording nothing is a bare vertex; `all`: every carbon is labelled. */
export type CarbonLabels = 'default' | 'all'
/** The unit lengths are shown in; lengths are always stored in pt (1 in = 72 pt = 25.4 mm). */
export type DisplayUnit = 'pt' | 'mm' | 'cm' | 'in'

/** A document's style settings, saved and undone with it. Added within v1. */
export interface DocumentSettings {
  bond_length_pt: number
  line_width_pt: number
  label_font: LabelFont
  label_weight: LabelWeight
  label_underline: boolean
  label_outline: boolean
  label_shadow: boolean
  label_style: LabelStyle
  label_size_pt: number
  carbon_labels: CarbonLabels
  display_unit: DisplayUnit
}

/** Settings fields to change; the rest keep their values. */
export type SettingsEdit = Partial<DocumentSettings>

/** The built-in defaults: what a document starts from unless preferences name other values. */
export const DEFAULT_SETTINGS: Readonly<DocumentSettings> = Object.freeze({
  bond_length_pt: 30,
  line_width_pt: 1.2,
  label_font: 'sans-serif',
  label_weight: 'normal',
  label_style: 'normal',
  label_underline: false,
  label_outline: false,
  label_shadow: false,
  label_size_pt: 12,
  carbon_labels: 'default',
  display_unit: 'pt',
})

/** The settings stored as a number, each with the range (in pt) the service accepts. */
export const SETTING_RANGES = Object.freeze({
  bond_length_pt: [5, 200],
  line_width_pt: [0.1, 10],
  label_size_pt: [4, 72],
} as const)
export type NumericSetting = keyof typeof SETTING_RANGES

export const LABEL_STYLES: readonly LabelStyle[] = ['normal', 'italic']
export const LABEL_WEIGHTS: readonly LabelWeight[] = ['normal', 'bold']
export const LABEL_FONTS: readonly LabelFont[] = ['sans-serif', 'serif', 'monospace']
export const CARBON_LABELS: readonly CarbonLabels[] = ['default', 'all']
export const DISPLAY_UNITS: readonly DisplayUnit[] = ['pt', 'mm', 'cm', 'in']

export interface FragmentDisplayRun { text: string; script: 'baseline' | 'subscript' | 'superscript' }

export interface FragmentDisplayView { instance: string; anchor: string; members: string[]; text: string; runs?: FragmentDisplayRun[] }

/** Historical snapshots have plain text; new snapshots preserve every run boundary. */
export function fragmentDisplayRuns(item: FragmentDisplayView): FragmentDisplayRun[] {
  return item.runs ?? [{ text: item.text, script: 'baseline' }]
}

export interface AbbreviationView { instance: string; anchor: string; terminal: string; display_label: string }

/** A document's page setup as the snapshot reports it (CONTRACT.md "Page setup (P40)"), in pt. `orientation` is derived from the size and only reported. */
export interface PageSetupView {
  preset: 'a4' | 'letter' | 'custom'
  size_pt: { width: number; height: number }
  orientation: 'portrait' | 'landscape'
  margins_pt: { top: number; right: number; bottom: number; left: number }
  origin_pt: Position
  columns: number
  rows: number
}

export interface DocumentView {
  /** User-named fragment presentation; the full chemical graph remains retained. */
  fragment_displays?: FragmentDisplayView[]
  /** Et presentation only; atoms, bonds and coordinates remain complete. */
  abbreviations?: AbbreviationView[]
  id: string
  title: string
  revision: number
  /** The chemical graph `molecule` holds: atoms and bonds. */
  atoms: AtomView[]
  bonds: BondView[]
  /**
   * The graph and its scene, added within v1. A service from before them leaves both out; its
   * document is one drawing of the atoms at their positions.
   */
  molecule?: { id: string }
  scene?: SceneView
  selection?: SelectionView
  /** Omitted by services predating document style settings. */
  settings?: DocumentSettings
  /** The page grid over the one canvas; null without one. Omitted by a service from before P40 S1. */
  page_setup?: PageSetupView | null
  /**
   * Stated stereo configurations, added within v1: omitted by an older service, and filled in
   * as empty. No record means "unspecified", not "non-stereogenic".
   */
  stereo?: StereoView
}
