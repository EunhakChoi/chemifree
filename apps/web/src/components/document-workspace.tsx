import { EmbeddedImagePanel } from '@/components/embedded-image-panel'
import { SceneOrderBoundaryButtons } from '@/components/scene-order-boundary-buttons'
import { SelectionRotationForm } from '@/components/selection-rotation-form'
import { GraphicToolControls } from '@/components/graphic-tool-controls'
import { SymbolToolControls } from '@/components/symbol-tool-controls'
import { OrbitalToolControls } from '@/components/orbital-tool-controls'
import { graphicPointsCommands } from '@/editor/graphic-points'
import { DEFAULT_SYMBOL_KIND } from '@/editor/symbol-creation'
import { DEFAULT_ORBITAL_FILL, DEFAULT_ORBITAL_KIND } from '@/editor/orbital-creation'
import { GEOMETRY_KIND_LABELS, geometryAddVisible } from '@/editor/geometry-creation'
import { MEASUREMENT_KIND_LABELS } from '@/editor/measurement-creation'
import { GraphicPointsPanel } from '@/components/graphic-points-panel'
import { SymbolPanel } from '@/components/symbol-form'
import { OrbitalPanel } from '@/components/orbital-form'
import { GeometryAddCard } from '@/components/geometry-add-card'
import { GeometryPanel } from '@/components/geometry-form'
import { MeasurementAddCard } from '@/components/measurement-add-card'
import { OrbitalPlaceCard } from '@/components/orbital-place-card'
import { MeasurementPanel } from '@/components/measurement-form'
import { Coordinates3dPanel, Coordinates3dStatus } from '@/components/coordinates-3d-panel'
import { FragmentDisplayPanel } from '@/components/fragment-display-panel'
import { AbbreviationPanel } from '@/components/abbreviation-panel'
import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import {
  ArchiveRestoreIcon,
  ArrowDownIcon,
  ArrowLeftIcon,
  ArrowRightIcon,
  ArrowUpIcon,
  AtomIcon,
  CirclePlusIcon,
  CopyIcon,
  CopyPlusIcon,
  EraserIcon,
  FilePlus2Icon,
  FolderOpenIcon,
  HexagonIcon,
  HandIcon,
  MinusIcon,
  MousePointer2Icon,
  OrbitIcon,
  PencilIcon,
  PlusIcon,
  Redo2Icon,
  RotateCwIcon,
  SaveIcon,
  SlashIcon,
  SquareIcon,
  Trash2Icon,
  TriangleAlertIcon,
  Undo2Icon,
  XIcon,
} from 'lucide-react'

import { Alert, AlertAction, AlertDescription, AlertTitle } from '@/components/ui/alert'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/components/ui/alert-dialog'
import { Badge } from '@/components/ui/badge'
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty'
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Kbd } from '@/components/ui/kbd'
import { Separator } from '@/components/ui/separator'
import { Skeleton } from '@/components/ui/skeleton'
import { Spinner } from '@/components/ui/spinner'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { Toggle } from '@/components/ui/toggle'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import * as edits from '@/editor/atom-edits'
import { stillApplicable } from '@/editor/commands'
import { queryDescription, queryLabel } from '@/editor/label'
import { deletePlacement, duplicatePlacement, movePlacement } from '@/editor/placement'
import { sceneGeometry, sceneGeometryCommands, type SceneGeometryAction } from '@/editor/scene-geometry'
import { EMPTY_SCENE_LAYOUT, type SceneLayoutState } from '@/editor/scene-layout'
import { groupableSceneObjects } from '@/editor/scene-selection'
import { selectionTransform } from '@/editor/selection-geometry'
import { soleSelectedAtom } from '@/editor/sole-selection'
import { StructureCanvas, type DrawnKind, type DrawnOrder, type Tool } from '@/editor/structure-canvas'
import { MarkGlyph } from '@/editor/stroke-shapes'
import { buildMark, inspectorWhere, setMark } from '@/editor/mark-gestures'
import { DocumentStyleButton, PreferencesButton } from '@/components/style-settings'
import { InterchangeCreationNotice } from '@/components/cdxml-import'
import { ImportCard } from '@/components/import-card'
import { ExportCard, type ExportCardHandle } from '@/components/export-card'
import { PageOperations } from '@/components/page-operations'
import { PageSetupCard } from '@/components/page-setup-card'
import { NativeClipboardPanel } from '@/components/native-clipboard-panel'
import { UserTemplatePanel } from '@/components/user-template-panel'
import { CaptionPanel } from '@/components/caption-panel'
import { SceneClipboardPanel } from '@/components/scene-clipboard-panel'
import { PropertiesPanel } from '@/components/properties-panel'
import { AromaticityPanel } from '@/components/aromaticity-panel'
import { LayoutPanel } from '@/components/layout-panel'
import { StereoPanel } from '@/components/stereo-panel'
import { groupMarks, groupRefusalSentence } from '@/editor/stereo-groups'
import { IdentityPanel } from '@/components/identity-panel'
import { SubstructurePanel } from '@/components/substructure-panel'
import type { AutosaveState } from '@/hooks/use-autosave'
import { useDocumentEditor, type CopiedFrom, type CopyNotice, type DocumentEditor, type StereoStatus } from '@/hooks/use-document-editor'
import type { PreferencesEditor } from '@/hooks/use-preferences'
import { useCipLabels } from '@/hooks/use-cip-labels'
import { useStereoAgreement } from '@/hooks/use-stereo-agreement'
import { useLayoutPreview } from '@/hooks/use-layout-preview'
import { cipMarks } from '@/editor/cip-labels'
import { agreementRings, agreementRows, viewSentence, type AgreementView } from '@/editor/stereo-agreement'
import { stereoCounts, type StereoMark, type StereoNote } from '@/lib/stereo-contract'
import { stopTitle } from '@/lib/compute-stop'
import {
  ATTACHMENT_POINTS,
  ComputeStopped,
  sameInspectionSnapshot,
  type AtomView,
  type BondOrder,
  type BondView,
  type Command,
  type DocumentResponse,
  type DocumentSummary,
  type DocumentView,
  type GraphicShape,
  type SceneGraphicShape,
  type InstanceView,
  type RingSize,
  type RingPattern,
  type ListSort,
  type Position,
  type ReferenceTarget,
  type RecoveryView,
  type Hydrogens,
  type QueryAtom,
  type Radical,
} from '@/lib/document-contract'
import type { OrbitalFill, OrbitalKind, SymbolKind } from '@/lib/document-contract/model'
import { useT, type Translate } from '@/lib/i18n/context'
import type { MessageKey } from '@/lib/i18n/en'

const ELEMENTS = ['C', 'H', 'N', 'O', 'S', 'P', 'F', 'Cl', 'Br', 'I']
const TOOLS: { value: Tool; labelKey: MessageKey; key: string; icon: ReactNode }[] = [
  { value: 'select', labelKey: 'tool.select', key: 'V', icon: <MousePointer2Icon /> },
  { value: 'atom', labelKey: 'tool.atom', key: 'A', icon: <AtomIcon /> },
  { value: 'bond', labelKey: 'tool.bond', key: 'B', icon: <SlashIcon /> },
  { value: 'graphic', labelKey: 'tool.graphic', key: 'G', icon: <SquareIcon /> },
  { value: 'symbol', labelKey: 'tool.symbol', key: 'S', icon: <CirclePlusIcon /> },
  { value: 'orbital', labelKey: 'tool.orbital', key: 'O', icon: <OrbitIcon /> },
  { value: 'ring', labelKey: 'tool.ring', key: 'R', icon: <HexagonIcon /> },
  { value: 'erase', labelKey: 'tool.erase', key: 'E', icon: <EraserIcon /> },
  { value: 'pan', labelKey: 'tool.pan', key: 'H', icon: <HandIcon /> },
]
/** The bond tool records the selected kind without converting other bonds. */
const DRAWN_ORDERS: { value: DrawnOrder; label: string; glyph: string }[] = [
  { value: 'single', label: 'Single bond', glyph: '—' },
  { value: 'double', label: 'Double bond', glyph: '=' },
  { value: 'triple', label: 'Triple bond', glyph: '≡' },
  { value: 'aromatic', label: 'Aromatic bond', glyph: 'ar' },
  { value: 'dative', label: 'Dative bond, from where the drag starts (the donor)', glyph: '→' },
  { value: 'unknown', label: 'Bond of unknown kind', glyph: '~' },
]
/** The toolbar's translated names for the drawn bond kinds; the inspector keeps the English DRAWN_ORDERS labels. */
const DRAWN_ORDER_KEYS: Record<DrawnOrder, MessageKey> = {
  single: 'bondKind.single',
  double: 'bondKind.double',
  triple: 'bondKind.triple',
  aromatic: 'bondKind.aromatic',
  dative: 'bondKind.dative',
  unknown: 'bondKind.unknown',
}
/** The kinds a bond can be given in the inspector: a query bond starts as "any kind". */
const ORDERS: { value: BondOrder; label: string; glyph: string }[] = [
  ...DRAWN_ORDERS,
  { value: 'query', label: 'Query bond', glyph: '?' },
]
/**
 * The stereo marks the bond tool draws, after the bond kinds. The hashed wedge is tapered with
 * a narrow end; the public plain hash bond is untapered and is not drawn here.
 */
const DRAWN_MARKS: { value: 'wedge' | 'hash' | 'wavy'; labelKey: MessageKey; hintKey: MessageKey }[] = [
  { value: 'wedge', labelKey: 'bondKind.wedge', hintKey: 'bondKind.wedgeHint' },
  { value: 'hash', labelKey: 'bondKind.hash', hintKey: 'bondKind.hashHint' },
  { value: 'wavy', labelKey: 'bondKind.wavy', hintKey: 'bondKind.wavyHint' },
]
const QUERY_ATOMS: { value: Exclude<QueryAtom['kind'], 'list'>; label: string }[] = [
  { value: 'any', label: 'Query: any atom' },
  { value: 'any_heavy', label: 'Query: any atom except hydrogen' },
  { value: 'heteroatom', label: 'Query: any atom except carbon and hydrogen' },
  { value: 'halogen', label: 'Query: any halogen' },
]
const HYDROGEN_MODES: { value: Hydrogens['mode']; label: string; text: string }[] = [
  { value: 'inferred', label: 'Hydrogens inferred', text: 'Inferred' },
  { value: 'unknown', label: 'Hydrogens unknown', text: 'Unknown' },
  { value: 'specified', label: 'Hydrogens stated', text: 'Stated' },
]
const RADICALS: { value: Radical; label: string; glyph: string }[] = [
  { value: 'none', label: 'No radical', glyph: '0' },
  { value: 'singlet', label: 'Singlet radical', glyph: ':' },
  { value: 'doublet', label: 'Doublet radical', glyph: '•' },
  { value: 'triplet', label: 'Triplet radical', glyph: '∘∘' },
  { value: 'unknown', label: 'Radical unknown', glyph: '?' },
]
const isMac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform)
const MOD = isMac ? '⌘' : 'Ctrl'

function Hint({ label, keys, children }: { label: string; keys?: string; children: React.ReactElement }) {
  return (
    <Tooltip>
      <TooltipTrigger render={children} />
      <TooltipContent>
        {label}
        {keys && <Kbd>{keys}</Kbd>}
      </TooltipContent>
    </Tooltip>
  )
}

