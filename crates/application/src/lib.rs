//! Shared use cases and v1 contracts for HTTP and CLI entry adapters.

mod active_data;
mod active_registry;
pub mod cip;
mod clipboard;
mod compute_gate;
mod contract;
mod ct_projection;
pub mod ctfile;
mod data;
mod data_formats;
mod data_profiles;
mod decimal_input;
mod documents;
mod draft_schedule;
mod draft_writer;
mod error;
mod format_text;
pub mod inchi;
pub mod interchange_codec;
pub mod interchange_contract;
mod interchange_export;
mod interchange_projection;
pub mod json;
pub mod layout_data_binding;
mod mass_data;
pub mod mass_input;
pub mod mass_sources;
pub mod naming_labels;
pub mod naming_lexicon;
pub mod naming_patterns;
pub mod nickname_data;
pub mod nmr_profile;
mod operations;
mod page_edit;
pub mod pdf;
pub mod phase4_aqsoldb;
pub mod phase4_clogp;
pub mod phase4_cmr;
pub mod phase4_declarative;
pub mod phase4_empirical;
pub mod phase4_helm;
pub mod phase4_literals;
pub mod phase4_nist;
pub mod phase4_nmr;
pub mod phase4_templates;
pub mod phase6_profiles;
pub mod prediction_input;
pub mod prediction_wire;
mod preferences;
pub mod prepared_f32;
pub mod prepared_xlogp;
mod properties;
pub mod raster;
mod repository;
mod scene_clipboard;
pub mod smiles;
mod stereo_projection;
pub mod svg;
pub mod transport_base64;
mod turns;

use std::borrow::Cow;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use chemifree_domain::Capability;
use chemifree_domain::settings::Settings;
use serde::Serialize;

pub use active_data::{
    ActiveDataError, ManifestIdentity, PersonalDataset, ProfileIdentityFiles,
    TrustedPersonalRegistration, ValidatedModelBinding, load_personal_dataset,
    load_personal_dataset_with_profile_files, validate_active_manifest, validate_model_binding,
};
pub use active_registry::{
    DataRegistry, EngineState, RegistryEntryState, RegistryEntryStatus, RegistryState,
    RegistryStatus, TrustedRegistry,
};

