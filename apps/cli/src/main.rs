use std::fs::File;
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use chemifree_application::{
    ApplicationError, AtomConfigurationDto, AtomKindView, AtomView, BondConfigurationDto,
    BondEndDto, BondQueryDto, BondView, CaptionAlignmentDto, CaptionScriptDto, CaptionStyleDto,
    CaptionWeightDto, CommandDto, CopyResponse, DeleteResponse, DocumentListResponse,
    DocumentResponse, DraftDiscardResponse, ErrorCode, GraphicShapeDto, HydrogensDto, ListQuery,
    ListSort, MAX_LISTED_DOCUMENTS, MarkDto, OperationResponse, PreferencesChange,
    PreferencesResponse, RadicalDto, RecoveryState, ReferenceTargetDto, RegistryEntryStatus,
    RestoreResponse, SceneObjectView, SelectionDto, SettingsDto, SettingsSource,
    StereoGroupKindDto, StereoView, TransactionSelections, TrashListResponse,
};
use chemifree_host::{
    InchiArgs, LocalApplication, LocalStores, local_application, with_selected_providers,
};
use chemifree_providers::default_data_dir;
use clap::{Args as ClapArgs, Parser, Subcommand, ValueEnum};
use serde::Serialize;

/// Command input larger than this is refused before parsing.
const MAX_COMMAND_INPUT_BYTES: u64 = 1024 * 1024;

#[derive(Parser)]
#[command(name = "chemifree", version, about = "Chemifree local CLI")]
struct Args {
    /// Directory for saved documents. Defaults to the platform user-data directory.
    #[arg(long, global = true, env = "CHEMIFREE_DATA_DIR")]
    data_dir: Option<PathBuf>,
    /// Optional native InChI registration; absent or rejected registration leaves the host usable.
    #[command(flatten)]
    inchi: InchiArgs,
    /// Separately selected directory containing authorized local DATA.
    #[arg(long, global = true, env = "CHEMIFREE_MODEL_DATA_ROOT")]
    model_data_root: Option<PathBuf>,
    /// Explicitly trusted registration descriptor, separate from the DATA directory.
    #[arg(long, global = true, env = "CHEMIFREE_MODEL_TRUSTED_REGISTRY")]
    model_trusted_registry: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Inspect the local application's liveness contract without starting HTTP.
    Status {
        #[arg(long)]
        json: bool,
    },
    /// List actual implementation status using the same application service as HTTP.
    Capabilities {
        #[arg(long)]
        json: bool,
    },
    /// Inspect separately selected DATA registrations.
    #[command(subcommand)]
    Data(DataCommand),
    /// Create, inspect, and edit saved documents. Every edit is saved before exit.
    #[command(subcommand)]
    Documents(DocumentCommand),
    /// Show and change the preferences of the data directory: the theme and language, and the
    /// settings new documents start from. Existing documents never change with them.
    #[command(subcommand)]
    Preferences(PreferenceCommand),
    /// Run operation contract requests: one JSON request per line on standard input, one JSON
    /// reply per line on standard output. Sessions last for this process only: edits are kept
    /// only once a document.save request commits them.
    Operations,
}