function ValenceInspector({ document, editor }: { document: DocumentView; editor: DocumentEditor }) {
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<{ snapshot: DocumentView; message: string } | null>(null)
  const [result, setResult] = useState<Awaited<ReturnType<DocumentEditor['inspectValence']>> | null>(null)
  const current = result && sameInspectionSnapshot(document, result.snapshot) ? result : null

  async function inspect() {
    const requested = document
    setPending(true)
    setError(null)
    try {
      setResult(await editor.inspectValence(requested.id))
    } catch (cause) {
      setResult(null)
      setError({ snapshot: requested, message: cause instanceof Error ? cause.message : 'Inspection failed.' })
    } finally {
      setPending(false)
    }
  }

  return <aside aria-label="Valence inspection" className="flex min-w-0 flex-col gap-3 rounded-lg border p-3">
    <h3 className="text-sm font-medium">Valence inspection</h3>
    <p className="text-xs text-muted-foreground">Inspect valence and additional hydrogens without changing the drawing.</p>
    <Button size="sm" variant="outline" disabled={pending || editor.busy} onClick={() => void inspect()}>
      {pending ? 'Inspecting…' : 'Inspect valence'}
    </Button>
    {error && sameInspectionSnapshot(document, error.snapshot) && <p role="alert" className="text-xs">{error.message}</p>}
    {result && !current && <p className="text-xs">The inspected drawing differs from this one. Inspect again.</p>}
    {current && <div aria-live="polite" className="flex max-h-64 flex-col gap-2 overflow-auto text-xs">
      <p>Model: {current.model}</p>
      {current.atoms.length === 0 && <p>No atoms to inspect.</p>}
      {current.atoms.map((atom) => <p key={atom.atom_id}>
        {atom.atom_id}: {atom.status}; hydrogens {atom.hydrogens ?? 'unknown'}
        {atom.reason && ` (${atom.reason.replaceAll('_', ' ')})`}
      </p>)}
    </div>}
  </aside>
}

/** Applies a text field's value on Enter or blur when it changed. */
function commitOnEnter(event: KeyboardEvent<HTMLInputElement>) {
  if (event.key === 'Enter') event.currentTarget.blur()
}

export function DocumentWorkspace({ preferences }: { preferences: PreferencesEditor }) {
  const editor = useDocumentEditor()
  const t = useT()
  return (
    <Card className="h-full">
      <CardHeader data-testid="workspace-header">
        <CardTitle><h2>{t('workspace.title')}</h2></CardTitle>
        <CardDescription>
          {editor.current ? t('workspace.descriptionOpen') : t('workspace.descriptionEmpty')}
        </CardDescription>
        <CardAction className="flex items-center gap-2">
          <PreferencesButton preferences={preferences} current={editor.current?.document ?? null} editor={editor} />
          {editor.busy ? <Spinner /> : <Badge variant="outline">{t('workspace.local')}</Badge>}
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-w-0 flex-col gap-4">
        {editor.error && <ErrorNotice editor={editor} />}
        {editor.current && <InterchangeCreationNotice editor={editor} />}
        {editor.current ? <Editor editor={editor} current={editor.current} /> : <DocumentPicker editor={editor} />}
      </CardContent>
      <CardFooter className="gap-2">
        <p className="text-xs leading-relaxed text-muted-foreground">
          Atoms and bonds remain as drawn until edited. Valence and aromaticity use bounded models. Stereo marks are drawn and a mark gesture stores the configuration it shows; the Stereo panel compares each stored configuration with the drawing and updates or removes it on request. The Stereo panel can show the CIP label of a stored configuration (off by default); a label describes the stored configuration, is never stored, and a case the model cannot decide is shown as not supported. Naming remains unimplemented.
        </p>
      </CardFooter>
    </Card>
  )
}

/** Errors that report a state to act on rather than a failure. */
const INFORMATIONAL = new Set([
  'invalid_command',
  'save_unconfirmed',
  'request_in_progress',
  'create_unconfirmed',
  'copy_unconfirmed',
  'recovery_pending',
  'draft_outdated',
  'draft_in_use',
  'draft_not_found',
  'time_limit',
  'cancelled',
])

function ErrorNotice({ editor }: { editor: DocumentEditor }) {
  const error = editor.error!
  const stale = error.code === 'revision_conflict' || error.code === 'service_restarted'
  const title = error instanceof ComputeStopped ? stopTitle(error.stop) : ({
    revision_conflict: 'The document changed',
    service_restarted: 'Local service restarted',
    create_unconfirmed: 'New document not confirmed',
    copy_unconfirmed: 'Copy not confirmed',
    recovery_pending: 'Earlier unsaved work is waiting',
    draft_outdated: 'Saved elsewhere since this draft',
    draft_in_use: 'Draft in use',
    draft_not_found: 'No recovery draft',
    document_not_found: 'Document not found',
    unsaved_changes: 'Unsaved changes',
    save_conflict: 'Saved elsewhere',
    storage_failed: { read_only: 'Storage is read-only', busy: 'Document busy', io: 'Storage failed' }[error.reason ?? 'io'],
    save_unconfirmed: 'Save not confirmed',
    request_in_progress: 'Still in progress',
    draft_not_written: 'Left work not autosaved',
    invalid_command: 'Edit rejected',
    unreachable: 'Local service unavailable',
  }[error.code] ?? 'Request failed')
  return (
    <Alert variant={stale || INFORMATIONAL.has(error.code) ? 'default' : 'destructive'}>
      <TriangleAlertIcon aria-hidden="true" />
      <AlertTitle>{title}</AlertTitle>
      <AlertDescription>
        {groupRefusalSentence(error.code, error.stateReason) ?? error.message}
        {error.stateReason && groupRefusalSentence(error.code, error.stateReason) === null && (
          <span className="block font-mono text-xs" data-testid="state-reason">
            Reason: {error.stateReason}
          </span>
        )}
      </AlertDescription>
      <AlertAction>
        {stale ? (
          <Button size="sm" variant="outline" onClick={() => void editor.reload()}>
            <RotateCwIcon data-icon="inline-start" aria-hidden="true" />Reload
          </Button>
        ) : error.code === 'save_unconfirmed' ? (
          <Button size="sm" variant="outline" onClick={() => void editor.save()}>Check again</Button>
        ) : (
          <Button size="sm" variant="ghost" onClick={editor.dismissError}>Dismiss</Button>
        )}
      </AlertAction>
    </Alert>
  )
}

function DocumentPicker({ editor }: { editor: DocumentEditor }) {
  const { list } = editor
  return (
    <div className="flex flex-col gap-4">
      <Empty className="min-h-56 border">
        <EmptyHeader>
          <EmptyMedia variant="icon"><HexagonIcon aria-hidden="true" /></EmptyMedia>
          <EmptyTitle>No document open</EmptyTitle>
          <EmptyDescription>Draw atoms and bonds, undo and redo, and save to a local file.</EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button onClick={() => void editor.create()} disabled={editor.busy || editor.interchangeCreation !== null}>
            <FilePlus2Icon data-icon="inline-start" aria-hidden="true" />New document
          </Button>
        </EmptyContent>
      </Empty>
      <ImportCard document={null} editor={editor} />
      <section aria-labelledby="saved-documents" className="flex flex-col gap-3">
        <div className="flex items-center justify-between gap-2">
          <h3 id="saved-documents" className="text-sm font-medium">Saved documents</h3>
          <Button size="sm" variant="ghost" onClick={editor.refreshList} disabled={list.kind === 'loading'}>
            <RotateCwIcon data-icon="inline-start" aria-hidden="true" />Refresh
          </Button>
        </div>
        <ListControls editor={editor} />
        {list.kind === 'loading' && <Skeleton className="h-10 w-full" />}
        {list.kind === 'error' && <p className="text-sm text-muted-foreground">{list.message}</p>}
        {list.kind === 'ready' && list.list.documents.length === 0 && (
          <p className="text-sm text-muted-foreground">
            {editor.listQuery.query.trim() ? 'No saved document matches this search.' : 'Nothing saved yet.'}
          </p>
        )}
        {list.kind === 'ready' && list.list.documents.length > 0 && (
          <ul className="flex flex-col divide-y rounded-lg border">
            {list.list.documents.map((item) => (
              <li key={item.id} data-document-id={item.id} className="flex flex-wrap items-center justify-between gap-3 p-3">
                <div className="flex min-w-0 flex-col gap-0.5">
                  <span className="truncate text-sm font-medium">{item.title}</span>
                  <span className="text-xs text-muted-foreground">
                    {item.atom_count} atoms · {item.bond_count} bonds · revision {item.revision}
                  </span>
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  {item.unsaved_changes && <Badge variant="secondary">Unsaved</Badge>}
                  {item.recovery && <Badge variant="outline">{RECOVERY_BADGES[item.recovery.state]}</Badge>}
                  <Button size="sm" variant="outline" onClick={() => void editor.open(item.id)} disabled={editor.busy}>
                    <FolderOpenIcon data-icon="inline-start" aria-hidden="true" />Open
                  </Button>
                  <RenameButton editor={editor} item={item} />
                  <DeleteButton editor={editor} item={item} />
                </div>
              </li>
            ))}
          </ul>
        )}
        {list.kind === 'ready' && list.list.unreadable.length > 0 && (
          <Alert variant="destructive">
            <TriangleAlertIcon aria-hidden="true" />
            <AlertTitle>Unreadable files</AlertTitle>
            <AlertDescription>
              {list.list.unreadable.map((item) => `${item.id}: ${item.message}`).join(' · ')}
            </AlertDescription>
          </Alert>
        )}
        {list.kind === 'ready' && list.list.truncated === true && (
          <Alert data-testid="documents-truncated">
            <TriangleAlertIcon aria-hidden="true" />
            <AlertTitle>List is incomplete</AlertTitle>
            <AlertDescription>
              Only the first 1,000 stored documents are listed. The rest were not read, so a search cannot find them.
            </AlertDescription>
          </Alert>
        )}
      </section>
      <TrashSection editor={editor} />
    </div>
  )
}

/** How long typing pauses before the list is searched. */
const SEARCH_PAUSE_MS = 250

const SORTS: Array<{ value: ListSort; label: string }> = [
  { value: 'title', label: 'Title' },
  { value: 'recent', label: 'Recent' },
]

function ListControls({ editor }: { editor: DocumentEditor }) {
  const { listQuery, queryList } = editor
  const [text, setText] = useState(listQuery.query)
  // Searches once typing pauses, not on every keystroke.
  useEffect(() => {
    if (text === listQuery.query) return
    const timer = setTimeout(() => queryList({ ...listQuery, query: text }), SEARCH_PAUSE_MS)
    return () => clearTimeout(timer)
  }, [text, listQuery, queryList])
  return (
    <div className="flex flex-wrap items-end gap-3">
      <Field className="min-w-0 flex-1">
        <FieldLabel htmlFor="document-search">Search titles</FieldLabel>
        <Input
          id="document-search"
          type="search"
          value={text}
          maxLength={MAX_TITLE_CHARS}
          onChange={(event) => setText(event.currentTarget.value)}
        />
      </Field>
      <ToggleGroup
        aria-label="Sort documents"
        variant="outline"
        size="sm"
        value={[listQuery.sort]}
        onValueChange={(values) => {
          const sort = SORTS.find((item) => item.value === values[0])?.value
          if (sort) queryList({ ...listQuery, sort })
        }}
      >
        {SORTS.map((item) => (
          <ToggleGroupItem key={item.value} value={item.value}>{item.label}</ToggleGroupItem>
        ))}
      </ToggleGroup>
    </div>
  )
}