pub use chemifree_domain::budget::{CancelFlag, Interrupt, Interrupted};
pub use contract::{
    AbbreviationView, ArrangementModeDto, ArrowHeadDto, ArrowStyleDto, ArrowVariantDto,
    AtomConfigurationDto, AtomKindView, AtomPositionView, AtomStereoView, AtomView,
    BondConfigurationDto, BondEndDto, BondOrderDto, BondQueryDto, BondStereoView, BondToDto,
    BondView, CaptionAlignmentDto, CaptionRunDto, CaptionScriptDto, CaptionStyleDto,
    CaptionWeightDto, CarbonLabelsDto, CloseRequest, CloseResponse, CommandDto, CopyResponse,
    CopySource, CreateDocumentRequest, DeleteModeDto, DeleteResponse, DisplayUnitDto,
    DocumentListResponse, DocumentResponse, DocumentSummary, DocumentView, DraftDiscardResponse,
    DraftFailureView, DraftRequest, GraphicShapeDto, HydrogensDto, ImageOrientationView,
    ImportSettingsRequest, InstanceView, LabelFontDto, LabelStyleDto, LabelWeightDto, ListQuery,
    ListSort, MarkDto, MoleculeView, PageView, PointDto, PositionView, QueryBondOrderDto, QueryDto,
    RadicalDto, RecoverAsCopyRequest, RecoveryState, RecoveryView, ReferenceDto,
    ReferenceTargetDto, RelationDto, RenameRequest, ResetSettingsRequest, RestoreRequest,
    RestoreResponse, RevisionRequest, RingDirectionDto, SaveAsRequest, SceneObjectView, SceneView,
    SelectionDto, SelectionTransformDto, SessionView, SettingsDto, SettingsEditDto, SettingsSource,
    StereoGroupKindDto, StereoGroupView, StereoView, TransactionRequest, TransactionSelections,
    TrashListResponse, TrashedSummary, TurnDto, UnreadableDocument, query_label,
};
#[cfg(feature = "schema")]
pub use contract::{command_schema, command_schema_text};
pub use data::{
    BindingState, BindingStatus, CheckState, DataSnapshot, DataSource, DataStatus,
    DatasetReference, DatasetStatus, DistributionPolicy, FeatureData, FeatureStatus, FileStatus,
    LoadedFile, MANIFEST_FILE, MANIFEST_VERSION, MAX_DATA_FILE_BYTES, MAX_DATA_FILES,
    MAX_DATA_TOTAL_BYTES, MAX_DATASETS, MAX_MANIFEST_BYTES, ManifestState, ManifestStatus,
    SourceError, load_data, load_data_snapshot,
};
pub use data_formats::{Column, DataValue, Parameters, Table, decode_parameters, decode_table};
pub use data_profiles::{
    Contour, DataProfile, ProfileDecodeError, ProfileRecords, RankOperand, ValenceOperand,
    WindingMode, decode_profile,
};
pub use documents::{
    DEFAULT_TITLE, MAX_LISTED_DOCUMENTS, MAX_OPEN_SESSIONS, MAX_REQUEST_ID_CHARS, REPLAY_LIMIT,
};
pub use draft_schedule::{DRAFT_MAX_WAIT, DRAFT_QUIET, DRAFT_RETRY};
pub use draft_writer::DraftWriter;
pub use error::{
    ApplicationError, ClipboardRefusal, ErrorCode, ErrorResponse, RingRefusal, StorageReason,
};
pub use operations::{
    AromaticityResult, AromaticitySystem, ArrangementAxis, ArrangementBounds,
    ArrangementPlanResult, ArrangementTranslationView, ArrangementUnitView, AtomDrawnView,
    AtomInspection, AtomLabel, AtomPair, BondDrawnView, BondInspection, BondLabel, BondPair,
    CIP_REASONS, CipResult, ClipboardCopyResult, ClipboardIdMapping, ClipboardMapping,
    ClipboardPasteResult, ClipboardSceneCopyResult, ClipboardSceneMapping,
    ClipboardScenePasteResult, ClosedResult, Diagnostic, DocumentResult, EffectiveSelectionScope,
    EndLabel, Envelope, FoldedHydrogen, IdentityComparison, IdentityResult, IdentityStereo,
    IdentityView, InchiResult, InterchangeExportResult, InterchangeMapping,
    InterchangePreviewResult, InterchangeReadResult, Loss, LossConsent, LossDisposition,
    MATCH_CODES, MAX_ENTRIES, MappingView, MatchCodeRow, OPERATION_CONTRACT, OperationCatalog,
    OperationResponse, OperationResult, Outcome, Priority, ProfileSupport, ScopePosition,
    SelectionScopeResult, SemanticImpact, Severity, SmilesExportResult, SmilesPreviewAtom,
    SmilesPreviewBond, SmilesPreviewResult, SpanView, StereoResult, SubstructureLimits,
    SubstructureResult, SubstructureStereo, Support, TemplateAtom, TemplateAttachment,
    TemplateInspection, TransformPlanResult, TransformedGraphicView, TransformedPositionView,
    reason_sentence,
};
pub use preferences::{
    ComputationChange, ComputationSetting, ComputationView, ImportPreferencesRequest, Language,
    MassPrecision, MassPrecisionView, MemoryPreferences, PreferenceRepository, Preferences,
    PreferencesChange, PreferencesRequest, PreferencesResponse, Theme, UiPreferencesChange,
    UiPreferencesDto,
};
pub use properties::{
    AbundanceSum, AverageBasisView, ComponentView, ExactSelectionView, MassDataView, MassView,
    OmittedAbundance, PeakView, PropertiesScope, PropertyKind,
};
pub use repository::{
    DocumentRepository, Draft, DraftInfo, DraftRecoveryTarget, DraftStatus, StorageError,
    TrashEntry,
};
pub use turns::TURN_WAIT;

use compute_gate::ComputeGate;
use documents::{Documents, SettingsMutation};
use preferences::PreferenceService;

pub const API_VERSION: &str = "v1";

/// An application-owned port implemented by infrastructure providers.
pub trait CapabilityCatalog: Send + Sync {
    fn capabilities(&self) -> Vec<Capability>;
}