#[derive(Subcommand)]
enum DataCommand {
    /// Show payload-free DATA and engine status.
    Status {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum DocumentCommand {
    /// List saved documents.
    List {
        /// Only documents whose title contains this text, ignoring case.
        #[arg(long)]
        query: Option<String>,
        #[arg(long, value_enum, default_value_t = Sort::Title)]
        sort: Sort,
        #[arg(long)]
        json: bool,
    },
    /// Create and save an empty document.
    Create {
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show a saved document.
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Apply a JSON array of commands as one transaction, then save.
    Apply {
        #[command(flatten)]
        target: Target,
        /// Commands as a JSON array, e.g. '[{"op":"add_atom","element":"C","position":{"x":0,"y":0}}]'.
        #[arg(
            long,
            conflicts_with = "commands_file",
            required_unless_present = "commands_file"
        )]
        commands: Option<String>,
        /// Read the JSON command array from this file, or `-` for standard input.
        #[arg(long)]
        commands_file: Option<PathBuf>,
        /// Selection captured when the edit was requested, as a JSON object.
        #[arg(long)]
        selection_before: Option<String>,
        /// Selection after the edit, as JSON; scene objects can reference a command as `$N`.
        #[arg(long)]
        selection_after: Option<String>,
    },
    /// Undo the latest saved transaction as a new revision, then save.
    Undo {
        #[command(flatten)]
        target: Target,
    },
    /// Redo the latest undone transaction as a new revision, then save.
    Redo {
        #[command(flatten)]
        target: Target,
    },
    /// Save the document as a new, independent document; the original stays as saved.
    SaveAs {
        #[command(flatten)]
        target: Target,
        /// Defaults to the original title followed by " (copy)".
        #[arg(long)]
        title: Option<String>,
    },
    /// Recover the unsaved work an ended process left in a recovery draft, then save it.
    Recover {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Save a recovery draft as a new document, e.g. when the original was saved since.
    RecoverAsCopy {
        id: String,
        /// Defaults to the draft's title followed by " (recovered)".
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Delete a recovery draft an ended process left behind.
    DiscardDraft {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Rename a saved document; the new title is saved at once.
    Rename {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        title: String,
    },
    /// Move a saved document to the trash. Refused while a recovery draft holds unsaved work.
    Delete {
        #[command(flatten)]
        target: Target,
    },
    /// List documents in the trash, most recently deleted first.
    Trash {
        #[arg(long)]
        json: bool,
    },
    /// Move a document from the trash back to the saved documents.
    Restore {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Show, reset, or import a document's style settings. Edit them with `apply` and
    /// `update_settings`.
    #[command(subcommand)]
    Settings(SettingsCommand),
}

#[derive(Subcommand)]
enum SettingsCommand {
    /// Show a saved document's settings.
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Replace the settings with the built-in defaults or the preferred new-document settings,
    /// as one undoable edit, then save.
    Reset {
        #[command(flatten)]
        target: Target,
        #[arg(long, value_enum)]
        to: ResetTo,
    },
    /// Apply another document's settings as one undoable edit, then save.
    Import {
        #[command(flatten)]
        target: Target,
        /// The document whose settings are applied.
        #[arg(long)]
        source: String,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ResetTo {
    /// The built-in defaults.
    Defaults,
    /// The settings a new document would start from now.
    Preferences,
}

impl From<ResetTo> for SettingsSource {
    fn from(to: ResetTo) -> Self {
        match to {
            ResetTo::Defaults => Self::Defaults,
            ResetTo::Preferences => Self::Preferences,
        }
    }
}

#[derive(Subcommand)]
enum PreferenceCommand {
    /// Show the preferences.
    Show {
        #[arg(long)]
        json: bool,
    },
    /// Replace the preferences, e.g. '{"ui":{"theme":"dark"},"new_documents":{"bond_length_pt":40}}'
    /// (the body of PUT /api/v1/preferences without request_id and expected_revision).
    /// An omitted ui.language keeps the stored language.
    Set {
        #[arg(long)]
        preferences: String,
        #[command(flatten)]
        revision: PreferenceRevision,
    },
    /// Reset the preferences to the built-in defaults.
    Reset {
        #[command(flatten)]
        revision: PreferenceRevision,
    },
    /// Make new documents start from every setting of a saved document.
    Import {
        document: String,
        #[command(flatten)]
        revision: PreferenceRevision,
    },
}

#[derive(ClapArgs)]
struct PreferenceRevision {
    /// The preferences revision the change is based on; a different one is a conflict.
    #[arg(long)]
    expected_revision: u64,
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Sort {
    /// By title.
    Title,
    /// Most recently saved first.
    Recent,
}

impl From<Sort> for ListSort {
    fn from(sort: Sort) -> Self {
        match sort {
            Sort::Title => Self::Title,
            Sort::Recent => Self::Recent,
        }
    }
}

#[derive(ClapArgs)]
struct Target {
    id: String,
    /// The revision the edit is based on; a different current revision is a conflict.
    #[arg(long)]
    expected_revision: u64,
    #[arg(long)]
    json: bool,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let data_dir = args.data_dir.or_else(default_data_dir);
    let documents_need_data = matches!(
        args.command,
        Command::Documents(_) | Command::Preferences(_) | Command::Operations
    );
    let Some(data_dir) = data_dir.or_else(|| (!documents_need_data).then(PathBuf::new)) else {
        eprintln!("error: no user data directory found; pass --data-dir or set CHEMIFREE_DATA_DIR");
        return ExitCode::FAILURE;
    };
    // Document store construction performs no I/O. An explicitly selected optional native
    // provider is checked below; without that opt-in no library is accessed.
    let application = with_selected_providers(
        local_application(LocalStores::new(&data_dir)),
        args.model_data_root.as_deref(),
        args.model_trusted_registry.as_deref(),
        args.inchi,
    );

    match args.command {
        Command::Status { json } => {
            let health = application.health();
            if json {
                print_json(&health);
            } else {
                println!(
                    "{} {} · {} · API {} · {}",
                    health.service, health.version, health.stage, health.api_version, health.status
                );
                println!("Liveness only. Run `chemifree capabilities` for implementation status.");
            }
            ExitCode::SUCCESS
        }
        Command::Capabilities { json } => {
            let response = application.capabilities();
            if json {
                print_json(&response);
            } else {
                println!("Chemifree capabilities · API {}", response.api_version);
                for capability in response.capabilities {
                    println!("{}: {}", capability.id, capability.status);
                    println!("  {}", capability.description);
                }
                println!(
                    "Operation contract {:?}:",
                    response.operation_catalog.contracts
                );
                for operation in response.operation_catalog.operations {
                    println!("{}: {}", operation.id, operation.execution);
                    for part in operation.sub_operations {
                        println!("  {}/{}: {}", operation.id, part.id, part.execution);
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Command::Data(DataCommand::Status { json }) => {
            let response = application.data_status();
            if json {
                print_json(&response);
            } else {
                println!("External data: {:?}", response.status.state);
                if let Some(reason) = response.status.reason {
                    println!("  {reason}");
                }
                for entry in response.status.registrations {
                    println!("{}", data_entry_text(&entry));
                }
                println!("Chemistry engine: {}", response.status.engine);
            }
            ExitCode::SUCCESS
        }
        Command::Documents(command) => run_document_command(&application, command),
        Command::Preferences(command) => run_preference_command(&application, command),
        Command::Operations => run_operations(&application),
    }
}

fn data_entry_text(entry: &RegistryEntryStatus) -> String {
    let reason = entry
        .reason
        .map_or(String::new(), |reason| format!(" ({reason})"));
    let extra = entry.retained_extra_columns.map_or(String::new(), |count| {
        format!("\n  extra source columns retained but not used for prediction: {count}")
    });
    format!("{}: {}{reason}{extra}", entry.registration_id, entry.state)
}

fn run_document_command(application: &LocalApplication, command: DocumentCommand) -> ExitCode {
    match command {
        DocumentCommand::List { query, sort, json } => report(
            application.list_documents(&ListQuery {
                query,
                sort: sort.into(),
            }),
            json,
            print_list,
        ),
        DocumentCommand::Create { title, json } => report(
            application.create_document(None, title.as_deref()),
            json,
            print_document,
        ),
        DocumentCommand::Show { id, json } => {
            report(application.document(&id), json, print_document)
        }
        DocumentCommand::Apply {
            target,
            commands,
            commands_file,
            selection_before,
            selection_after,
        } => {
            let result = read_commands(commands, commands_file).and_then(|commands| {
                let selection = TransactionSelections {
                    before: read_selection(selection_before)?,
                    after: read_selection(selection_after)?,
                };
                let edited = application.apply_transaction_selecting(
                    &target.id,
                    None,
                    target.expected_revision,
                    commands,
                    selection,
                )?;
                save(application, &target.id, &edited)
            });
            report(result, target.json, print_document)
        }
        DocumentCommand::Undo { target } => {
            let result = application
                .undo(&target.id, None, target.expected_revision)
                .and_then(|undone| save(application, &target.id, &undone));
            report(result, target.json, print_document)
        }
        DocumentCommand::Redo { target } => {
            let result = application
                .redo(&target.id, None, target.expected_revision)
                .and_then(|redone| save(application, &target.id, &redone));
            report(result, target.json, print_document)
        }
        DocumentCommand::SaveAs { target, title } => report(
            application.save_as(&target.id, None, target.expected_revision, title.as_deref()),
            target.json,
            print_copy,
        ),
        DocumentCommand::Recover { id, json } => {
            let result = application
                .recover(&id, None)
                .and_then(|recovered| save(application, &id, &recovered));
            report(result, json, print_document)
        }
        DocumentCommand::RecoverAsCopy { id, title, json } => report(
            application.recover_as_copy(&id, None, title.as_deref()),
            json,
            print_copy,
        ),
        DocumentCommand::DiscardDraft { id, json } => report(
            application.discard_draft(&id, None),
            json,
            |response: &DraftDiscardResponse| {
                println!("Discarded the recovery draft of {}", response.id)
            },
        ),
        DocumentCommand::Rename { target, title } => report(
            application.rename(&target.id, None, target.expected_revision, &title),
            target.json,
            print_document,
        ),
        DocumentCommand::Delete { target } => report(
            application.delete(&target.id, None, target.expected_revision),
            target.json,
            |response: &DeleteResponse| {
                println!("Moved {} ({}) to the trash", response.title, response.id)
            },
        ),
        DocumentCommand::Trash { json } => report(application.list_trash(), json, print_trash),
        DocumentCommand::Restore { id, json } => report(
            application.restore(&id, None),
            json,
            |response: &RestoreResponse| println!("Restored {} ({})", response.title, response.id),
        ),
        DocumentCommand::Settings(SettingsCommand::Show { id, json }) => report(
            application
                .document(&id)
                .map(|response| response.document.settings),
            json,
            |settings: &SettingsDto| println!("{}", settings_text(settings)),
        ),
        DocumentCommand::Settings(SettingsCommand::Reset { target, to }) => {
            let result = application
                .reset_settings(&target.id, None, target.expected_revision, to.into())
                .and_then(|reset| save(application, &target.id, &reset));
            report(result, target.json, print_document)
        }
        DocumentCommand::Settings(SettingsCommand::Import { target, source }) => {
            let result = application
                .import_settings(&target.id, None, target.expected_revision, &source)
                .and_then(|imported| save(application, &target.id, &imported));
            report(result, target.json, print_document)
        }
    }
}

fn run_preference_command(application: &LocalApplication, command: PreferenceCommand) -> ExitCode {
    let print = |response: &PreferencesResponse| print!("{}", preferences_text(response));
    match command {
        PreferenceCommand::Show { json } => report(application.preferences(), json, print),
        PreferenceCommand::Set {
            preferences,
            revision,
        } => {
            let result = serde_json::from_str::<PreferencesChange>(&preferences)
                .map_err(|error| {
                    ApplicationError::new(
                        ErrorCode::InvalidRequest,
                        format!("invalid preferences: {error}"),
                    )
                })
                .and_then(|change| {
                    application.set_preferences(None, revision.expected_revision, change)
                });
            report(result, revision.json, print)
        }
        PreferenceCommand::Reset { revision } => report(
            application.reset_preferences(None, revision.expected_revision),
            revision.json,
            print,
        ),
        PreferenceCommand::Import { document, revision } => report(
            application.preferences_from_document(None, revision.expected_revision, &document),
            revision.json,
            print,
        ),
    }
}

/// The CLI's session ends with the process, so every edit is committed before success.
fn save(
    application: &LocalApplication,
    id: &str,
    edited: &DocumentResponse,
) -> Result<DocumentResponse, ApplicationError> {
    application.save(id, None, edited.document.revision)
}

fn read_commands(
    inline: Option<String>,
    file: Option<PathBuf>,
) -> Result<Vec<CommandDto>, ApplicationError> {
    let invalid = |message: String| ApplicationError::new(ErrorCode::InvalidRequest, message);
    let text = match (inline, file) {
        (Some(text), _) => text,
        (None, Some(path)) => {
            let reader: Box<dyn Read> = if path.as_os_str() == "-" {
                Box::new(io::stdin())
            } else {
                Box::new(File::open(&path).map_err(|error| {
                    invalid(format!("could not open {}: {error}", path.display()))
                })?)
            };
            let mut text = String::new();
            reader
                .take(MAX_COMMAND_INPUT_BYTES + 1)
                .read_to_string(&mut text)
                .map_err(|error| invalid(format!("could not read commands: {error}")))?;
            text
        }
        (None, None) => unreachable!("clap requires --commands or --commands-file"),
    };
    if text.len() as u64 > MAX_COMMAND_INPUT_BYTES {
        return Err(invalid(format!(
            "command input exceeds {MAX_COMMAND_INPUT_BYTES} bytes"
        )));
    }
    serde_json::from_str(&text).map_err(|error| invalid(format!("invalid commands: {error}")))
}

fn read_selection(value: Option<String>) -> Result<Option<SelectionDto>, ApplicationError> {
    let invalid = |message: String| ApplicationError::new(ErrorCode::InvalidRequest, message);
    value
        .map(|text| {
            if text.len() as u64 > MAX_COMMAND_INPUT_BYTES {
                return Err(invalid(format!(
                    "selection input exceeds {MAX_COMMAND_INPUT_BYTES} bytes"
                )));
            }
            serde_json::from_str(&text)
                .map_err(|error| invalid(format!("invalid selection: {error}")))
        })
        .transpose()
}

/// Prints a success to stdout. Failures go to stdout as a v1 error envelope with `--json`
/// (so scripts can parse them) or to stderr otherwise; both exit with status 1.
fn report<T: Serialize>(
    result: Result<T, ApplicationError>,
    json: bool,
    human: fn(&T),
) -> ExitCode {
    match result {
        Ok(value) if json => {
            print_json(&value);
            ExitCode::SUCCESS
        }
        Ok(value) => {
            human(&value);
            ExitCode::SUCCESS
        }
        Err(error) if json => {
            print_json(&error.to_response());
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Answers each line of standard input as one operation request, in order. A request over
/// [`MAX_COMMAND_INPUT_BYTES`], not counting its line ending, is answered as too large without
/// being read whole. Blank lines are skipped without a reply.
fn run_operations(application: &LocalApplication) -> ExitCode {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        // Two more bytes than a request may hold leave room for a CRLF ending.
        let read = (&mut input)
            .take(MAX_COMMAND_INPUT_BYTES + 2)
            .read_until(b'\n', &mut line);
        match read {
            Ok(0) => return ExitCode::SUCCESS,
            Ok(_) => {}
            Err(error) => {
                eprintln!("error: could not read standard input: {error}");
                return ExitCode::FAILURE;
            }
        }
        // The line ending separates requests; it is not part of the request.
        let (request, ended) = match line.strip_suffix(b"\n") {
            Some(request) => (request.strip_suffix(b"\r").unwrap_or(request), true),
            None => (&line[..], false),
        };
        let reply = if request.len() as u64 > MAX_COMMAND_INPUT_BYTES {
            if !ended && let Err(error) = input.skip_until(b'\n') {
                eprintln!("error: could not read standard input: {error}");
                return ExitCode::FAILURE;
            }
            OperationResponse::unread(
                ErrorCode::ResourceLimit.as_str(),
                format!("The request is larger than {MAX_COMMAND_INPUT_BYTES} bytes."),
            )
        } else if request.iter().all(u8::is_ascii_whitespace) {
            continue;
        } else {
            application.execute(request)
        };
        let written = serde_json::to_writer(&mut output, &reply)
            .map_err(io::Error::from)
            .and_then(|()| output.write_all(b"\n"))
            .and_then(|()| output.flush());
        if let Err(error) = written {
            eprintln!("error: could not write the reply: {error}");
            return ExitCode::FAILURE;
        }
    }
}

fn print_json<T: Serialize>(value: &T) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).expect("responses are serializable")
    );
}

fn print_list(response: &DocumentListResponse) {
    if response.documents.is_empty() {
        println!("No saved documents.");
    }
    for document in &response.documents {
        let recovery = match document.recovery.as_ref().map(|recovery| recovery.state) {
            None => "",
            Some(RecoveryState::Recoverable) => "  [recovery draft: recover or discard-draft]",
            Some(RecoveryState::Outdated) => {
                "  [outdated recovery draft: recover-as-copy or discard-draft]"
            }
            Some(RecoveryState::Unreadable) => "  [unreadable recovery draft: discard-draft]",
            Some(RecoveryState::InUse) => "  [recovery draft in use by a running process]",
        };
        println!(
            "{}  r{}  {} atoms, {} bonds  {}{recovery}",
            document.id,
            document.revision,
            document.atom_count,
            document.bond_count,
            document.title
        );
    }
    for entry in &response.unreadable {
        eprintln!("unreadable {}: {}", entry.id, entry.message);
    }
    if response.truncated {
        eprintln!(
            "incomplete: only the first {MAX_LISTED_DOCUMENTS} stored documents are listed; the rest were not read"
        );
    }
}

fn print_trash(response: &TrashListResponse) {
    if response.documents.is_empty() {
        println!("The trash is empty.");
    }
    for document in &response.documents {
        println!(
            "{}  r{}  {} atoms, {} bonds  {}",
            document.id,
            document.revision,
            document.atom_count,
            document.bond_count,
            document.title
        );
    }
    for entry in &response.unreadable {
        eprintln!("unreadable {}: {}", entry.id, entry.message);
    }
    if response.truncated {
        eprintln!(
            "incomplete: only the first {MAX_LISTED_DOCUMENTS} trashed documents are listed; the rest were not read"
        );
    }
}

fn print_copy(response: &CopyResponse) {
    print_document(&response.copy);
    println!("  copied from {}", response.source.id);
}

fn print_document(response: &DocumentResponse) {
    print!("{}", document_text(response));
}

/// The text `print_document` prints: one line per atom and bond, with every recorded state
/// that is stated. Inferred hydrogens print nothing, since nothing counts them.
fn document_text(response: &DocumentResponse) -> String {
    let document = &response.document;
    let mut lines = vec![format!(
        "{} · {} · revision {}",
        document.title, document.id, document.revision
    )];
    for atom in &document.atoms {
        lines.push(format!(
            "  {}  {}  ({}, {})",
            atom.id,
            atom_text(atom),
            atom.position.x,
            atom.position.y
        ));
    }
    let instances = &document.scene.instances;
    if let [first, _, ..] = instances.as_slice() {
        let ids: Vec<&str> = instances
            .iter()
            .map(|instance| instance.id.as_str())
            .collect();
        lines.push(format!(
            "  scene instances {} (positions above are {}'s)",
            ids.join(", "),
            first.id
        ));
    }
    for bond in &document.bonds {
        lines.push(format!(
            "  {}  {}–{}  {}",
            bond.id,
            bond.begin,
            bond.end,
            bond_text(bond)
        ));
    }
    lines.extend(stereo_lines(&document.stereo));
    // What this request cleared; a later `get` shows none.
    lines.extend(
        response
            .notes
            .iter()
            .map(|note| format!("  note  {}", note.reason)),
    );
    for object in &document.scene.objects {
        match object {
            SceneObjectView::Caption {
                id,
                parent,
                anchor,
                alignment,
                runs,
            } => {
                // ASCII escaping makes Unicode scalar values and quotes unambiguous without
                // sending directional/format controls from user text to the terminal.
                let runs: Vec<String> = runs
                    .iter()
                    .map(|run| {
                        let script = match run.script {
                            CaptionScriptDto::Baseline => "baseline",
                            CaptionScriptDto::Subscript => "subscript",
                            CaptionScriptDto::Superscript => "superscript",
                        };
                        let weight = match run.weight {
                            CaptionWeightDto::Normal => "normal",
                            CaptionWeightDto::Bold => "bold",
                        };
                        let style = match run.style {
                            CaptionStyleDto::Normal => "normal",
                            CaptionStyleDto::Italic => "italic",
                        };
                        let font = match run.font {
                            None => "inherit",
                            Some(chemifree_application::LabelFontDto::SansSerif) => "sans-serif",
                            Some(chemifree_application::LabelFontDto::Serif) => "serif",
                            Some(chemifree_application::LabelFontDto::Monospace) => "monospace",
                        };
                        let size = run
                            .size_pt
                            .map_or_else(|| "inherit".to_owned(), |size| format!("{size}pt"));
                        let color = run.color.as_deref().unwrap_or("inherit");
                        let outline = if run.outline { "outline" } else { "filled" };
                        let underline = if run.underline { "underline" } else { "none" };
                        format!(
                            "{script}/{weight}/{style}/{font}/{size}/{color}/{underline}/{outline}(\"{}\")",
                            run.text.escape_default()
                        )
                    })
                    .collect();
                let alignment = match alignment {
                    CaptionAlignmentDto::Left => "left",
                    CaptionAlignmentDto::Center => "center",
                    CaptionAlignmentDto::Right => "right",
                };
                lines.push(format!(
                    "  {id}  caption in {} at ({}, {}) [{alignment}]: {}",
                    parent.as_deref().unwrap_or("page"),
                    anchor.x,
                    anchor.y,
                    runs.join(" ")
                ));
            }
            SceneObjectView::Instance {
                id,
                parent: Some(parent),
                ..
            } => {
                lines.push(format!("  {id}  instance in {parent}"));
            }
            SceneObjectView::Instance { .. } => {}
            SceneObjectView::Group {
                id,
                parent,
                children,
            } => {
                lines.push(format!(
                    "  {id}  group in {}: {}",
                    parent.as_deref().unwrap_or("page"),
                    children.join(", ")
                ));
            }
            SceneObjectView::Image {
                id,
                parent,
                origin,
                size_pt,
                pixel_width,
                pixel_height,
                ..
            } => {
                lines.push(format!(
                    "  {id}  embedded PNG in {} at ({}, {}), {}×{} pt, {}×{} pixels",
                    parent.as_deref().unwrap_or("page"),
                    origin.x,
                    origin.y,
                    size_pt.x,
                    size_pt.y,
                    pixel_width,
                    pixel_height
                ));
            }
            SceneObjectView::Graphic {
                id,
                parent,
                shape,
                points,
                line_width_pt,
                arrow: _,
                style: _,
            } => {
                let shape = match shape {
                    GraphicShapeDto::Line => "line",
                    GraphicShapeDto::Rectangle => "rectangle",
                    GraphicShapeDto::Ellipse => "ellipse",
                    GraphicShapeDto::Arrow => "arrow",
                    GraphicShapeDto::Polygon => "polygon",
                    GraphicShapeDto::Spline => "spline",
                };
                if shape == "polygon" || shape == "spline" {
                    let vertices = points
                        .iter()
                        .map(|point| format!("({}, {})", point.x, point.y))
                        .collect::<Vec<_>>()
                        .join("–");
                    lines.push(format!(
                        "  {id}  {shape} in {}  {vertices} ({})",
                        parent.as_deref().unwrap_or("page"),
                        if shape == "polygon" {
                            "closed"
                        } else {
                            "P0, C1, C2, P3; open cubic"
                        }
                    ));
                } else {
                    lines.push(format!(
                        "  {id}  {shape} in {}  ({}, {})–({}, {})",
                        parent.as_deref().unwrap_or("page"),
                        points[0].x,
                        points[0].y,
                        points[1].x,
                        points[1].y
                    ));
                }
                if let Some(width) = line_width_pt {
                    lines.push(format!("    line width: {width} pt (override)"));
                }
            }
            SceneObjectView::Symbol {
                id,
                parent,
                symbol,
                position,
                angle_deg,
                color,
            } => {
                lines.push(format!(
                    "  {id}  {} symbol in {} at ({}, {}), {}°, colour {}",
                    symbol.as_str(),
                    parent.as_deref().unwrap_or("page"),
                    position.x,
                    position.y,
                    angle_deg,
                    color.as_deref().unwrap_or("default")
                ));
            }
            SceneObjectView::Orbital {
                id,
                parent,
                orbital,
                position,
                size,
                angle_deg,
                fill,
                color,
            } => {
                lines.push(format!(
                    "  {id}  {} orbital in {} at ({}, {}), size {} pt, {}°, {} fill, colour {}",
                    orbital.as_str(),
                    parent.as_deref().unwrap_or("page"),
                    position.x,
                    position.y,
                    size,
                    angle_deg,
                    fill.as_str(),
                    color.as_deref().unwrap_or("default")
                ));
            }
            SceneObjectView::Geometry {
                id,
                parent,
                geometry,
                basis,
                value,
                color,
            } => {
                lines.push(format!(
                    "  {id}  {} geometry in {} on {} bases, value {}, colour {} (not drawn)",
                    geometry.as_str(),
                    parent.as_deref().unwrap_or("page"),
                    basis.len(),
                    value.map_or_else(|| "none".to_owned(), |value| value.to_string()),
                    color.as_deref().unwrap_or("default")
                ));
            }
            SceneObjectView::Measurement {
                id,
                parent,
                measurement,
                basis,
                label_offset,
                color,
            } => {
                lines.push(format!(
                    "  {id}  {} measurement in {} on {} bases, label offset ({}, {}) pt, colour {}",
                    measurement.as_str(),
                    parent.as_deref().unwrap_or("page"),
                    basis.len(),
                    label_offset.dx,
                    label_offset.dy,
                    color.as_deref().unwrap_or("default")
                ));
            }
        }
    }
    for reference in &document.scene.references {
        let (kind, id) = match &reference.target {
            ReferenceTargetDto::Object { id } => ("object", id),
            ReferenceTargetDto::Atom { id } => ("atom", id),
            ReferenceTargetDto::Bond { id } => ("bond", id),
        };
        lines.push(format!("  {} references {kind} {id}", reference.source));
    }
    if !document.selection.objects.is_empty()
        || !document.selection.atoms.is_empty()
        || !document.selection.bonds.is_empty()
    {
        lines.push(format!(
            "  selected: objects [{}], atoms [{}], bonds [{}]",
            document.selection.objects.join(", "),
            document.selection.atoms.join(", "),
            document.selection.bonds.join(", ")
        ));
    }
    lines.push(format!("  settings  {}", settings_text(&document.settings)));
    lines.push(format!(
        "  undo {} · redo {}",
        response.session.undo_depth, response.session.redo_depth
    ));
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// Every setting on one line; lengths in pt whatever the display unit.
fn settings_text(settings: &SettingsDto) -> String {
    format!(
        "bond length {} pt · line width {} pt · labels {} {} pt{}{}{}{}{} · carbon labels {} · display \
         unit {}",
        settings.bond_length_pt,
        settings.line_width_pt,
        name(&settings.label_font),
        settings.label_size_pt,
        if settings.label_weight == chemifree_application::LabelWeightDto::Bold {
            " bold"
        } else {
            ""
        },
        if settings.label_style == chemifree_application::LabelStyleDto::Italic {
            " italic"
        } else {
            ""
        },
        if settings.label_underline {
            " underline"
        } else {
            ""
        },
        if settings.label_outline {
            " outline"
        } else {
            ""
        },
        if settings.label_shadow { " shadow" } else { "" },
        name(&settings.carbon_labels),
        name(&settings.display_unit)
    )
}

/// The theme and language, the settings new documents start from (and which of them
/// preferences set), and mass display decimals and unavailable general computation preferences.
fn preferences_text(response: &PreferencesResponse) -> String {
    let mut lines = vec![
        format!("Preferences · revision {}", response.revision),
        format!("  theme {}", name(&response.ui.theme)),
        format!("  language {}", name(&response.ui.language)),
        format!(
            "  new documents  {}",
            settings_text(&response.new_document_settings)
        ),
    ];
    let set = serde_json::to_value(&response.new_documents).expect("settings are serializable");
    let set: Vec<&String> = set
        .as_object()
        .map(|set| set.keys().collect())
        .unwrap_or_default();
    if !set.is_empty() {
        let set: Vec<&str> = set.into_iter().map(String::as_str).collect();
        lines.push(format!("    set: {}", set.join(", ")));
    }
    for (id, setting) in [
        ("nmr", &response.computation.nmr),
        ("numeric_precision", &response.computation.numeric_precision),
    ] {
        lines.push(format!(
            "  computation.{id}  not implemented ({})",
            setting.followup
        ));
    }
    lines.push(format!(
        "  computation.mass_precision  {} display decimal places",
        response.computation.mass_precision.decimals
    ));
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// A unit enum's name as the JSON contract spells it.
fn name<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .expect("names are serializable")
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// `13C-1`, `query ![N,O]`, followed by the stated hydrogens, radical, and attachment points.
fn atom_text(atom: &AtomView) -> String {
    let isotope = atom
        .isotope
        .map(|mass| mass.to_string())
        .unwrap_or_default();
    let charge = match atom.charge {
        0 => String::new(),
        charge if charge > 0 => format!(" {charge:+}"),
        charge => format!(" {charge}"),
    };
    let label = match atom.kind {
        AtomKindView::Element => atom.element.clone(),
        AtomKindView::Query => format!("query {}", atom.element),
    };
    let mut text = format!("{isotope}{label}{charge}");
    match atom.hydrogens {
        HydrogensDto::Inferred {} => {}
        HydrogensDto::Unknown {} => text.push_str("  H unknown"),
        HydrogensDto::Specified { count } => text.push_str(&format!("  H{count} stated")),
    }
    let radical = match atom.radical {
        RadicalDto::None => None,
        RadicalDto::Singlet => Some("singlet"),
        RadicalDto::Doublet => Some("doublet"),
        RadicalDto::Triplet => Some("triplet"),
        RadicalDto::Unknown => Some("unknown"),
    };
    if let Some(radical) = radical {
        text.push_str(&format!("  radical {radical}"));
    }
    if !atom.attachment_points.is_empty() {
        let points: Vec<String> = atom.attachment_points.iter().map(u8::to_string).collect();
        text.push_str(&format!("  attachment {}", points.join(",")));
    }
    text
}

/// The bond's order, and for a query bond what it stands for, and then its mark: a marked bond
/// must not read as a plain one.
fn bond_text(bond: &BondView) -> String {
    let order = serde_json::to_value(bond.order).expect("bond orders are serializable");
    let order = order.as_str().unwrap_or_default();
    let text = match &bond.query {
        None => order.to_owned(),
        Some(BondQueryDto::Any {}) => format!("{order} any"),
        Some(BondQueryDto::List { orders }) => {
            let kinds: Vec<String> = orders
                .iter()
                .map(|kind| {
                    serde_json::to_value(kind)
                        .expect("bond kinds are serializable")
                        .as_str()
                        .unwrap_or_default()
                        .to_owned()
                })
                .collect();
            format!("{order} {}", kinds.join("|"))
        }
    };
    match &bond.mark {
        None => text,
        Some(mark) => format!("{text}  {}", mark_text(bond, mark)),
    }
}

/// How a mark reads, naming the atom at the narrow end: "wedge, narrow end at a1".
fn mark_text(bond: &BondView, mark: &MarkDto) -> String {
    let narrow_end = |narrow: &BondEndDto| match narrow {
        BondEndDto::Begin => &bond.begin,
        BondEndDto::End => &bond.end,
    };
    match mark {
        MarkDto::Wedge { narrow } => format!("wedge, narrow end at {}", narrow_end(narrow)),
        MarkDto::Hash { narrow } => format!("hash, narrow end at {}", narrow_end(narrow)),
        MarkDto::Wavy {} => "wavy".to_owned(),
        MarkDto::Crossed {} => "crossed".to_owned(),
    }
}

/// One line per stated configuration: the neighbors in canonical order, and the turn or
/// relation. Nothing is derived from the marks and no label is computed.
fn stereo_lines(stereo: &StereoView) -> Vec<String> {
    let mut lines = Vec::new();
    for record in &stereo.atoms {
        let line = match &record.configuration {
            AtomConfigurationDto::Tetrahedral { neighbors, turn } => format!(
                "  stereo {}  center  {}  {}",
                record.atom,
                neighbors.join(" "),
                name(turn)
            ),
            AtomConfigurationDto::Unknown { neighbors } => format!(
                "  stereo {}  center  {}  unknown",
                record.atom,
                neighbors.join(" ")
            ),
        };
        lines.push(line);
    }
    for record in &stereo.bonds {
        let line = match &record.configuration {
            BondConfigurationDto::Relative {
                begin_neighbor,
                end_neighbor,
                relation,
            } => format!(
                "  stereo {}  double bond  {begin_neighbor} {end_neighbor}  {}",
                record.bond,
                name(relation)
            ),
            BondConfigurationDto::Unknown {} => {
                format!("  stereo {}  double bond  unknown", record.bond)
            }
        };
        lines.push(line);
    }
    for group in &stereo.groups {
        // The label already carries the interpreted number; say how it was stated, and nothing
        // the group does not have: an absolute group has no number, an omitted one reads as 0.
        let number = match (group.kind, group.stored_number) {
            (StereoGroupKindDto::Absolute, _) => "absolute: no number".to_owned(),
            (_, None) => "number omitted (reads as 0)".to_owned(),
            (_, Some(stored)) => format!("number {stored}"),
        };
        let mut line = format!("  stereo group {}  {}  {number}", group.id, group.label);
        if !group.members.is_empty() {
            line.push_str("  ");
            line.push_str(&group.members.join(" "));
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use chemifree_application::{
        Application, AtomStereoView, BondStereoView, CommandDto, RegistryEntryState, RelationDto,
        TurnDto,
    };
    use chemifree_providers::{FileDocumentRepository, LocalCapabilities};
    use serde_json::json;

    use super::*;

    fn shown(commands: serde_json::Value) -> String {
        document_text(&drawn(commands))
    }

    fn drawn(commands: serde_json::Value) -> DocumentResponse {
        let data = tempfile::tempdir().unwrap();
        let application =
            Application::new(LocalCapabilities, FileDocumentRepository::new(data.path()));
        let id = application
            .create_document(None, Some("Text"))
            .unwrap()
            .document
            .id;
        let commands: Vec<CommandDto> = serde_json::from_value(commands).unwrap();
        application
            .apply_transaction(&id, None, 0, commands)
            .unwrap()
    }

    #[test]
    fn caption_output_keeps_parent_anchor_run_order_and_explicit_script() {
        let text = shown(json!([
            {"op":"add_caption","anchor":{"x":5,"y":7},"alignment":"center","runs":[
                {"text":"H","script":"baseline","font":"serif","size_pt":24.5,"color":"#2A7BCD","underline":true,"outline":true},{"text":"2","script":"subscript","weight":"bold","style":"italic","font":"monospace","color":"#000000"},{"text":"+","script":"superscript","style":"italic","font":"sans-serif"}
            ]},
            {"op":"add_graphic","shape":"line","points":[{"x":0,"y":0},{"x":10,"y":0}]},
            {"op":"group","objects":["s2","s3"]}
        ]));
        let caption: Vec<_> = text
            .lines()
            .filter(|line| line.contains("  caption in "))
            .collect();
        assert_eq!(
            caption,
            [
                r#"  s2  caption in s4 at (5, 7) [center]: baseline/normal/normal/serif/24.5pt/#2A7BCD/underline/outline("H") subscript/bold/italic/monospace/inherit/#000000/none/filled("2") superscript/normal/italic/sans-serif/inherit/inherit/none/filled("+")"#
            ]
        );
    }

    #[test]
    fn caption_output_escapes_unicode_and_quoting_without_changing_stored_text() {
        let original = "한글 e\u{301} \u{202e}\"\\ & <>";
        let response = drawn(json!([
            {"op":"add_caption","anchor":{"x":0,"y":0},"runs":[{"text":original,"script":"baseline"}]}
        ]));
        let text = document_text(&response);
        let caption: Vec<_> = text
            .lines()
            .filter(|line| line.contains("  caption in "))
            .collect();
        assert_eq!(
            caption,
            [
                r#"  s2  caption in page at (0, 0) [left]: baseline/normal/normal/inherit/inherit/inherit/none/filled("\u{d55c}\u{ae00} e\u{301} \u{202e}\"\\ & <>")"#
            ]
        );
        assert!(
            !text.contains('\u{202e}'),
            "terminal output must not contain the user's bidi control"
        );
        assert_eq!(
            serde_json::to_value(response.document).unwrap()["scene"]["objects"][1]["runs"][0]["text"],
            original
        );
    }

    #[test]
    fn data_status_reports_only_the_retained_extra_column_count() {
        let entry = RegistryEntryStatus {
            registration_id: "independent-fixture".into(),
            state: RegistryEntryState::Loaded,
            reason: None,
            retained_extra_columns: Some(2),
        };
        assert_eq!(
            data_entry_text(&entry),
            "independent-fixture: loaded\n  extra source columns retained but not used for prediction: 2"
        );
    }

    #[test]
    fn stated_states_are_shown_and_inferred_hydrogens_are_not() {
        let text = shown(json!([
            {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0},
             "hydrogens": {"mode": "specified", "count": 3}, "radical": "doublet",
             "attachment_points": [1, 2]},
            {"op": "add_atom", "element": "N", "position": {"x": 30, "y": 0},
             "hydrogens": {"mode": "unknown"}, "bond_to": {"atom": "$0", "order": "aromatic"}},
            {"op": "add_atom", "element": "O", "position": {"x": 60, "y": 0}},
            {"op": "add_bond", "begin": "$1", "end": "$2", "order": "dative"}
        ]));
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[1..=3],
            [
                "  a1  C  H3 stated  radical doublet  attachment 1,2  (0, 0)",
                "  a2  N  H unknown  (30, 0)",
                "  a3  O  (60, 0)",
            ],
            "{text}"
        );
        assert_eq!(
            lines[4..=5],
            ["  b1  a1–a2  aromatic", "  b2  a2–a3  dative"]
        );
    }

    #[test]
    fn query_atoms_and_bonds_show_their_expression() {
        let text = shown(json!([
            {"op": "add_atom", "query": {"kind": "list", "elements": ["Cl", "Br", "I"], "negated": true},
             "position": {"x": 0, "y": 0}, "hydrogens": {"mode": "specified", "count": 0}},
            {"op": "add_atom", "query": {"kind": "any"}, "position": {"x": 30, "y": 0},
             "bond_to": {"atom": "$0", "order": "query", "query": {"kind": "list", "orders": ["single", "aromatic"]}}},
            {"op": "add_atom", "element": "C", "position": {"x": 60, "y": 0},
             "bond_to": {"atom": "$1", "order": "query", "query": {"kind": "any"}}}
        ]));
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[1..=2],
            [
                "  a1  query ![Cl,Br,I]  H0 stated  (0, 0)",
                "  a2  query *  (30, 0)",
            ],
            "{text}"
        );
        assert_eq!(
            lines[4..=5],
            [
                "  b1  a1–a2  query single|aromatic",
                "  b2  a2–a3  query any"
            ]
        );
    }
    #[test]
    fn a_marked_bond_and_stated_configurations_are_not_shown_as_plain() {
        // The views carry what a document holding stereo shows; `set_bond_mark` and the
        // configuration commands make such documents, and the application tests send them.
        let mut response = drawn(json!([
            {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}},
            {"op": "add_atom", "element": "C", "position": {"x": 30, "y": 0},
             "bond_to": {"atom": "$0", "order": "single"}},
            {"op": "add_atom", "element": "C", "position": {"x": 60, "y": 0},
             "bond_to": {"atom": "$1", "order": "double"}}
        ]));
        response.document.bonds[0].mark = Some(MarkDto::Wedge {
            narrow: BondEndDto::End,
        });
        response.document.bonds[1].mark = Some(MarkDto::Crossed {});
        response.document.stereo.bonds.push(BondStereoView {
            bond: "b2".into(),
            configuration: BondConfigurationDto::Unknown {},
        });
        let text = document_text(&response);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[4..=6],
            [
                "  b1  a1–a2  single  wedge, narrow end at a2",
                "  b2  a2–a3  double  crossed",
                "  stereo b2  double bond  unknown",
            ],
            "{text}"
        );
    }

    #[test]
    fn a_transaction_that_cleared_stereo_prints_each_note_after_the_drawing() {
        let data = tempfile::tempdir().unwrap();
        let application =
            Application::new(LocalCapabilities, FileDocumentRepository::new(data.path()));
        let id = application.create_document(None, None).unwrap().document.id;
        let setup: Vec<CommandDto> = serde_json::from_value(json!([
            {"op": "add_atom", "element": "C", "position": {"x": 0, "y": 0}},
            {"op": "add_atom", "element": "F", "position": {"x": 0, "y": 30},
             "bond_to": {"atom": "$0", "order": "single"}},
            {"op": "add_atom", "element": "Cl", "position": {"x": 30, "y": 0},
             "bond_to": {"atom": "$0", "order": "single"}},
            {"op": "add_atom", "element": "Br", "position": {"x": -30, "y": 0},
             "bond_to": {"atom": "$0", "order": "single"}},
            {"op": "set_atom_configuration", "atom": "$0", "configuration": {
                "kind": "tetrahedral", "neighbors": ["a2", "a3", "a4", "implicit_hydrogen"],
                "turn": "clockwise"}}
        ]))
        .unwrap();
        application.apply_transaction(&id, None, 0, setup).unwrap();
        let delete: Vec<CommandDto> =
            serde_json::from_value(json!([{"op": "delete_atoms", "atoms": ["a4"]}])).unwrap();
        let response = application.apply_transaction(&id, None, 1, delete).unwrap();
        let text = document_text(&response);
        let lines: Vec<&str> = text.lines().collect();
        let note = "  note  The stereo configuration of atom a1 was cleared because its bonded \
                    neighbors changed. Undoing this edit, while it is still in the history, \
                    brings it back.";
        assert!(
            lines.contains(&note) && !lines.iter().any(|line| line.starts_with("  stereo ")),
            "{text}"
        );
        let read = document_text(&application.document(&id).unwrap());
        assert!(
            !read.contains("  note  "),
            "a later read repeats no note: {read}"
        );
    }

    #[test]
    fn stated_configurations_print_one_line_each_in_canonical_order() {
        let stereo = StereoView {
            atoms: vec![
                AtomStereoView {
                    atom: "a1".into(),
                    configuration: AtomConfigurationDto::Tetrahedral {
                        neighbors: ["a2", "a3", "a4", "implicit_hydrogen"].map(String::from),
                        turn: TurnDto::Anticlockwise,
                    },
                },
                AtomStereoView {
                    atom: "a7".into(),
                    configuration: AtomConfigurationDto::Unknown {
                        neighbors: ["a2", "a8", "a9", "lone_pair"].map(String::from),
                    },
                },
            ],
            bonds: vec![
                BondStereoView {
                    bond: "b5".into(),
                    configuration: BondConfigurationDto::Relative {
                        begin_neighbor: "a3".into(),
                        end_neighbor: "a4".into(),
                        relation: RelationDto::OppositeSides,
                    },
                },
                BondStereoView {
                    bond: "b6".into(),
                    configuration: BondConfigurationDto::Unknown {},
                },
            ],
            groups: Vec::new(),
        };
        assert_eq!(
            stereo_lines(&stereo),
            [
                "  stereo a1  center  a2 a3 a4 implicit_hydrogen  anticlockwise",
                "  stereo a7  center  a2 a8 a9 lone_pair  unknown",
                "  stereo b5  double bond  a3 a4  opposite_sides",
                "  stereo b6  double bond  unknown",
            ]
        );
        assert_eq!(stereo_lines(&StereoView::default()), Vec::<String>::new());
    }

    /// Three stated centers (`a1`, `a5`, `a9`) and one group on each: `or` with no number,
    /// `absolute`, and `and` with the number -2.
    fn grouped() -> StereoView {
        let mut commands = Vec::new();
        for block in 0..3 {
            let (x, first) = (100.0 * f64::from(block), 4 * block);
            commands
                .push(json!({"op": "add_atom", "element": "C", "position": {"x": x, "y": 100.0}}));
            for (dx, dy, element) in [(0.0, -30.0, "F"), (26.0, 15.0, "Cl"), (-26.0, 15.0, "Br")] {
                commands.push(json!({"op": "add_atom", "element": element,
                    "position": {"x": x + dx, "y": 100.0 + dy},
                    "bond_to": {"atom": format!("${first}"), "order": "single"}}));
            }
        }
        for block in 0..3 {
            let first = 4 * block;
            commands.push(
                json!({"op": "set_atom_configuration", "atom": format!("${first}"),
                "configuration": {"kind": "tetrahedral",
                    "neighbors": [format!("${}", first + 1), format!("${}", first + 2),
                                  format!("${}", first + 3), "implicit_hydrogen"],
                    "turn": "clockwise"}}),
            );
        }
        commands.push(
            json!({"op": "create_stereo_group", "kind": "or", "atoms": ["a1"], "number": null}),
        );
        commands.push(json!({"op": "create_stereo_group", "kind": "absolute", "atoms": ["a5"], "number": null}));
        commands.push(
            json!({"op": "create_stereo_group", "kind": "and", "atoms": ["a9"], "number": -2}),
        );
        drawn(json!(commands)).document.stereo
    }

    #[test]
    fn a_group_line_gives_the_label_the_service_built_and_how_the_number_was_stated() {
        let stereo = grouped();
        let lines = stereo_lines(&stereo);
        let line = |index: usize, number: &str, members: &str| {
            let group = &stereo.groups[index];
            format!(
                "  stereo group {}  {}  {number}  {members}",
                group.id, group.label
            )
        };
        assert_eq!(stereo.groups.len(), 3);
        assert_eq!(
            lines[lines.len() - 3..],
            [
                line(0, "number omitted (reads as 0)", "a1"),
                line(1, "absolute: no number", "a5"),
                line(2, "number -2", "a9"),
            ]
        );
    }

    #[test]
    fn a_group_line_without_members_has_no_trailing_space() {
        let mut stereo = grouped();
        stereo.groups[0].members.clear();
        let lines = stereo_lines(&stereo);
        let first_group = lines
            .iter()
            .find(|l| l.contains("stereo group e1"))
            .unwrap();
        assert!(
            first_group.ends_with("number omitted (reads as 0)"),
            "{first_group:?}"
        );
    }

    #[test]
    fn the_settings_are_shown_with_every_document() {
        let text = shown(json!([
            {"op": "update_settings", "bond_length_pt": 42.5, "label_font": "serif",
             "carbon_labels": "all", "display_unit": "mm"}
        ]));
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[lines.len() - 2..],
            [
                "  settings  bond length 42.5 pt · line width 1.2 pt · labels serif 12 pt · \
                 carbon labels all · display unit mm",
                "  undo 1 · redo 0"
            ],
            "{text}"
        );
    }

    #[test]
    fn preferences_show_new_document_settings_and_unimplemented_computation() {
        let data = tempfile::tempdir().unwrap();
        let application =
            Application::new(LocalCapabilities, FileDocumentRepository::new(data.path()));
        let change: PreferencesChange = serde_json::from_value(json!({
            "ui": {"theme": "dark"}, "new_documents": {"line_width_pt": 2}
        }))
        .unwrap();
        let response = application.set_preferences(None, 0, change).unwrap();
        assert_eq!(
            preferences_text(&response),
            "Preferences · revision 1\n\
             \x20 theme dark\n\
             \x20 language system\n\
             \x20 new documents  bond length 30 pt · line width 2 pt · labels sans-serif 12 pt · \
             carbon labels default · display unit pt\n\
             \x20   set: line_width_pt\n\
             \x20 computation.nmr  not implemented (P66)\n\
             \x20 computation.numeric_precision  not implemented (P60)\n\
             \x20 computation.mass_precision  2 display decimal places\n"
        );
    }
}