function RenameButton({ editor, item }: { editor: DocumentEditor; item: DocumentSummary }) {
  const [open, setOpen] = useState(false)
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <Hint label="Rename">
        <DialogTrigger render={<Button size="icon-sm" variant="ghost" aria-label={`Rename ${item.title}`} disabled={editor.busy} />}>
          <PencilIcon aria-hidden="true" />
        </DialogTrigger>
      </Hint>
      <DialogContent>
        <form
          className="contents"
          onSubmit={(event) => {
            event.preventDefault()
            const title = new FormData(event.currentTarget).get('title')?.toString().trim()
            setOpen(false)
            if (title && title !== item.title) void editor.rename(item.id, item.revision, title)
          }}
        >
          <DialogHeader>
            <DialogTitle>Rename document</DialogTitle>
            <DialogDescription>
              The new title is saved at once. A document with unsaved changes is renamed in the editor instead.
            </DialogDescription>
          </DialogHeader>
          <Field>
            <FieldLabel htmlFor={`rename-${item.id}`}>Title</FieldLabel>
            <Input id={`rename-${item.id}`} name="title" defaultValue={item.title} maxLength={MAX_TITLE_CHARS} autoFocus />
          </Field>
          <DialogFooter>
            <DialogClose render={<Button type="button" variant="outline" />}>Cancel</DialogClose>
            <Button type="submit">Rename</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

function DeleteButton({ editor, item }: { editor: DocumentEditor; item: DocumentSummary }) {
  // Controlled so confirming closes the dialog at once and a refusal shows behind it.
  const [confirming, setConfirming] = useState(false)
  return (
    <AlertDialog open={confirming} onOpenChange={setConfirming}>
      <Hint label="Move to trash">
        <AlertDialogTrigger render={<Button size="icon-sm" variant="ghost" aria-label={`Move ${item.title} to trash`} disabled={editor.busy} />}>
          <Trash2Icon aria-hidden="true" />
        </AlertDialogTrigger>
      </Hint>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Move “{item.title}” to the trash?</AlertDialogTitle>
          <AlertDialogDescription>
            Revision {item.revision} leaves Saved documents and can be restored from the trash. A document with unsaved
            changes or a recovery draft is not moved: save, discard, or recover that work first.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Keep it</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() => {
              setConfirming(false)
              void editor.remove(item.id, item.revision)
            }}
          >
            Move to trash
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

function TrashSection({ editor }: { editor: DocumentEditor }) {
  const { trash } = editor
  return (
    <section aria-labelledby="trash" className="flex flex-col gap-3">
      <h3 id="trash" className="text-sm font-medium">Trash</h3>
      {trash.kind === 'loading' && <Skeleton className="h-10 w-full" />}
      {trash.kind === 'error' && <p className="text-sm text-muted-foreground">{trash.message}</p>}
      {trash.kind === 'ready' && trash.trash.documents.length === 0 && (
        <p className="text-sm text-muted-foreground">The trash is empty.</p>
      )}
      {trash.kind === 'ready' && trash.trash.documents.length > 0 && (
        <ul className="flex flex-col divide-y rounded-lg border">
          {trash.trash.documents.map((item) => (
            <li key={item.id} data-trashed-id={item.id} className="flex flex-wrap items-center justify-between gap-3 p-3">
              <div className="flex min-w-0 flex-col gap-0.5">
                <span className="truncate text-sm font-medium">{item.title}</span>
                <span className="text-xs text-muted-foreground">
                  {item.atom_count} atoms · {item.bond_count} bonds · revision {item.revision}
                  {item.deleted_at_ms !== null && ` · deleted ${new Date(item.deleted_at_ms).toLocaleString()}`}
                </span>
              </div>
              <Button size="sm" variant="outline" onClick={() => void editor.restore(item.id)} disabled={editor.busy}>
                <ArchiveRestoreIcon data-icon="inline-start" aria-hidden="true" />Restore
              </Button>
            </li>
          ))}
        </ul>
      )}
      {trash.kind === 'ready' && trash.trash.unreadable.length > 0 && (
        <Alert variant="destructive">
          <TriangleAlertIcon aria-hidden="true" />
          <AlertTitle>Unreadable files in the trash</AlertTitle>
          <AlertDescription>
            {trash.trash.unreadable.map((item) => `${item.id}: ${item.message}`).join(' · ')}
          </AlertDescription>
        </Alert>
      )}
      {trash.kind === 'ready' && trash.trash.truncated === true && (
        <Alert data-testid="trash-truncated">
          <TriangleAlertIcon aria-hidden="true" />
          <AlertTitle>List is incomplete</AlertTitle>
          <AlertDescription>
            Only the first 1,000 trashed documents are listed. The rest were not read.
          </AlertDescription>
        </Alert>
      )}
    </section>
  )
}

function Editor({ editor, current }: { editor: DocumentEditor; current: DocumentResponse }) {
  const { document, session } = current
  const t = useT()
  const [tool, setTool] = useState<Tool>('bond')
  const [element, setElement] = useState('C')
  const [bondKind, setBondKind] = useState<DrawnKind>('single')
  const [graphicShape, setGraphicShape] = useState<SceneGraphicShape | null>(null)
  const [symbolKind, setSymbolKind] = useState<SymbolKind>(DEFAULT_SYMBOL_KIND)
  const [orbitalKind, setOrbitalKind] = useState<OrbitalKind>(DEFAULT_ORBITAL_KIND)
  const [orbitalFill, setOrbitalFill] = useState<OrbitalFill>(DEFAULT_ORBITAL_FILL)
  const [ringSize, setRingSize] = useState<RingSize>(6)
  const [ringPattern, setRingPattern] = useState<RingPattern>('single')
  const [ringMode, setRingMode] = useState<'independent' | 'attach'>('independent')
  const [dragging, setDragging] = useState(false)
  const [ringRecoveryError, setRingRecoveryError] = useState<string | null>(null)
  const firstPlacement = document.scene?.instances[0]?.id ?? null
  const [movementContext, setMovementContext] = useState(() => ({ document: document.id, instance: firstPlacement }))
  // Reset only placement context when another document is shown; tool/view policies keep their existing lifecycle.
  if (movementContext.document !== document.id) setMovementContext({ document: document.id, instance: firstPlacement })
  const requestedPlacement = movementContext.document === document.id ? movementContext.instance : firstPlacement
  const activePlacement = document.scene?.instances.some((instance) => instance.id === requestedPlacement) ? requestedPlacement : null
  const layoutController = useLayoutPreview({ document, editor, activePlacement })

  const [automatic, setAutomatic] = useState(true)
  // Label switches mirror the public ShowAtomStereo / ShowBondStereo settings: off by default and, like the
  // automatic check, not persisted. While both are off the page sends no chem.cip request.
  const [atomLabels, setAtomLabels] = useState(false)
  const [bondLabels, setBondLabels] = useState(false)
  // The Group labels switch is the same kind of client policy: off by default, not persisted, never part of the document.
  const [groupLabels, setGroupLabels] = useState(false)
  // The scene layout state the canvas reports for this drawing (its painted layout and failure); the page list reads it.
  const [sceneLayout, setSceneLayout] = useState<SceneLayoutState>(EMPTY_SCENE_LAYOUT)
  // Print (PDF) in the Page setup card runs the PDF document format of this drawing's Export card.
  const exportCard = useRef<ExportCardHandle>(null)
  const { view: agreement, checkNow } = useStereoAgreement({
    document,
    serviceGeneration: editor.serviceGeneration,
    dragging,
    automatic,
    inspect: editor.inspectStereo,
  })
  const { view: cip, checkNow: checkCipNow } = useCipLabels({
    document,
    serviceGeneration: editor.serviceGeneration,
    dragging,
    atomLabels,
    bondLabels,
    inspect: editor.inspectCip,
  })
  // Labels are drawn only for a reply about exactly this drawing; a stale one draws none.
  const labels = useMemo(() => cipMarks(cip, atomLabels, bondLabels), [cip, atomLabels, bondLabels])
  const groupMarkList = useMemo(() => (groupLabels ? groupMarks(document) : []), [groupLabels, document])
  // Rings are drawn only for a comparison of exactly this drawing; a stale one draws none.
  const rings = useMemo(() => (agreement.kind === 'ready' ? agreementRings(agreementRows(agreement.inspection)) : []), [agreement])
  const { selection, setSelection } = editor
  const exists = new Set([
    ...document.atoms.map((atom) => atom.id),
    ...document.bonds.map((bond) => bond.id),
    ...(document.scene?.objects?.map((object) => object.id) ?? []),
  ])
  const selected = new Set([...selection].filter((id) => exists.has(id)))
  const selectedIds = [...selected]

  function deleteSelection() {
    // Keep the IDs from this press while building against the document reached by the queue.
    const pressed = editor.selectionAtPress()
    void editor.apply((latest) => {
      const atoms = latest.atoms.filter((atom) => pressed.has(atom.id)).map((atom) => atom.id)
      const removed = new Set(atoms)
      const bonds = latest.bonds
        .filter((bond) => pressed.has(bond.id) && !removed.has(bond.begin) && !removed.has(bond.end))
        .map((bond) => bond.id)
      const objects = latest.scene?.objects?.filter((object) => pressed.has(object.id)).map((object) => object.id) ?? []
      const commands: Command[] = [
        // Removing selected owners first also removes their references to selected targets.
        ...(objects.length ? [{ op: 'delete_objects' as const, objects, mode: 'subtree' as const }] : []),
        ...(atoms.length ? [{ op: 'delete_atoms' as const, atoms }] : []),
        ...(bonds.length ? [{ op: 'delete_bonds' as const, bonds }] : []),
      ]
      return commands.length ? commands : null
    })
  }

  useEffect(() => {
    function onKeyDown(event: globalThis.KeyboardEvent) {
      const target = event.target as HTMLElement | null
      if (target?.closest('input, textarea, select, [role="combobox"], [role="listbox"], [role="option"], [contenteditable="true"]')) return
      // While a dialog is open the editor is inert, even before focus has moved into it.
      if (window.document.querySelector('[role="dialog"], [role="alertdialog"]')) return
      const mod = event.metaKey || event.ctrlKey
      const key = event.key.toLowerCase()
      if (mod && key === 'z') {
        event.preventDefault()
        if (event.shiftKey) {
          if (session.redo_depth > 0) void editor.redo()
        } else if (session.undo_depth > 0) void editor.undo()
      } else if (mod && key === 'y') {
        event.preventDefault()
        if (session.redo_depth > 0) void editor.redo()
      } else if (mod && key === 's') {
        event.preventDefault()
        void editor.save()
      } else if (!mod && !event.altKey) {
        const shortcut = TOOLS.find((item) => item.key.toLowerCase() === key)
        if (shortcut) setTool(shortcut.value)
        else if (key === 'escape') setSelection(new Set())
        else if ((key === 'delete' || key === 'backspace') && editor.selectionAtPress().size > 0) {
          event.preventDefault()
          deleteSelection()
        }
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  })

  const pattern = t(ringPattern === 'kekule' ? 'ring.patternKekule' : 'ring.patternSingle')

  return (
    <div className="flex min-w-0 flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Input
          key={`${document.id}:${document.title}`}
          aria-label={t('document.title')}
          defaultValue={document.title}
          maxLength={200}
          className="w-full max-w-64 font-medium"
          onKeyDown={commitOnEnter}
          onBlur={(event) => {
            const title = event.currentTarget.value.trim()
            if (title && title !== document.title) void editor.apply([{ op: 'rename', title }])
            else event.currentTarget.value = document.title
          }}
        />
        <Badge variant="outline" aria-label={t('document.revision', { revision: document.revision })}>r{document.revision}</Badge>
        <Badge variant={session.unsaved_changes ? 'secondary' : 'outline'} data-testid="save-state">
          {session.unsaved_changes ? t('document.unsaved') : t('document.saved')}
        </Badge>
        <div className="ml-auto flex items-center gap-1">
          <Hint label={t('document.undo')} keys={`${MOD}+Z`}>
            <Button size="icon" variant="ghost" aria-label={t('document.undo')} onClick={() => void editor.undo()} disabled={session.undo_depth === 0}>
              <Undo2Icon aria-hidden="true" />
            </Button>
          </Hint>
          <Hint label={t('document.redo')} keys={`${MOD}+Shift+Z`}>
            <Button size="icon" variant="ghost" aria-label={t('document.redo')} onClick={() => void editor.redo()} disabled={session.redo_depth === 0}>
              <Redo2Icon aria-hidden="true" />
            </Button>
          </Hint>
          <Hint label={t('document.save')} keys={`${MOD}+S`}>
            <Button size="sm" variant={session.unsaved_changes ? 'default' : 'outline'} onClick={() => void editor.save()}>
              <SaveIcon data-icon="inline-start" aria-hidden="true" />{t('document.save')}
            </Button>
          </Hint>
          <SaveAsButton editor={editor} document={document} unsaved={session.unsaved_changes} />
          <CloseButton editor={editor} unsaved={session.unsaved_changes} />
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
        <span data-testid="file-state">
          {session.unsaved_changes ? t('document.fileLastSaved', { revision: session.saved_revision }) : t('document.fileSaved', { revision: document.revision })}
        </span>
        <DraftStatus state={editor.autosave.state} onRetry={editor.autosave.retryNow} />
      </div>
      {current.recovery && <RecoveryNotice editor={editor} recovery={current.recovery} unsaved={session.unsaved_changes} />}
      {editor.copyNotice && <CopyNoticeBanner editor={editor} notice={editor.copyNotice} title={document.title} />}
      <StereoNotice document={document} agreement={agreement} />
      <StereoStatusLine status={editor.stereoStatus} document={document} />
      <StereoNotes notes={current.notes ?? []} />

      <div className="flex flex-wrap items-center gap-2" data-testid="workspace-toolbar">
        <ToggleGroup
          aria-label={t('toolbar.tool')}
          variant="outline"
          size="sm"
          value={[tool]}
          onValueChange={(values) => values[0] && setTool(values[0] as Tool)}
        >
          {TOOLS.map((item) => (
            <Hint key={item.value} label={t(item.labelKey)} keys={item.key}>
              <ToggleGroupItem value={item.value} aria-label={t(item.labelKey)}>{item.icon}</ToggleGroupItem>
            </Hint>
          ))}
        </ToggleGroup>
        <Separator orientation="vertical" className="h-6" />
        <ToggleGroup
          aria-label={t('toolbar.element')}
          variant="outline"
          size="sm"
          spacing={0}
          value={[element]}
          onValueChange={(values) => {
            if (!values[0]) return
            setElement(values[0])
            setTool('atom')
          }}
        >
          {ELEMENTS.map((symbol) => (
            <ToggleGroupItem key={symbol} value={symbol} aria-label={t('toolbar.elementItem', { symbol })} className="min-w-8 font-mono">
              {symbol}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <Separator orientation="vertical" className="h-6" />
        <ToggleGroup
          aria-label={t('toolbar.bondKind')}
          variant="outline"
          size="sm"
          spacing={0}
          value={[bondKind]}
          onValueChange={(values) => {
            if (!values[0]) return
            setBondKind(values[0] as DrawnKind)
            setTool('bond')
          }}
        >
          {DRAWN_ORDERS.map((order) => (
            <ToggleGroupItem key={order.value} value={order.value} aria-label={t(DRAWN_ORDER_KEYS[order.value])} className="min-w-8 font-mono">
              {order.glyph}
            </ToggleGroupItem>
          ))}
          {DRAWN_MARKS.map((item) => (
            <Hint key={item.value} label={t(item.hintKey)}>
              <ToggleGroupItem value={item.value} aria-label={t(item.labelKey)} className="min-w-8">
                <MarkGlyph mark={item.value === 'wavy' ? { kind: 'wavy' } : { kind: item.value, narrow: 'begin' }} />
              </ToggleGroupItem>
            </Hint>
          ))}
        </ToggleGroup>
        {document.settings && (
          <>
            <Separator orientation="vertical" className="h-6" />
            <DocumentStyleButton editor={editor} document={document} settings={document.settings} />
          </>
        )}
      </div>

      {tool === 'graphic' && <GraphicToolControls shape={graphicShape} onShapeChange={setGraphicShape} disabled={editor.busy || dragging} />}
      {tool === 'symbol' && <SymbolToolControls kind={symbolKind} onKindChange={setSymbolKind} disabled={editor.busy || dragging} />}
      {tool === 'orbital' && <OrbitalToolControls kind={orbitalKind} fill={orbitalFill} onKindChange={setOrbitalKind} onFillChange={setOrbitalFill} disabled={editor.busy || dragging} />}
      {tool === 'ring' && <ToggleGroup
        aria-label={t('ring.placement')}
        variant="outline"
        size="sm"
        value={[ringMode]}
        disabled={editor.busy || dragging}
        onValueChange={(values) => {
          if (values[0] === 'independent' || values[0] === 'attach') {
            setRingMode(values[0])
            if (values[0] === 'attach') setRingPattern('single')
          }
        }}
      >
        <ToggleGroupItem value="independent">{t('ring.independent')}</ToggleGroupItem>
        <ToggleGroupItem value="attach">{t('ring.attach')}</ToggleGroupItem>
      </ToggleGroup>}
      {tool === 'ring' && <ToggleGroup
        aria-label={t('ring.size')}
        variant="outline"
        size="sm"
        value={[String(ringSize)]}
        disabled={editor.busy || dragging}
        onValueChange={(values) => {
          if (values[0] === '5') {
            setRingSize(5)
            setRingPattern('single')
          }
          if (values[0] === '6') setRingSize(6)
        }}
      >
        <ToggleGroupItem value="5" aria-label={t('ring.five')}>5</ToggleGroupItem>
        <ToggleGroupItem value="6" aria-label={t('ring.six')}>6</ToggleGroupItem>
      </ToggleGroup>}
      {tool === 'ring' && ringSize === 6 && <ToggleGroup
        aria-label={t('ring.pattern')}
        variant="outline"
        size="sm"
        value={[ringPattern]}
        disabled={editor.busy || dragging}
        onValueChange={(values) => {
          if (values[0] === 'single' || values[0] === 'kekule') setRingPattern(values[0])
        }}
      >
        <ToggleGroupItem value="single">{t('ring.allSingle')}</ToggleGroupItem>
        <ToggleGroupItem value="kekule">{t('ring.kekule')}</ToggleGroupItem>
      </ToggleGroup>}
      {tool === 'ring' && <p className="text-xs text-muted-foreground">
        {ringMode === 'independent' ? t('ring.hintIndependent', { size: ringSize, pattern }) : t('ring.hintAttach', { size: ringSize, pattern })}
        {' '}{t('ring.hintSuffix')}
      </p>}
      {editor.clipboardPending && editor.clipboardAction === 'ring' && <Alert>
        <AlertDescription className="flex flex-col gap-2">
          <p>{editor.clipboardNeedsReload ? 'The ring insertion may already have completed. Reload the drawing to reconcile its outcome.' : 'The ring insertion outcome is unconfirmed. Check the original attempt before editing again.'}</p>
          <Button size="sm" variant="outline" onClick={() => {
            setRingRecoveryError(null)
            void (editor.clipboardNeedsReload ? editor.reconcileClipboardPaste() : editor.checkClipboardPaste())
              .catch((cause: unknown) => setRingRecoveryError(cause instanceof Error ? cause.message : String(cause)))
          }}>{editor.clipboardNeedsReload ? 'Reload document to reconcile ring insertion' : 'Check ring insertion outcome'}</Button>
          {ringRecoveryError && <p role="alert">{ringRecoveryError}</p>}
        </AlertDescription>
      </Alert>}
      <div className="grid min-w-0 items-start gap-4 lg:grid-cols-[minmax(0,1fr)_300px]">
        {/* The canvas is at least 30rem (480px) tall and fills the window below the chrome above it: header (~5rem), page padding (2.5rem), hero (~8rem), gaps (~1.75rem) and the workspace header, toolbar and status rows (~19rem) come to about 36rem. A smaller subtraction (it was 10rem) put the canvas far below the fold. */}
        <div className="flex min-w-0 flex-col lg:min-h-[max(30rem,calc(100svh-36rem))]" data-testid="canvas-area">
          <StructureCanvas
            key={document.id}
            document={document}
            tool={tool}
            element={element}
            bondKind={bondKind}
            selection={selected}
            onSelectionChange={setSelection}
            activePlacement={activePlacement}
            onActivePlacementChange={(instance) => setMovementContext({ document: document.id, instance })}
            graphicShape={graphicShape}
            serviceGeneration={editor.serviceGeneration}
            onGraphicCreate={(creation) => void editor.createGraphic(creation)}
            onSplineCreate={(creation) => void editor.createSpline(creation)}
            onPolygonCreate={(creation) => void editor.createPolygon(creation)}
            symbolKind={symbolKind}
            onSymbolCreate={(creation) => void editor.createSymbol(creation)}
            orbitalKind={orbitalKind}
            orbitalFill={orbitalFill}
            onOrbitalCreate={(creation) => void editor.createOrbital(creation)}
            onGraphicPoints={(edit) => void editor.apply((latest) => graphicPointsCommands(latest, edit))}
            onCommands={(commands, before) => void editor.apply(
              (latest) => latest.id === document.id ? stillApplicable(commands, latest) : null,
              before === undefined ? undefined : { kind: 'gesture', before },
            )}
            onMark={(intent) => void editor.markBond((latest) => buildMark(latest, intent))}
            ringMode={ringMode}
            ringSize={ringSize}
            ringPattern={ringPattern}
            onAttachRing={(instance, atom, direction, size, pattern) => void editor.attachRing(document.id, instance, atom, direction, size, pattern)}
            onRing={(instance, center) => void editor.insertRing(document.id, instance, center, ringSize, ringPattern)}
            rings={rings}
            cipLabels={labels}
            groupLabels={groupMarkList}
            layoutGhost={layoutController.ghost}
            onDragging={setDragging}
            onSceneLayout={setSceneLayout}
            disabled={editor.busy}
            viewportClassName="min-h-80 lg:min-h-[480px]"
          />
        </div>
        <Tabs defaultValue="inspect" className="min-w-0" data-testid="side-panel">
          <TabsList aria-label={t('sidePanel.label')} className="w-full">
            <TabsTrigger value="inspect" data-testid="side-tab-inspect">{t('sidePanel.inspect')}</TabsTrigger>
            <TabsTrigger value="files" data-testid="side-tab-files">{t('sidePanel.files')}</TabsTrigger>
            <TabsTrigger value="layout" data-testid="side-tab-layout">{t('sidePanel.layout')}</TabsTrigger>
            <TabsTrigger value="scene" data-testid="side-tab-scene">{t('sidePanel.scene')}</TabsTrigger>
          </TabsList>
          <TabsContent value="inspect" keepMounted className="flex min-w-0 flex-col gap-4">
            <Inspector document={document} selected={selectedIds} editor={editor} activePlacement={activePlacement} orbitalKind={orbitalKind} orbitalFill={orbitalFill} onDelete={deleteSelection} />
            <StereoPanel
              view={agreement}
              automatic={automatic}
              onAutomaticChange={setAutomatic}
              onCheckNow={checkNow}
              cip={cip}
              atomLabels={atomLabels}
              bondLabels={bondLabels}
              onAtomLabelsChange={setAtomLabels}
              onBondLabelsChange={setBondLabels}
              onCipCheckNow={checkCipNow}
              onResolve={(resolution) => void editor.resolveStereo(resolution)}
              busy={editor.busy}
              document={document}
              selected={selectedIds}
              onGroupRequest={(request) => editor.editGroups(request)}
              onSelectAtom={(atom) => setSelection(new Set([atom]))}
              groupLabels={groupLabels}
              onGroupLabelsChange={setGroupLabels}
            />
            <ValenceInspector document={document} editor={editor} />
            <PropertiesPanel document={document} editor={editor} />
            <AromaticityPanel document={document} editor={editor} />
            <IdentityPanel document={document} editor={editor} />
            <SubstructurePanel document={document} editor={editor} />
          </TabsContent>
          <TabsContent value="files" keepMounted className="flex min-w-0 flex-col gap-4">
            <ImportCard key={`import-${document.id}`} document={document} editor={editor} />
            <ExportCard key={`export-${document.id}`} ref={exportCard} document={document} editor={editor} />
            <PageSetupCard key={`pages-${document.id}`} document={document} editor={editor} onPrint={() => { exportCard.current?.printPdf() }}>
              <PageOperations key={`page-ops-${document.id}`} document={document} editor={editor} scene={sceneLayout} />
            </PageSetupCard>
            <NativeClipboardPanel key={`clipboard-${document.id}`} document={document} editor={editor} activePlacement={activePlacement} />
            <UserTemplatePanel key={`templates-${document.id}-${editor.serviceGeneration}`} document={document} editor={editor} activePlacement={activePlacement} />
            <SceneClipboardPanel key={`scene-clipboard-${document.id}`} document={document} editor={editor} />
          </TabsContent>
          <TabsContent value="layout" keepMounted className="flex min-w-0 flex-col gap-4">
            <LayoutPanel layout={layoutController} busy={editor.busy} />
            {document.scene && <Placements instances={document.scene.instances} editor={editor} />}
          </TabsContent>
          <TabsContent value="scene" keepMounted className="flex min-w-0 flex-col gap-4">
            <SceneControls document={document} editor={editor} activePlacement={activePlacement} />
            <AbbreviationPanel document={document} editor={editor} />
            <FragmentDisplayPanel document={document} editor={editor} />
            <CaptionPanel key={`caption-${document.id}-${editor.serviceGeneration}`} document={document} editor={editor} />
          </TabsContent>
        </Tabs>
      </div>
      <p className="text-xs leading-relaxed text-muted-foreground">
        Bond tool: click an atom to grow a chain, drag to bond, click a bond to cycle its order. With a wedge, hashed wedge or wavy bond chosen, click a bond to mark it, again to move the narrow end, again to clear. Atom tool: click empty space
        to place, click an atom to change its element. Select: drag atoms to move, drag empty space to box-select. Each
        placement draws the same atoms and bonds; edits to atoms and bonds apply to all, moves to the placement you drag in.
        Pan view (H) moves only the view, with mouse or touch; zoom and fit controls leave the drawing and undo history unchanged.
      </p>
    </div>
  )
}

/**
 * Says what the drawing holds in stereo and what the editor does with it. Marks are drawn, a
 * mark gesture stores the configuration it shows, and the Stereo panel compares each stored
 * configuration with the drawing (the sentence in the live region); nothing is stored by the
 * comparison, and nothing judges whether an atom is a stereocenter. This line is present
 * whenever any mark or configuration is.
 */
function StereoNotice({ document, agreement }: { document: DocumentView; agreement: AgreementView }) {
  const { marks, configurations } = stereoCounts(document)
  const count = (n: number, noun: string) => `${n} ${noun}${n === 1 ? '' : 's'}`
  return (
    <>
      {marks + configurations > 0 && (
        <p role="note" data-testid="stereo-notice" className="text-xs leading-relaxed text-muted-foreground">
          This drawing has {count(marks, 'stereo mark')} and {count(configurations, 'stored configuration')}. They are kept
          and saved. Drawing a wedge, hashed wedge or wavy bond stores the configuration the drawing then shows and replaces
          one already stored for that atom; undo restores it. Moving atoms or changing bonds does not update a stored
          configuration: the Stereo panel shows where one no longer agrees with the drawing and offers to update it. Whether
          an atom is a stereocenter is not assessed.
        </p>
      )}
      {/* A live region that exists before its text does, so a screen reader announces each change. */}
      <p role="status" data-testid="stereo-agreement" className="text-xs leading-relaxed empty:sr-only">{viewSentence(agreement)}</p>
    </>
  )
}

/**
 * What the last stereo gesture did: the mark, what was stored from the drawing and which stored
 * configuration it replaced, or why nothing was stored. A live region that exists before its
 * text does, so a screen reader announces it. It shows only for the revision it describes.
 */
function StereoStatusLine({ status, document }: { status: StereoStatus | null; document: DocumentView }) {
  const shown = status?.documentId === document.id && status.revision === document.revision
  return (
    <p role="status" data-testid="stereo-status" className="text-xs leading-relaxed empty:sr-only">
      {shown ? status.text : null}
    </p>
  )
}

/**
 * Says what the last edit cleared of stereo: the reply to a transaction lists each stated
 * configuration removed because the edit changed the atoms it was about. Undoing that edit,
 * while it is still in the history, brings the configuration back.
 */
function StereoNotes({ notes }: { notes: readonly StereoNote[] }) {
  if (notes.length === 0) return null
  return (
    <ul role="note" data-testid="stereo-notes" className="list-disc pl-5 text-xs leading-relaxed text-muted-foreground">
      {/* One reply's list, shown whole and never reordered. Two notes can share a feature and a path (a merge and then a split of one group make two identical entries), so the index keeps the key unique. */}
      {notes.map((note, index) => (
        <li key={`${note.feature}:${note.source_path}:${index}`}>{note.reason}</li>
      ))}
    </ul>
  )
}

const RECOVERY_BADGES: Record<RecoveryView['state'], string> = {
  recoverable: 'Unsaved work found',
  outdated: 'Old unsaved work',
  unreadable: 'Unreadable draft',
  in_use: 'Draft in use',
}

const time = (ms: number | null) => (ms === null ? 'an earlier session' : new Date(ms).toLocaleTimeString())

function draftFailure(t: Translate, state: Extract<AutosaveState, { kind: 'failed' }>) {
  const values = {
    count: state.attempts,
    who: t(state.by === 'service' ? 'draft.whoService' : 'draft.whoClient'),
    time: state.retryAt === null ? t('draft.earlierSession') : time(state.retryAt),
    message: state.message,
  }
  const failed = t(state.attempts > 1 ? 'draft.failedRepeated' : 'draft.failed', values)
  return state.reason === null ? failed : `${failed} ${t(`draft.action.${state.reason}`)}`
}

/** The recovery draft's state, apart from the saved file's. */
function DraftStatus({ state, onRetry }: { state: AutosaveState; onRetry: () => void }) {
  const t = useT()
  const text = {
    clean: t('draft.clean'),
    waiting: t('draft.waiting'),
    saving: t('draft.saving'),
    saved: state.kind === 'saved'
      ? state.at === null
        ? t('draft.saved', { revision: state.revision })
        : t('draft.savedAt', { time: time(state.at), revision: state.revision })
      : '',
    failed: state.kind === 'failed' ? draftFailure(t, state) : '',
    blocked:
      state.kind === 'blocked'
        ? t(state.recovery === 'in_use' ? 'draft.blockedInUse' : 'draft.blockedRecovery')
        : '',
    stopped: state.kind === 'stopped' ? t('draft.stopped', { message: state.message }) : '',
  }[state.kind]
  return (
    <span
      className="flex min-w-0 items-center gap-1.5"
      data-testid="draft-state"
      data-state={state.kind}
      data-by={state.kind === 'failed' ? state.by : undefined}
    >
      {state.kind === 'saving' && <Spinner className="size-3" />}
      <span className="min-w-0 break-words">{t('draft.label', { state: text })}</span>
      {state.kind === 'failed' && (
        <Button size="xs" variant="outline" onClick={onRetry}>{t('draft.retryNow')}</Button>
      )}
      {state.kind === 'blocked' && state.recovery === 'in_use' && (
        <Button size="xs" variant="outline" onClick={onRetry}>{t('draft.checkAgain')}</Button>
      )}
    </span>
  )
}

function RecoveryNotice({ editor, recovery, unsaved }: { editor: DocumentEditor; recovery: RecoveryView; unsaved: boolean }) {
  const when = time(recovery.saved_at_ms)
  const copy = {
    recoverable: {
      title: 'Unsaved work found',
      description: `A session that ended without saving left changes from ${when}${recovery.revision === null ? '' : ` (revision ${recovery.revision})`}. Recover them to continue editing with their undo history, or discard them.${unsaved ? ' Save or discard the changes open now first.' : ''}`,
    },
    outdated: {
      title: 'Unsaved work from an older version',
      description: `Changes from ${when} were made on revision ${recovery.base_revision ?? '?'}, but the document was saved elsewhere since. Recover them as a separate copy, or discard them.`,
    },
    unreadable: {
      title: 'Unreadable recovery draft',
      description: `A recovery draft exists but cannot be read${recovery.message ? `: ${recovery.message}` : ''}. It can only be discarded.`,
    },
    in_use: {
      title: 'Draft held by another process',
      description: 'Another running Chemifree process holds unsaved work for this document. Finish there, or close that process to recover it here.',
    },
  }[recovery.state]
  return (
    <Alert data-testid="recovery-notice" data-state={recovery.state}>
      <ArchiveRestoreIcon aria-hidden="true" />
      <AlertTitle>{copy.title}</AlertTitle>
      <AlertDescription>{copy.description}</AlertDescription>
      {recovery.state !== 'in_use' && (
        <AlertAction className="flex flex-wrap gap-2">
          {recovery.state === 'recoverable' && (
            <Button size="sm" onClick={() => void editor.recover()} disabled={unsaved || editor.busy}>Recover</Button>
          )}
          {recovery.state === 'outdated' && (
            <Button size="sm" onClick={() => void editor.recoverAsCopy()} disabled={unsaved || editor.busy}>Recover as copy</Button>
          )}
          <DiscardDraftButton editor={editor} when={when} />
        </AlertAction>
      )}
    </Alert>
  )
}

function DiscardDraftButton({ editor, when }: { editor: DocumentEditor; when: string }) {
  return (
    <AlertDialog>
      <AlertDialogTrigger render={<Button size="sm" variant="outline" disabled={editor.busy}>Discard draft</Button>} />
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Discard the unsaved work?</AlertDialogTitle>
          <AlertDialogDescription>
            The recovery draft from {when} will be deleted. The saved document is not changed. This cannot be undone.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Keep it</AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={() => void editor.discardDraft()}>Discard draft</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** What the notice says became of the original when the copy was made. */
function copiedFromText(source: CopiedFrom, original: string) {
  switch (source.kind) {
    case 'recovered':
      return `The recovered work was saved as this new document. ${original} is unchanged.`
    case 'closed':
      return `This is a new, separate document. ${original} keeps its last save${source.discardedChanges ? '; the changes that were unsaved there are only in this copy' : ''}.`
    case 'left_open':
      return `This is a new, separate document. ${original} was left open with its unsaved changes, which this copy also has, because its recovery draft could not be removed. Open the original to save or discard them.`
    default: {
      const unhandled: never = source
      return unhandled
    }
  }
}

function CopyNoticeBanner({ editor, notice, title }: { editor: DocumentEditor; notice: CopyNotice; title: string }) {
  return (
    <Alert data-testid="copy-notice" data-source={notice.source.kind}>
      <CopyPlusIcon aria-hidden="true" />
      <AlertTitle>Now editing the copy “{title}”</AlertTitle>
      <AlertDescription>{copiedFromText(notice.source, `“${notice.sourceTitle}”`)}</AlertDescription>
      <AlertAction>
        <Button size="sm" variant="outline" onClick={() => void editor.open(notice.sourceId)} disabled={editor.busy}>
          Open original
        </Button>
      </AlertAction>
    </Alert>
  )
}

/** The service's limit, in characters (code points) rather than UTF-16 units. */
const MAX_TITLE_CHARS = 200

/** The title the service would give the copy: cut by characters, never mid-pair, to fit the suffix. */
function copyTitle(title: string) {
  const suffix = ' (copy)'
  return Array.from(title).slice(0, MAX_TITLE_CHARS - suffix.length).join('').trimEnd() + suffix
}

function SaveAsButton({ editor, document, unsaved }: { editor: DocumentEditor; document: DocumentView; unsaved: boolean }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const suggested = copyTitle(document.title)
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <Hint label={t('document.saveAsCopy')}>
        <DialogTrigger render={<Button size="icon" variant="ghost" aria-label={t('document.saveAsCopy')} disabled={editor.busy} />}>
          <CopyPlusIcon aria-hidden="true" />
        </DialogTrigger>
      </Hint>
      <DialogContent>
        <form
          className="contents"
          onSubmit={(event) => {
            event.preventDefault()
            const title = new FormData(event.currentTarget).get('title')?.toString().trim()
            setOpen(false)
            void editor.saveAs(title || undefined)
          }}
        >
          <DialogHeader>
            <DialogTitle>Save as copy</DialogTitle>
            <DialogDescription>
              Saves what is on screen{unsaved ? ', including unsaved changes,' : ''} as a new document and opens it. “{document.title}” keeps its last save{unsaved ? ' and its unsaved changes move to the copy' : ''}.
            </DialogDescription>
          </DialogHeader>
          <Field>
            <FieldLabel htmlFor="copy-title">Title of the copy</FieldLabel>
            <Input id="copy-title" name="title" defaultValue={suggested} maxLength={200} autoFocus />
          </Field>
          <DialogFooter>
            <DialogClose render={<Button type="button" variant="outline" />}>Cancel</DialogClose>
            <Button type="submit">Save copy</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

function CloseButton({ editor, unsaved }: { editor: DocumentEditor; unsaved: boolean }) {
  const t = useT()
  // Controlled so confirming closes the dialog at once: if the discard is refused (another
  // client edited meanwhile), the conflict notice behind it must be reachable.
  const [confirming, setConfirming] = useState(false)
  const button = (
    <Button size="icon" variant="ghost" aria-label={t('document.closeDocument')} disabled={editor.busy} onClick={unsaved ? undefined : () => void editor.close(false)}>
      <XIcon aria-hidden="true" />
    </Button>
  )
  if (!unsaved) return <Hint label={t('document.close')}>{button}</Hint>
  return (
    <AlertDialog open={confirming} onOpenChange={setConfirming}>
      <AlertDialogTrigger disabled={editor.busy} render={button} />
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Discard unsaved changes?</AlertDialogTitle>
          <AlertDialogDescription>
            The last saved revision stays on disk. Changes since then will be lost.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Keep editing</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={editor.busy}
            onClick={() => {
              setConfirming(false)
              void editor.close(true)
            }}
          >
            Discard and close
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/**
 * Shows the atom's element again after an empty entry or a rejected symbol. A query atom shows
 * no element; entering one makes it an element atom.
 */
function ElementField({ atom, editor }: { atom: AtomView; editor: DocumentEditor }) {
  const [attempt, setAttempt] = useState(0)
  const reset = () => setAttempt((count) => count + 1)
  const symbol = atom.kind === 'element' ? atom.element : ''
  return (
    <Field>
      <FieldLabel htmlFor="atom-element">Element</FieldLabel>
      <Input
        id="atom-element"
        key={`${atom.kind}:${symbol}:${attempt}`}
        defaultValue={symbol}
        placeholder={atom.kind === 'query' ? 'Symbol' : undefined}
        maxLength={3}
        onKeyDown={commitOnEnter}
        onBlur={(event) => {
          const value = event.currentTarget.value.trim()
          if (!value || value === symbol) return reset()
          void editor.apply(edits.setElement(atom.id, value)).then(reset)
        }}
      />
    </Field>
  )
}

/** Empty text means natural abundance; anything but a mass number 1–999 is not sent. */
function parseIsotope(text: string): number | null | undefined {
  if (text === '') return null
  if (!/^\d{1,3}$/.test(text)) return undefined
  const value = Number(text)
  return value >= 1 ? value : undefined
}

function IsotopeField({ atom, editor }: { atom: AtomView; editor: DocumentEditor }) {
  const [invalid, setInvalid] = useState(false)
  return (
    <Field data-invalid={invalid || undefined}>
      <FieldLabel htmlFor="atom-isotope">Isotope mass number</FieldLabel>
      <Input
        id="atom-isotope"
        key={atom.isotope}
        disabled={atom.kind === 'query'}
        inputMode="numeric"
        placeholder="Natural"
        defaultValue={atom.isotope ?? ''}
        aria-invalid={invalid || undefined}
        aria-describedby="atom-isotope-help"
        onKeyDown={commitOnEnter}
        onBlur={(event) => {
          const isotope = parseIsotope(event.currentTarget.value.trim())
          setInvalid(isotope === undefined)
          if (isotope !== undefined && isotope !== atom.isotope) void editor.apply(edits.setIsotope(atom.id, isotope))
        }}
      />
      {invalid ? (
        <FieldError id="atom-isotope-help">Enter a whole number from 1 to 999, or leave empty for natural abundance.</FieldError>
      ) : (
        <FieldDescription id="atom-isotope-help">Leave empty for natural abundance.</FieldDescription>
      )}
    </Field>
  )
}

/** A single command as a transaction, or nothing to send. */
const commandList = (command: Command | null) => (command ? [command] : null)

/** How far one press of a move button takes a placement, in points. */
const NUDGE = 10
const NUDGES: { label: string; offset: Position; icon: ReactNode }[] = [
  { label: 'left', offset: { x: -NUDGE, y: 0 }, icon: <ArrowLeftIcon /> },
  { label: 'up', offset: { x: 0, y: -NUDGE }, icon: <ArrowUpIcon /> },
  { label: 'down', offset: { x: 0, y: NUDGE }, icon: <ArrowDownIcon /> },
  { label: 'right', offset: { x: NUDGE, y: 0 }, icon: <ArrowRightIcon /> },
]

const SCENE_GEOMETRY_ACTIONS: { label: string; action: SceneGeometryAction; minimum: number }[] = [
  { label: 'Align left', action: { kind: 'arrange', mode: 'align_left' }, minimum: 2 },
  { label: 'Align horizontal center', action: { kind: 'arrange', mode: 'align_horizontal_center' }, minimum: 2 },
  { label: 'Align right', action: { kind: 'arrange', mode: 'align_right' }, minimum: 2 },
  { label: 'Align top', action: { kind: 'arrange', mode: 'align_top' }, minimum: 2 },
  { label: 'Align vertical center', action: { kind: 'arrange', mode: 'align_vertical_center' }, minimum: 2 },
  { label: 'Align bottom', action: { kind: 'arrange', mode: 'align_bottom' }, minimum: 2 },
  { label: 'Distribute horizontal gaps', action: { kind: 'arrange', mode: 'distribute_horizontal' }, minimum: 3 },
  { label: 'Distribute vertical gaps', action: { kind: 'arrange', mode: 'distribute_vertical' }, minimum: 3 },
  { label: 'Rotate 90° clockwise', action: { kind: 'transform', transform: { type: 'rotate', degrees: 90 } }, minimum: 1 },
  { label: 'Rotate 90° counterclockwise', action: { kind: 'transform', transform: { type: 'rotate', degrees: -90 } }, minimum: 1 },
  { label: 'Reflect across horizontal axis', action: { kind: 'transform', transform: { type: 'reflect_horizontal' } }, minimum: 1 },
  { label: 'Reflect across vertical axis', action: { kind: 'transform', transform: { type: 'reflect_vertical' } }, minimum: 1 },
]

/** Scene selection stays interactive while an edit is in flight. */
function SceneControls({ document, editor, activePlacement }: { document: DocumentView; editor: DocumentEditor; activePlacement: string | null }) {
  const objects = document.scene?.objects
  const roots = document.scene?.roots
  const references = document.scene?.references
  if (!objects || !roots || !references) return null
  const chosen = objects.filter((object) => editor.selection.has(object.id))
  const geometry = sceneGeometry(document, editor.selection)
  const transformable = selectionTransform(document, editor.selection, activePlacement, { type: 'rotate', degrees: 90 }) !== null
  const groupable = groupableSceneObjects(document, editor.selection)
  const one = chosen.length === 1 ? chosen[0] : undefined
  const siblings = one?.parent === null ? roots : objects.find((object) => object.id === one?.parent && object.kind === 'group')
  const siblingsOfOne = Array.isArray(siblings) ? siblings : siblings?.kind === 'group' ? siblings.children : []
  const index = one ? siblingsOfOne.indexOf(one.id) : -1
  const graphTargets: ReferenceTarget[] = [
    ...document.atoms.filter((atom) => editor.selection.has(atom.id)).map((atom): ReferenceTarget => ({ kind: 'atom', id: atom.id })),
    ...document.bonds.filter((bond) => editor.selection.has(bond.id)).map((bond): ReferenceTarget => ({ kind: 'bond', id: bond.id })),
  ]
  const link = chosen.length === 1 && graphTargets.length === 1
    ? { source: chosen[0].id, target: graphTargets[0] }
    : chosen.length === 2 && graphTargets.length === 0
      ? { source: chosen[0].id, target: { kind: 'object' as const, id: chosen[1].id } }
      : undefined
  const alreadyLinked = link && references.some((reference) =>
    reference.source === link.source && reference.target.kind === link.target.kind && reference.target.id === link.target.id,
  )

  function add(shape: GraphicShape) {
    void editor.apply((latest) => {
      const count = latest.scene?.objects?.filter((object) => object.kind === 'graphic').length ?? 0
      const x = 20 + (count % 6) * 35
      const y = 20 + Math.floor(count / 6) * 30
      return [{ op: 'add_graphic', shape, points: [{ x, y }, { x: x + 24, y: y + (shape === 'rectangle' || shape === 'ellipse' ? 16 : 0) }] }]
    })
  }

  function reorder(id: string, step: number) {
    void editor.apply((latest) => {
      const object = latest.scene?.objects?.find((item) => item.id === id)
      if (!object) return null
      const parent = object.parent === null ? undefined : latest.scene?.objects?.find((item) => item.id === object.parent)
      const list = object.parent === null ? latest.scene?.roots : parent?.kind === 'group' ? parent.children : undefined
      if (!list) return null
      const target = list.indexOf(id) + step
      return target >= 0 && target < list.length ? [{ op: 'reorder', object: id, index: target }] : null
    })
  }

  return (
    <section aria-labelledby="scene-heading" className="flex min-w-0 flex-col gap-3 rounded-lg border p-3">
      <h3 id="scene-heading" className="text-sm font-medium">Scene</h3>
      <ul className="flex flex-col gap-1">
        {objects.map((object) => (
          <li key={object.id}>
            <Toggle
              size="sm"
              variant="outline"
              aria-label={`Select scene object ${object.id}`}
              pressed={editor.selection.has(object.id)}
              onPressedChange={(pressed) => {
                editor.setSelection((current) => {
                  const next = new Set(current)
                  if (pressed) next.add(object.id)
                  else next.delete(object.id)
                  return next
                })
              }}
            >
              {object.kind === 'geometry' ? `${GEOMETRY_KIND_LABELS[object.geometry]} ${object.id}` : object.kind === 'measurement' ? `${MEASUREMENT_KIND_LABELS[object.measurement]} ${object.id}` : `${object.id} ${object.kind === 'graphic' ? object.shape : object.kind}`}
              {object.parent ? ` in ${object.parent}` : ''}
            </Toggle>
          </li>
        ))}
      </ul>
      <div className="flex flex-wrap gap-1">
        {(['line', 'rectangle', 'arrow', 'ellipse'] as const).map((shape) => (
          <Button key={shape} size="sm" variant="outline" onClick={() => add(shape)}>Add {shape}</Button>
        ))}
      </div>
      <GraphicPointsPanel document={document} editor={editor} />
      <SymbolPanel document={document} editor={editor} />
      <OrbitalPanel document={document} editor={editor} />
      <EmbeddedImagePanel document={document} editor={editor} />
      <Button size="sm" variant="outline" disabled={!link || Boolean(alreadyLinked)} onClick={() => {
        if (link) void editor.apply((latest) => stillApplicable([{ op: 'add_reference', ...link }], latest))
      }}>Add reference</Button>
      {references.length > 0 && (
        <ul aria-label="Scene references" className="flex flex-col gap-1">
          {references.map((reference) => (
            <li key={`${reference.source}:${reference.target.kind}:${reference.target.id}`} className="flex items-center gap-1">
              <span className="text-xs">{reference.source} → {reference.target.kind} {reference.target.id}</span>
              <Button size="icon-xs" variant="ghost" aria-label={`Remove reference from ${reference.source} to ${reference.target.kind} ${reference.target.id}`}
                onClick={() => void editor.apply((latest) => stillApplicable([{ op: 'remove_reference', source: reference.source, target: { kind: reference.target.kind, id: reference.target.id } }], latest))}>
                <XIcon aria-hidden="true" />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div className="flex flex-wrap gap-1">
        <Button size="sm" variant="outline" disabled={!groupable} onClick={() => {
          if (!groupable) return
          const ids = groupable
          void editor.apply((latest) => {
            const selected = groupableSceneObjects(latest, new Set(ids))
            return selected?.length === ids.length ? [{ op: 'group', objects: ids }] : null
          }, { kind: 'group', objects: ids })
        }}>Group</Button>
        <Button size="sm" variant="outline" disabled={one?.kind !== 'group'} onClick={() => {
          if (one?.kind === 'group') void editor.apply((latest) => stillApplicable([{ op: 'ungroup', group: one.id }], latest))
        }}>Ungroup</Button>
        <Button size="sm" variant="outline" disabled={!one || index <= 0} onClick={() => one && reorder(one.id, -1)}>Send Backward</Button>
        <Button size="sm" variant="outline" disabled={!one || index < 0 || index === siblingsOfOne.length - 1} onClick={() => one && reorder(one.id, 1)}>Bring Forward</Button>
        <SceneOrderBoundaryButtons document={document} editor={editor} />
      </div>
      <div className="flex flex-col gap-2" role="group" aria-labelledby="scene-geometry-heading" aria-describedby="scene-geometry-help">
        <h4 id="scene-geometry-heading" className="text-sm font-medium">Arrange objects and transform selection</h4>
        <p id="scene-geometry-help" className="text-xs text-muted-foreground">
          Select scene objects above to align or distribute; groups count once. Align at least two objects against their combined geometry bounds;
          distribute at least three with equal edge gaps and fixed endpoints. Bounds exclude labels and stroke widths. Embedded images use their complete rectangular bounds; they can be turned by quarter turns and reflected, but other rotation angles are not supported.
          Rotations and reflections include selected atoms and bond endpoints in the active movement placement, around the entire selected geometry center. Horizontal reflection swaps above and below that center; vertical reflection swaps left and right.
        </p>
        {geometry.hasCaptions && <p className="text-xs text-muted-foreground">Captions can be moved and grouped. Arrange, rotate and reflect do not yet support captions, including captions inside groups.</p>}
        {geometry.hasGraphTargets && <p className="text-xs text-muted-foreground">Alignment and distribution need scene objects only. Atom and bond targets can still be rotated or reflected.</p>}
        {geometry.hasEmptyUnits && <p className="text-xs text-muted-foreground">An empty scene unit cannot be aligned or distributed. Transforms need some selected geometry.</p>}
        {chosen.some((object) => object.kind === 'geometry') && <p className="text-xs text-muted-foreground">Geometry objects own no points: arrange, rotate and reflect skip them, and they do not count toward the objects to align or distribute.</p>}
        {chosen.some((object) => object.kind === 'measurement') && <p className="text-xs text-muted-foreground">Measurements own no points: arrange, rotate and reflect skip them, and they do not count toward the objects to align or distribute.</p>}
        <div className="flex flex-wrap gap-1">
          {SCENE_GEOMETRY_ACTIONS.map(({ label, action, minimum }) => (
            <Button key={label} size="sm" variant="outline"
              disabled={action.kind === 'transform' ? !transformable : geometry.hasCaptions || geometry.hasGraphTargets || geometry.hasMissingTargets || geometry.bounds === null || geometry.objects.length < minimum || geometry.hasEmptyUnits}
              onClick={() => {
                const pressed = editor.selectionAtPress()
                const placementAtPress = activePlacement
                void editor.apply((latest) => {
                  if (latest.id !== document.id) return null
                  return action.kind === 'transform'
                    ? selectionTransform(latest, pressed, placementAtPress, action.transform)
                    : sceneGeometryCommands(latest, pressed, action)
                }, { kind: 'gesture', before: pressed })
              }}>
              {label}
            </Button>
          ))}
        </div>
        <SelectionRotationForm key={document.id} document={document} editor={editor} activePlacement={activePlacement} />
        <p className="text-xs text-muted-foreground">Transforms keep stored stereo configurations and bond marks. The transformed drawing may disagree with them; use the stereo inspection to check.</p>
      </div>
      <div className="flex flex-wrap gap-1">
        {NUDGES.map((nudge) => (
          <Button key={nudge.label} size="icon-xs" variant="outline" aria-label={`Move selected scene objects ${nudge.label}`}
            disabled={chosen.length === 0} onClick={() => {
              const ids = chosen.map((object) => object.id)
              void editor.apply((latest) => stillApplicable([{ op: 'move_objects', objects: ids, delta: nudge.offset }], latest))
            }}>
            {nudge.icon}
          </Button>
        ))}
      </div>
    </section>
  )
}

/**
 * The document's scene instances: each draws the same graph at its own positions. A placement
 * is duplicated, moved, or deleted as a whole; the last one cannot be deleted.
 */
function Placements({ instances, editor }: { instances: InstanceView[]; editor: DocumentEditor }) {
  // Each command is built from the latest document when its request runs, after any queued
  // before it: a copy is made of the placement that is last then, and quick presses all count.
  const duplicate = () => void editor.apply((latest) => commandList(duplicatePlacement(latest)))
  return (
    <section aria-labelledby="placements-heading" className="flex min-w-0 flex-col gap-3 rounded-lg border p-3">
      <h3 id="placements-heading" className="text-sm font-medium">Placements</h3>
      <ul className="flex flex-col gap-2">
        {instances.map((instance) => (
          <li key={instance.id} data-placement={instance.id} className="flex flex-wrap items-center gap-1">
            <span className="mr-auto font-mono text-xs">{instance.id}</span>
            {NUDGES.map((nudge) => (
              <Button
                key={nudge.label}
                size="icon-xs"
                variant="outline"
                aria-label={`Move placement ${instance.id} ${nudge.label}`}
                onClick={() => void editor.apply((latest) => commandList(movePlacement(latest, instance.id, nudge.offset)))}
              >
                {nudge.icon}
              </Button>
            ))}
            <Button
              size="icon-xs"
              variant="ghost"
              aria-label={`Delete placement ${instance.id}`}
              disabled={instances.length === 1}
              onClick={() => void editor.apply((latest) => commandList(deletePlacement(latest, instance.id)))}
            >
              <Trash2Icon aria-hidden="true" />
            </Button>
          </li>
        ))}
      </ul>
      <Button
        size="sm"
        variant="outline"
        onClick={duplicate}
      >
        <CopyIcon data-icon="inline-start" aria-hidden="true" />Duplicate placement
      </Button>
    </section>
  )
}

function Inspector({
  document,
  selected,
  editor,
  activePlacement,
  orbitalKind,
  orbitalFill,
  onDelete,
}: {
  document: DocumentView
  selected: string[]
  editor: DocumentEditor
  activePlacement: string | null
  orbitalKind: OrbitalKind
  orbitalFill: OrbitalFill
  onDelete: () => void
}) {
  const atom = soleSelectedAtom(document, selected)
  const bond = selected.length === 1 ? document.bonds.find((item) => item.id === selected[0]) : undefined
  const object = selected.length === 1 ? document.scene?.objects?.find((item) => item.id === selected[0]) : undefined

  return (
    <aside aria-label="Selection" className="flex min-w-0 flex-col gap-3 rounded-lg border p-3">
      <h3 className="text-sm font-medium">
        {atom ? `Atom ${atom.id}` : bond ? `Bond ${bond.id}` : object ? (object.kind === 'geometry' ? `Geometry ${object.id}` : object.kind === 'measurement' ? `Measurement ${object.id}` : `Scene object ${object.id}`) : selected.length > 1 ? `${selected.length} selected` : 'Selection'}
      </h3>
      <Coordinates3dStatus document={document} />
      {selected.length === 0 && (
        <p className="text-xs leading-relaxed text-muted-foreground">
          Use the select tool (V) to inspect an atom or bond. {document.atoms.length} atoms, {document.bonds.length} bonds.
        </p>
      )}
      {atom && <AtomInspector atom={atom} editor={editor} />}
      {atom && <Coordinates3dPanel document={document} atom={atom} editor={editor} />}
      {bond && <BondInspector bond={bond} editor={editor} />}
      <GeometryPanel document={document} editor={editor} />
      <MeasurementPanel document={document} editor={editor} />
      {geometryAddVisible(document, selected) && (
        <>
          <GeometryAddCard document={document} editor={editor} selected={selected} activePlacement={activePlacement} />
          <MeasurementAddCard document={document} editor={editor} selected={selected} activePlacement={activePlacement} />
          <OrbitalPlaceCard key={document.id} document={document} editor={editor} selected={selected} activePlacement={activePlacement} initialKind={orbitalKind} initialFill={orbitalFill} />
        </>
      )}
      {selected.length > 0 && (
        <Button size="sm" variant="outline" onClick={onDelete}>
          <Trash2Icon data-icon="inline-start" aria-hidden="true" />Delete
        </Button>
      )}
    </aside>
  )
}

/** A row of small labelled controls that wraps inside the narrow inspector. */
function Choice({ label, id, children }: { label: string; id: string; children: ReactNode }) {
  return (
    <Field>
      <FieldLabel id={id}>{label}</FieldLabel>
      {children}
    </Field>
  )
}

/** A value with buttons that step it; a step that no longer applies is not sent. */
function Stepper({
  name,
  value,
  onStep,
  disabled,
}: {
  name: string
  value: string
  onStep: (step: number) => void
  disabled?: boolean
}) {
  return (
    <div className="flex items-center gap-2">
      <Button size="icon-sm" variant="outline" aria-label={`Decrease ${name}`} disabled={disabled} onClick={() => onStep(-1)}>
        <MinusIcon aria-hidden="true" />
      </Button>
      <output className="min-w-8 text-center font-mono text-sm" aria-live="polite">
        {value}
      </output>
      <Button size="icon-sm" variant="outline" aria-label={`Increase ${name}`} disabled={disabled} onClick={() => onStep(1)}>
        <PlusIcon aria-hidden="true" />
      </Button>
    </div>
  )
}

/**
 * An atom's element or query, charge, isotope, and recorded states. Every change is built from
 * the latest document when its request runs (see editor/atom-edits), so quick presses in any
 * order never send a combination the service refuses.
 */
function AtomInspector({ atom, editor }: { atom: AtomView; editor: DocumentEditor }) {
  const query = atom.kind === 'query' ? atom.query : null
  return (
    <FieldGroup className="gap-3">
      <ElementField key={`element-${atom.id}`} atom={atom} editor={editor} />
      <Choice label="Query atom" id="atom-query">
        <ToggleGroup
          aria-labelledby="atom-query"
          variant="outline"
          size="sm"
          spacing={0}
          value={query && query.kind !== 'list' ? [query.kind] : []}
          onValueChange={(values) => {
            const kind = QUERY_ATOMS.find((item) => item.value === values[0])?.value
            if (kind) void editor.apply(edits.setQuery(atom.id, { kind }))
          }}
        >
          {QUERY_ATOMS.map((item) => (
            <ToggleGroupItem key={item.value} value={item.value} aria-label={item.label} className="min-w-8 font-mono">
              {queryLabel({ kind: item.value })}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </Choice>
      <QueryListField key={`list-${atom.id}-${JSON.stringify(query)}`} atom={atom} editor={editor} />
      {query && (
        <p className="text-xs leading-relaxed text-muted-foreground" data-testid="query-expression">
          Query {queryLabel(query)}: {queryDescription(query)}. Recorded only; nothing is matched.
        </p>
      )}
      <Field data-disabled={query ? true : undefined}>
        <FieldLabel id="atom-charge">Charge</FieldLabel>
        <div role="group" aria-labelledby="atom-charge">
          <Stepper
            name="charge"
            value={atom.charge > 0 ? `+${atom.charge}` : String(atom.charge)}
            disabled={query !== null}
            onStep={(step) => void editor.apply(edits.stepCharge(atom.id, step))}
          />
        </div>
      </Field>
      <IsotopeField key={`isotope-${atom.id}`} atom={atom} editor={editor} />
      <Choice label="Hydrogens" id="atom-hydrogens">
        <ToggleGroup
          aria-labelledby="atom-hydrogens"
          variant="outline"
          size="sm"
          spacing={0}
          value={[atom.hydrogens.mode]}
          onValueChange={(values) => {
            const mode = HYDROGEN_MODES.find((item) => item.value === values[0])?.value
            if (mode) void editor.apply(edits.setHydrogenMode(atom.id, mode))
          }}
        >
          {HYDROGEN_MODES.map((item) => (
            <ToggleGroupItem key={item.value} value={item.value} aria-label={item.label} className="text-xs">
              {item.text}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        {atom.hydrogens.mode === 'specified' && (
          <Stepper
            name="stated hydrogens"
            value={`H${atom.hydrogens.count}`}
            onStep={(step) => void editor.apply(edits.stepHydrogens(atom.id, step))}
          />
        )}
      </Choice>
      <Choice label="Radical" id="atom-radical">
        <ToggleGroup
          aria-labelledby="atom-radical"
          variant="outline"
          size="sm"
          spacing={0}
          value={[atom.radical]}
          onValueChange={(values) => {
            const radical = RADICALS.find((item) => item.value === values[0])?.value
            if (radical) void editor.apply(edits.setRadical(atom.id, radical))
          }}
        >
          {RADICALS.map((item) => (
            <ToggleGroupItem key={item.value} value={item.value} aria-label={item.label} className="min-w-8 font-mono">
              {item.glyph}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </Choice>
      <Choice label="Attachment points" id="atom-attachment">
        <div role="group" aria-labelledby="atom-attachment" className="flex gap-1">
          {ATTACHMENT_POINTS.map((point) => (
            <Toggle
              key={point}
              variant="outline"
              size="sm"
              className="min-w-8 font-mono"
              aria-label={`Attachment point ${point}`}
              pressed={atom.attachment_points.includes(point)}
              onPressedChange={() => void editor.apply(edits.toggleAttachmentPoint(atom.id, point))}
            >
              {point}
            </Toggle>
          ))}
        </div>
      </Choice>
    </FieldGroup>
  )
}

/**
 * A query atom's element list, typed as "N, O, S", with whether it is negated. Each change is
 * built from the latest list and negation, so a list typed while a negation is on its way (or
 * the reverse) keeps both.
 */
function QueryListField({ atom, editor }: { atom: AtomView; editor: DocumentEditor }) {
  const list = atom.query?.kind === 'list' ? atom.query : null
  const [invalid, setInvalid] = useState(false)
  const negated = list?.negated ?? false
  return (
    <Field data-invalid={invalid || undefined}>
      <FieldLabel htmlFor="atom-query-list">Query element list</FieldLabel>
      <div className="flex items-center gap-1">
        <Input
          id="atom-query-list"
          placeholder="N, O, S"
          defaultValue={list?.elements.join(', ') ?? ''}
          aria-invalid={invalid || undefined}
          aria-describedby="atom-query-list-help"
          onKeyDown={commitOnEnter}
          onBlur={(event) => {
            const text = event.currentTarget.value.trim()
            if (text === (list?.elements.join(', ') ?? '')) return setInvalid(false)
            const elements = edits.parseQueryList(text)
            setInvalid(elements === null)
            if (elements) void editor.apply(edits.setQueryElements(atom.id, elements))
          }}
        />
        <Toggle
          variant="outline"
          size="sm"
          aria-label="Negate the list: any atom except these"
          disabled={!list}
          pressed={negated}
          onPressedChange={(pressed) => void editor.apply(edits.setQueryNegated(atom.id, pressed))}
        >
          not
        </Toggle>
      </div>
      {invalid ? (
        <FieldError id="atom-query-list-help">Enter 1 to 10 different element symbols.</FieldError>
      ) : (
        <FieldDescription id="atom-query-list-help">Up to 10 elements; the canvas shows the first 3.</FieldDescription>
      )}
    </Field>
  )
}

/** The drawn marks a bond can be given in the inspector; crossed is called "either" there. */
const MARK_CHOICES: { value: 'plain' | StereoMark['kind']; label: string; text: string }[] = [
  { value: 'plain', label: 'Plain', text: 'Plain' },
  { value: 'wedge', label: 'Wedge', text: 'Wedge' },
  { value: 'hash', label: 'Hashed wedge', text: 'Hashed wedge' },
  { value: 'wavy', label: 'Wavy', text: 'Wavy' },
  { value: 'crossed', label: 'Crossed double bond (either)', text: 'Either' },
]

/**
 * A bond's kind, its drawn mark (the keyboard path to what the bond tool draws: a mark and the
 * configuration the drawing shows are sent together), and for a query bond the kinds it allows
 * (none listed: any kind).
 */
function BondInspector({ bond, editor }: { bond: BondView; editor: DocumentEditor }) {
  const listed = bond.query?.kind === 'list' ? bond.query.orders : []
  const choices = MARK_CHOICES.filter((choice) => (bond.order === 'double' ? choice.value === 'plain' || choice.value === 'crossed' : choice.value !== 'crossed'))
  function drawMark(make: (current: BondView) => StereoMark | null) {
    void editor.markBond((latest) => {
      const current = latest.bonds.find((item) => item.id === bond.id)
      if (!current) return null
      const mark = make(current)
      return JSON.stringify(mark) === JSON.stringify(current.mark) ? null : setMark(latest, inspectorWhere(latest), current, mark)
    })
  }
  return (
    <FieldGroup className="gap-3">
      <Choice label="Kind" id="bond-order">
        <ToggleGroup
          aria-labelledby="bond-order"
          variant="outline"
          size="sm"
          spacing={1}
          className="flex-wrap"
          value={[bond.order]}
          onValueChange={(values) => {
            const order = ORDERS.find((item) => item.value === values[0])?.value
            if (!order) return
            const kind = order === 'query' ? { order, query: { kind: 'any' as const } } : { order }
            void editor.apply(edits.setBondKind(bond.id, kind))
          }}
        >
          {ORDERS.map((order) => (
            <ToggleGroupItem key={order.value} value={order.value} aria-label={order.label} className="min-w-8 font-mono">
              {order.glyph}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </Choice>
      <Choice label="Drawn mark" id="bond-mark">
        {bond.order === 'single' || bond.order === 'double' ? (
          <ToggleGroup
            aria-labelledby="bond-mark"
            variant="outline"
            size="sm"
            spacing={1}
            className="flex-wrap"
            value={[bond.mark?.kind ?? 'plain']}
            onValueChange={(values) => {
              const choice = choices.find((item) => item.value === values[0])?.value
              if (!choice) return
              drawMark((current) =>
                choice === 'plain' ? null
                : choice === 'wavy' || choice === 'crossed' ? { kind: choice }
                : { kind: choice, narrow: current.mark?.kind === 'wedge' || current.mark?.kind === 'hash' ? current.mark.narrow : 'begin' },
              )
            }}
          >
            {choices.map((choice) => (
              <ToggleGroupItem key={choice.value} value={choice.value} aria-label={choice.label} className="text-xs">
                {choice.text}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        ) : (
          <p className="text-xs text-muted-foreground">A mark needs a single bond (wedge, hashed wedge, wavy) or a double bond (crossed).</p>
        )}
      </Choice>
      {(bond.mark?.kind === 'wedge' || bond.mark?.kind === 'hash') && (
        <Choice label="Narrow end" id="bond-narrow">
          <ToggleGroup
            aria-labelledby="bond-narrow"
            variant="outline"
            size="sm"
            spacing={1}
            value={[bond.mark.narrow === 'begin' ? bond.begin : bond.end]}
            onValueChange={(values) => {
              const kind = bond.mark?.kind
              if ((kind !== 'wedge' && kind !== 'hash') || (values[0] !== bond.begin && values[0] !== bond.end)) return
              const narrow = values[0] === bond.begin ? 'begin' : 'end'
              drawMark(() => ({ kind, narrow }))
            }}
          >
            {[bond.begin, bond.end].map((atom) => (
              <ToggleGroupItem key={atom} value={atom} aria-label={`Narrow end at ${atom}`} className="min-w-8 font-mono text-xs">
                {atom}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </Choice>
      )}
      {bond.order === 'dative' && (
        <p className="text-xs text-muted-foreground" data-testid="dative-direction">
          From {bond.begin} (the donor) to {bond.end}. To reverse it, draw it again from {bond.end}.
        </p>
      )}
      {bond.order === 'query' && (
        <Choice label="Query bond allows" id="bond-query">
          <div role="group" aria-labelledby="bond-query" className="flex flex-wrap gap-1">
            {edits.QUERY_BOND_ORDERS.map((order) => (
              <Toggle
                key={order}
                variant="outline"
                size="sm"
                className="text-xs"
                aria-label={`Query bond allows ${order}`}
                pressed={listed.includes(order)}
                onPressedChange={() => void editor.apply(edits.toggleQueryBondOrder(bond.id, order))}
              >
                {order}
              </Toggle>
            ))}
          </div>
          <p className="text-xs text-muted-foreground" data-testid="bond-query-expression">
            {listed.length > 0 ? `One of: ${listed.join(', ')}.` : 'Any kind.'} Recorded only; nothing is matched.
          </p>
        </Choice>
      )}
    </FieldGroup>
  )
}