/// The single application service. Entry adapters translate transport details only;
/// `request_id` is optional here so in-process callers without retries may omit it.
pub struct Application<C, R> {
    catalog: C,
    documents: Documents<R>,
    preferences: PreferenceService,
    data_registry: DataRegistry,
    interchange_codec: Option<Arc<dyn interchange_codec::InterchangeCodec>>,
    /// Wording for the connected format codecs, rebuilt whenever one is connected.
    format_text: Option<format_text::FormatText>,
    interchange_generation: Option<[u8; 16]>,
    ctfile_codec: Option<Arc<dyn ctfile::CtCodec>>,
    smiles_codec: Option<Arc<dyn smiles::SmilesCodec>>,
    /// The rasterizer behind `document.export` with format `png`; none unless connected.
    rasterizer: Option<Arc<dyn raster::Rasterizer>>,
    /// The PDF writer behind `document.export` with format `pdf`; none unless connected.
    pdf_writer: Option<Arc<dyn pdf::PdfWriter>>,
    inchi_provider: Option<Arc<dyn inchi::InchiProvider>>,
    inchi_provider_error: Option<inchi::InchiError>,
    /// The labeler behind `chem.cip`; the built-in one unless replaced.
    cip_labeler: Arc<dyn cip::CipLabeler>,
    /// A process-local binding for the previews of text imports (MOL/SDF and SMILES). If entropy
    /// is unavailable, previews are refused rather than accepting a token from an earlier
    /// service instance.
    preview_generation: Option<[u8; 16]>,
    property_data_readiness: properties::DataReadiness,
    compute_limits: ComputeLimits,
    /// Bounds how many computations run at once and stops them when the host shuts down.
    compute_gate: ComputeGate,
}

/// How long a computation that runs outside the session lock may take. The limit is a safety
/// net on the clock, not part of the contract's deterministic work limits: whether a given
/// input finishes in time depends on the machine, so the same request can finish on one and
/// be stopped on another.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComputeLimits {
    /// The time limit of a request that sets none, in milliseconds.
    pub default_time_ms: u64,
    /// The largest `time_limit_ms` a request may set, in milliseconds.
    pub max_time_ms: u64,
}

impl ComputeLimits {
    /// The largest time limit, in milliseconds, either value is held to: one hour. A larger
    /// configured value is lowered to it, so that a limit never means "no deadline".
    pub const CAP_MS: u64 = 3_600_000;

    /// These limits with both values at most [`Self::CAP_MS`] and the default at most the
    /// maximum.
    fn capped(self) -> Self {
        let max_time_ms = self.max_time_ms.min(Self::CAP_MS);
        Self {
            default_time_ms: self.default_time_ms.min(max_time_ms),
            max_time_ms,
        }
    }
}

impl Default for ComputeLimits {
    /// Five seconds by default and eight at most, below the ten seconds after which the web
    /// client gives up on a request.
    fn default() -> Self {
        Self {
            default_time_ms: 5_000,
            max_time_ms: 8_000,
        }
    }
}

impl ComputeLimits {
    /// The time limit for a request that asks for `requested` (or for none): the default
    /// capped at the maximum, or what was asked. `Err` holds the maximum when a request asks
    /// for more than it.
    fn resolve(&self, requested: Option<u64>) -> Result<u64, u64> {
        match requested {
            None => Ok(self.default_time_ms.min(self.max_time_ms)),
            Some(limit) if limit <= self.max_time_ms => Ok(limit),
            Some(_) => Err(self.max_time_ms),
        }
    }
}

impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R> {
    /// An application whose preferences live in memory for its lifetime; see
    /// [`Application::with_preferences`].
    pub fn new(catalog: C, repository: R) -> Self {
        Self {
            catalog,
            documents: Documents::new(repository),
            preferences: PreferenceService::new(Box::new(MemoryPreferences::default())),
            data_registry: DataRegistry::not_configured(),
            interchange_codec: None,
            format_text: None,
            interchange_generation: {
                let mut generation = [0_u8; 16];
                getrandom::fill(&mut generation).ok().map(|()| generation)
            },
            ctfile_codec: None,
            preview_generation: {
                let mut generation = [0_u8; 16];
                getrandom::fill(&mut generation).ok().map(|()| generation)
            },
            smiles_codec: None,
            rasterizer: None,
            pdf_writer: None,
            inchi_provider: None,
            inchi_provider_error: None,
            cip_labeler: Arc::new(cip::BuiltinCip),
            property_data_readiness: properties::DataReadiness::default(),
            compute_limits: ComputeLimits::default(),
            compute_gate: ComputeGate::new(ComputeGate::machine_default()),
        }
    }

    /// Replaces the time limits of computations, as an entry adapter or a test configures them.
    /// Values above [`ComputeLimits::CAP_MS`] are lowered to it.
    #[must_use]
    pub fn with_compute_limits(self, compute_limits: ComputeLimits) -> Self {
        Self {
            compute_limits: compute_limits.capped(),
            ..self
        }
    }

    /// Replaces how many computations may run at once, as an entry adapter or a test
    /// configures them. A computation that finds every slot taken waits for one within its own
    /// time limit. Values below 1 are raised to 1 and values above 64 are lowered to 64. By
    /// default a machine runs as many as it has cores, at most four.
    #[must_use]
    pub fn with_compute_concurrency(self, computations: usize) -> Self {
        Self {
            compute_gate: ComputeGate::new(computations),
            ..self
        }
    }

    /// Stops every running and waiting computation with `cancelled` and refuses new ones; for a
    /// host that is shutting down. A running computation stops at its next checkpoint and
    /// commits nothing. Other operations keep working.
    pub fn cancel_computations(&self) {
        self.compute_gate.close();
    }

    /// Rebuilds the format wording from the codecs now connected.
    fn with_format_text(self) -> Self {
        let format_text = format_text::FormatText::new(format_text::Connected {
            ctfile: self.ctfile_codec.is_some(),
            interchange_binary_limit: self
                .interchange_codec
                .as_ref()
                .map(|codec| codec.binary_input_limit()),
            smiles: self.smiles_codec.as_ref().map(|codec| codec.limits()),
            raster: self.rasterizer.is_some(),
            pdf: self.pdf_writer.is_some(),
        });
        Self {
            format_text,
            ..self
        }
    }

    /// Connects the bounded embedded PNG validator without a core infrastructure dependency.
    #[must_use]
    pub fn with_image_decoder(
        mut self,
        decoder: impl chemifree_domain::image::PngDecoder + 'static,
    ) -> Self {
        self.documents.image_decoder = Some(Arc::new(decoder));
        self
    }

    /// Connects the independently implemented MOL/SDF provider for every entry adapter.
    #[must_use]
    pub fn with_ctfile_codec(self, codec: impl ctfile::CtCodec + 'static) -> Self {
        Self {
            ctfile_codec: Some(Arc::new(codec)),
            ..self
        }
        .with_format_text()
    }

    /// Connects an explicitly configured Standard InChI provider for every entry adapter.
    #[must_use]
    pub fn with_inchi_provider(self, provider: impl inchi::InchiProvider + 'static) -> Self {
        Self {
            inchi_provider: Some(Arc::new(provider)),
            inchi_provider_error: None,
            ..self
        }
    }

    /// Reports a failed optional registration without disabling other application features.
    #[must_use]
    pub fn with_inchi_provider_error(self, error: inchi::InchiError) -> Self {
        Self {
            inchi_provider: None,
            inchi_provider_error: Some(error),
            ..self
        }
    }

    /// Replaces the labeler behind `chem.cip`. The operation always has one (the built-in
    /// `chemifree-cip-1` unless replaced) and checks every answer before it enters a reply.
    #[must_use]
    pub fn with_cip_labeler(self, labeler: impl cip::CipLabeler + 'static) -> Self {
        Self {
            cip_labeler: Arc::new(labeler),
            ..self
        }
    }

    /// Connects the independently implemented SMILES provider for every entry adapter.
    #[must_use]
    pub fn with_smiles_codec(self, codec: impl smiles::SmilesCodec + 'static) -> Self {
        Self {
            smiles_codec: Some(Arc::new(codec)),
            ..self
        }
        .with_format_text()
    }

    /// Connects a checked, independently implemented rich interchange provider.
    #[must_use]
    pub fn with_interchange_codec(
        self,
        codec: impl interchange_codec::InterchangeCodec + 'static,
    ) -> Self {
        Self {
            interchange_codec: Some(Arc::new(codec)),
            ..self
        }
        .with_format_text()
    }

    /// Connects the PNG rasterizer behind `document.export` with `format: "png"`. PNG is listed
    /// beside SVG, so it is executable only with a format codec connected too.
    #[must_use]
    pub fn with_rasterizer(self, rasterizer: impl raster::Rasterizer + 'static) -> Self {
        Self {
            rasterizer: Some(Arc::new(rasterizer)),
            ..self
        }
        .with_format_text()
    }

    /// Connects the PDF writer behind `document.export` with `format: "pdf"`. PDF is listed
    /// beside SVG, so it is executable only with a format codec connected too.
    #[must_use]
    pub fn with_pdf_writer(self, writer: impl pdf::PdfWriter + 'static) -> Self {
        Self {
            pdf_writer: Some(Arc::new(writer)),
            ..self
        }
        .with_format_text()
    }

    /// Retains the checked data generation for the application lifetime.
    #[must_use]
    pub fn with_data_registry(self, data_registry: DataRegistry) -> Self {
        let property_data_readiness = properties::data_readiness(&data_registry);
        Self {
            data_registry,
            property_data_readiness,
            ..self
        }
    }

    /// Reports registry state without returning data records or source paths.
    #[must_use]
    pub fn data_status(&self) -> DataStatusResponse {
        DataStatusResponse {
            api_version: API_VERSION,
            status: self.data_registry.status().clone(),
        }
    }

    /// The immutable checked generations available to future in-process consumers.
    #[must_use]
    pub fn data_registry(&self) -> &DataRegistry {
        &self.data_registry
    }

    /// Keeps preferences in `store`, as an entry adapter does with its data directory's.
    #[must_use]
    pub fn with_preferences(self, store: impl PreferenceRepository + 'static) -> Self {
        Self {
            preferences: PreferenceService::new(Box::new(store)),
            ..self
        }
    }

    /// Liveness only. This does not assert that a scientific engine is available.
    pub fn health(&self) -> HealthResponse {
        HealthResponse {
            api_version: API_VERSION,
            service: "chemifree",
            version: env!("CARGO_PKG_VERSION"),
            stage: "scaffold",
            status: "ok",
        }
    }

    pub fn capabilities(&self) -> CapabilitiesResponse {
        CapabilitiesResponse {
            api_version: API_VERSION,
            capabilities: self
                .catalog
                .capabilities()
                .into_iter()
                .map(|mut capability| {
                    if capability.id == chemifree_domain::CapabilityId::FormatConversion
                        && let Some(text) = &self.format_text
                    {
                        capability.status = chemifree_domain::ImplementationStatus::Available;
                        return CapabilityResponse {
                            id: capability.id.as_str(),
                            label: text.label.clone().into(),
                            status: capability.status.as_str(),
                            description: text.description.clone().into(),
                        };
                    }
                    CapabilityResponse {
                        id: capability.id.as_str(),
                        label: capability.label.into(),
                        status: capability.status.as_str(),
                        description: capability.description.into(),
                    }
                })
                .collect(),
            operation_catalog: self.operation_catalog(),
        }
    }

    pub fn list_documents(
        &self,
        query: &ListQuery,
    ) -> Result<DocumentListResponse, ApplicationError> {
        self.documents.list(query)
    }

    /// Creates a document whose settings are copied from the preferences now: the built-in
    /// defaults overlaid with `new_documents`. Later preference changes never reach it.
    pub fn create_document(
        &self,
        request_id: Option<&str>,
        title: Option<&str>,
    ) -> Result<DocumentResponse, ApplicationError> {
        // Read only for a create that runs: a retried one is answered from its record, even
        // when the preferences became unreadable since.
        self.documents.create(request_id, title, || {
            self.preferences.current()?.new_document_settings()
        })
    }

    /// Replaces the document's settings with the built-in defaults, or with the settings a new
    /// document would start from now, as one undoable `update_settings` edit.
    pub fn reset_settings(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
        to: SettingsSource,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.reset_settings_selecting(
            id,
            request_id,
            expected_revision,
            to,
            TransactionSelections::default(),
        )
    }

    /// Resets settings with the selection captured when the command was issued.
    pub fn reset_settings_selecting(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
        to: SettingsSource,
        selection: TransactionSelections,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents.replace_settings(
            id,
            request_id,
            expected_revision,
            SettingsMutation::Reset(to),
            selection,
            || match to {
                SettingsSource::Defaults => Ok(Settings::default()),
                SettingsSource::Preferences => self.preferences.current()?.new_document_settings(),
            },
        )
    }

    /// Applies the settings of document `source` (as this process shows it) to document `id`,
    /// as one undoable `update_settings` edit.
    pub fn import_settings(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
        source: &str,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.import_settings_selecting(
            id,
            request_id,
            expected_revision,
            source,
            TransactionSelections::default(),
        )
    }

    /// Imports settings with the selection captured when the command was issued.
    pub fn import_settings_selecting(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
        source: &str,
        selection: TransactionSelections,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents.replace_settings(
            id,
            request_id,
            expected_revision,
            SettingsMutation::Import(source.to_owned()),
            selection,
            || self.source_settings(source),
        )
    }

    fn source_settings(&self, source: &str) -> Result<Settings, ApplicationError> {
        self.documents
            .settings(source)
            .map_err(|error| ApplicationError {
                message: format!("settings source {source}: {}", error.message),
                ..error
            })
    }

    /// The preferences of this data directory, with the settings new documents start from.
    pub fn preferences(&self) -> Result<PreferencesResponse, ApplicationError> {
        self.preferences.get()
    }

    /// Replaces the preferences, based on `expected_revision`. Computation preferences are not
    /// implemented: naming one is refused and nothing is stored.
    pub fn set_preferences(
        &self,
        request_id: Option<&str>,
        expected_revision: u64,
        change: PreferencesChange,
    ) -> Result<PreferencesResponse, ApplicationError> {
        self.preferences.set(request_id, expected_revision, change)
    }

    /// Resets the preferences to the built-in defaults.
    pub fn reset_preferences(
        &self,
        request_id: Option<&str>,
        expected_revision: u64,
    ) -> Result<PreferencesResponse, ApplicationError> {
        self.preferences.reset(request_id, expected_revision)
    }

    /// Makes new documents start from every setting of `document`, keeping the other
    /// preferences.
    pub fn preferences_from_document(
        &self,
        request_id: Option<&str>,
        expected_revision: u64,
        document: &str,
    ) -> Result<PreferencesResponse, ApplicationError> {
        self.preferences
            .adopt_document(request_id, expected_revision, document, || {
                self.source_settings(document)
            })
    }

    pub fn document(&self, id: &str) -> Result<DocumentResponse, ApplicationError> {
        self.documents.get(id)
    }

    pub fn apply_transaction(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
        commands: Vec<CommandDto>,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents.transact(
            id,
            request_id,
            expected_revision,
            commands,
            TransactionSelections::default(),
        )
    }

    /// Applies an atomic edit with the selections captured by its caller.
    pub fn apply_transaction_selecting(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
        commands: Vec<CommandDto>,
        selection: TransactionSelections,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents
            .transact(id, request_id, expected_revision, commands, selection)
    }

    pub fn undo(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents.undo(id, request_id, expected_revision)
    }

    pub fn redo(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents.redo(id, request_id, expected_revision)
    }

    pub fn save(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents.save(id, request_id, expected_revision)
    }

    /// Writes the working copy's recovery draft when it has unsaved changes, or removes the
    /// session's draft when it has none.
    pub fn autosave(
        &self,
        id: &str,
        request_id: Option<&str>,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents.autosave(id, request_id)
    }

    /// When the next recovery draft is due, if any unsaved work is undrafted.
    pub fn next_draft_due(&self) -> Option<Instant> {
        self.documents.next_draft_due()
    }

    /// Drafts all unsaved work not yet in a draft, at once; a host calls this before it stops.
    /// Returns the documents that could not be drafted, with the reason.
    pub fn draft_all(&self) -> Vec<(String, ApplicationError)> {
        self.documents.draft_all()
    }

    /// Reopens an abandoned recovery draft as the working copy, with its history, unsaved.
    pub fn recover(
        &self,
        id: &str,
        request_id: Option<&str>,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents.recover(id, request_id)
    }

    /// Saves an abandoned recovery draft as a new document and removes the draft.
    pub fn recover_as_copy(
        &self,
        id: &str,
        request_id: Option<&str>,
        title: Option<&str>,
    ) -> Result<CopyResponse, ApplicationError> {
        self.documents.recover_as_copy(id, request_id, title)
    }

    pub fn discard_draft(
        &self,
        id: &str,
        request_id: Option<&str>,
    ) -> Result<DraftDiscardResponse, ApplicationError> {
        self.documents.discard_draft(id, request_id)
    }

    /// Saves the working copy as a new, independent document; the source keeps its last save.
    pub fn save_as(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
        title: Option<&str>,
    ) -> Result<CopyResponse, ApplicationError> {
        self.documents
            .save_as(id, request_id, expected_revision, title)
    }

    /// Renames a document without unsaved changes, committing the new title at once.
    pub fn rename(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
        title: &str,
    ) -> Result<DocumentResponse, ApplicationError> {
        self.documents
            .rename(id, request_id, expected_revision, title)
    }

    /// Moves a document without unsaved changes or recovery drafts to the trash.
    pub fn delete(
        &self,
        id: &str,
        request_id: Option<&str>,
        expected_revision: u64,
    ) -> Result<DeleteResponse, ApplicationError> {
        self.documents.delete(id, request_id, expected_revision)
    }

    pub fn list_trash(&self) -> Result<TrashListResponse, ApplicationError> {
        self.documents.list_trash()
    }

    pub fn restore(
        &self,
        id: &str,
        request_id: Option<&str>,
    ) -> Result<RestoreResponse, ApplicationError> {
        self.documents.restore(id, request_id)
    }

    pub fn close(
        &self,
        id: &str,
        request_id: Option<&str>,
        discard_unsaved: bool,
        expected_revision: Option<u64>,
    ) -> Result<CloseResponse, ApplicationError> {
        self.documents
            .close(id, request_id, discard_unsaved, expected_revision)
    }
}

