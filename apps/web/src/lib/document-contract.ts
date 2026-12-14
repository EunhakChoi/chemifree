/**
 * Hand-maintained mirror of the v1 document contract in crates/application/src/contract/
 * (re-exported by contract.rs).
 * The code lives in ./document-contract/; this file is the only entry point for importers.
 */

export {
  MAX_STATED_HYDROGENS, ATTACHMENT_POINTS, COORDINATES_3D_LIMIT, isGraphicShape, isSceneGraphicShape,
  MIN_POLYGON_VERTICES, MAX_POLYGON_VERTICES, graphicPointCountValid, DEFAULT_SETTINGS,
  SETTING_RANGES, LABEL_STYLES, LABEL_WEIGHTS, LABEL_FONTS, CARBON_LABELS, DISPLAY_UNITS,
  fragmentDisplayRuns,
} from '@/lib/document-contract/model'
export type {
  BondOrder, QueryBondOrder, Position, Coordinates3d, QueryAtom, BondQuery, Hydrogens, Radical, AtomView,
  InstancePosition, InstanceView, CaptionAlignment, CaptionRun, GraphicShape, SceneGraphicShape,
  SceneObject, ReferenceTarget, SceneReference, SelectionView, SelectionSnapshots, SceneView,
  BondView, LabelFont, LabelWeight, LabelStyle, CarbonLabels, DisplayUnit, DocumentSettings,
  SettingsEdit, NumericSetting, FragmentDisplayRun, FragmentDisplayView, AbbreviationView,
  DocumentView, PageSetupView,
} from '@/lib/document-contract/model'
export { onlyKeys, isCoordinates3d, coordinates3dEqual } from '@/lib/document-contract/guards'
export { ApiError, ComputeStopped } from '@/lib/document-contract/responses'
export type {
  SessionView, DraftFailureView, RecoveryState, RecoveryView, DocumentResponse, CopyResponse,
  DocumentSummary, ListSort, ListQuery, TrashedSummary, TrashListResponse, DocumentListResponse,
  StorageReason, ErrorDetails,
} from '@/lib/document-contract/responses'
export {
  SETTING_FIELDS, isDocumentSettings, isCaptionColor, validCaptionRuns, validDisplayLabel,
  validFragmentDisplayRuns, isDocumentResponse, isPageSetupView,
} from '@/lib/document-contract/readers'
export {
  SubstructureRefusal, sameInspectionSnapshot, samePropertySnapshot, settingsOf, sameConversionSnapshot,
  sameDrawnContent, conversionSnapshotMatcher,
} from '@/lib/document-contract/inspection'
export type {
  ValenceAtom, ValenceInspection, AromaticitySystem, AromaticityInspection, StereoInspection, CipInspection,
  CipParameters, IdentityMode, CanonicalIdentity, IdentityInspection, MatchPair, SubstructureMapping,
  SubstructureLimits, SubstructureSearch, PropertiesScope, PropertyKind, OmittedIsotopeAbundance, PropertyMass,
  PropertyComponent, PropertiesInspection,
} from '@/lib/document-contract/inspection'
export {
  LAYOUT_MODEL, LayoutRefusal, sameLayoutRequest, readLayoutPreview, readLayoutApplyDiagnostics, layoutMovedCount,
} from '@/lib/document-contract/layout'
export type {
  LayoutScope, LayoutRequest, LayoutOverlap, LayoutPreview, LayoutApplied,
} from '@/lib/document-contract/layout'
export { SCENE_MODEL, readRenderScene } from '@/lib/document-contract/render-scene'
export type { GraphicMark, SceneObjectLayout, RenderScene, PageRect, PageUnit, PageCellLayout, ScenePages } from '@/lib/document-contract/render-scene'
export {
  MAX_NATIVE_CLIPBOARD_BYTES, MAX_CLIPBOARD_SMILES_BYTES, MAX_CLIPBOARD_MOL_BYTES, placements,
} from '@/lib/document-contract/editing'
export type {
  RingSize, RingPattern, RingInsertionAttempt, NativeClipboardCopy, NativeClipboardPaste,
  NativeSceneClipboardCopy, NativeSceneClipboardPaste, NativeSceneClipboardPasteAttempt, NativeClipboardIdMapping,
  TemplateParameters, TemplateReplacementParameters, TemplateReplacementOffer, TemplateInspection,
  TemplateAttachmentOffer, NativeClipboardPasteAttempt, NativeClipboardCutAttempt, NativeClipboardMolImportAttempt,
  SmilesClipboardImportAttempt, AtomRef, NewAtomPlacement, AtomStates, BondKind, ArrangementMode, SelectionTransform,
  Command, Placement, PagePreset, PageSetupInput,
} from '@/lib/document-contract/editing'
export { pageEditOperation } from '@/lib/document-contract/pages'
export type { PageEditKind, PageEditInput, PageDelta, PageEditPlan, PageEditCommit } from '@/lib/document-contract/pages'
export {
  ConsentRequired, describeSpan,
} from '@/lib/document-contract/interchange'
export type {
  InterchangeLoss, InterchangeChoice, InterchangeFormat, InterchangeExport, SvgViewBox, SvgExport, PngBackground,
  PngExportSettings, PngExport, PdfPageSize, PdfExport, ExportRegion, InterchangeInput,
  InterchangePreview, InterchangeMapping, CtFormat, CtLoss, CtPreview, CtImport, SmilesStyle, SmilesSpan,
  SmilesPreview, SmilesImport, SmilesExport,
} from '@/lib/document-contract/interchange'
export {
  THEMES, LANGUAGES, isPreferencesResponse, outcomeOpen,
} from '@/lib/document-contract/transport'
export type {
  Theme, Language, ComputationSetting, PreferencesResponse, PreferencesChange, SettingsSource,
} from '@/lib/document-contract/transport'
export { DocumentClient } from '@/lib/document-contract/client'