impl<C, R> Application<C, R>
where
    C: CapabilityCatalog + 'static,
    R: DocumentRepository + 'static,
{
    /// Starts writing the recovery drafts due at `now`, each on its own thread, and returns
    /// those threads by document. A long-running host calls this regularly, so unsaved work is
    /// drafted even when no client autosaves; see [`DRAFT_QUIET`], [`DRAFT_MAX_WAIT`], and
    /// [`DRAFT_RETRY`]. A document whose draft is still being written is not started again,
    /// so a write that stalls holds up neither the caller nor other documents' drafts.
    ///
    /// A document whose thread cannot be started is due again on the next call.
    pub fn start_due_drafts(self: &Arc<Self>, now: Instant) -> Vec<(String, DraftAttempt)> {
        self.documents
            .due_drafts(now)
            .into_iter()
            .filter_map(|id| {
                let application = Arc::clone(self);
                let document = id.clone();
                thread::Builder::new()
                    .name(format!("draft {id}"))
                    .spawn(move || application.documents.write_due_draft(&document, now))
                    .ok()
                    .map(|attempt| (id, attempt))
            })
            .collect()
    }
}

/// A draft write started by [`Application::start_due_drafts`]; joining it gives its outcome,
/// which is also kept on the document's session.
pub type DraftAttempt = JoinHandle<Result<DocumentResponse, ApplicationError>>;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub api_version: &'static str,
    pub service: &'static str,
    pub version: &'static str,
    pub stage: &'static str,
    pub status: &'static str,
}

#[derive(Debug, Serialize)]
pub struct DataStatusResponse {
    pub api_version: &'static str,
    #[serde(flatten)]
    pub status: RegistryStatus,
}

#[derive(Debug, Serialize)]
pub struct CapabilitiesResponse {
    pub api_version: &'static str,
    pub capabilities: Vec<CapabilityResponse>,
    /// Support per operation of the operation contract, as `capabilities.inspect` reports it.
    /// Added within v1.
    pub operation_catalog: OperationCatalog,
}

#[derive(Debug, Serialize)]
pub struct CapabilityResponse {
    pub id: &'static str,
    pub label: Cow<'static, str>,
    pub status: &'static str,
    pub description: Cow<'static, str>,
}
