#![forbid(unsafe_code)]

mod listener_tls;
mod native_identity_startup;

mod actions;
mod event_evidence;
mod event_timeline;
mod identity_workflow;
mod inspector;
mod memory;
mod model_proposals;
mod ownership;
mod procedure_assessment_postgres;
mod procedure_assessment_sqlite;
mod procedure_assessments;
mod procedure_fixtures;
mod procedure_runtime;
mod rerun_evidence;
mod sync_controls;

use std::fmt::Write as _;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path as FsPath, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{OriginalUri, Path as AxumPath, Query, Request, State};
use axum::http::header::{
    ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN,
    CACHE_CONTROL, VARY,
};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use engram_core::event::{
    decode_and_validate, evidence_object_schema_registration, EventSchemaRegistration,
};
use engram_core::proto::{EventEnvelope, EvidenceReference, PrivacyClass, RetentionClass};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_decision::RepairAvailability;
use engram_hub::evidence::EvidenceCatalogError;
use engram_ledger::{
    AdmissionScope, EdgeLedger, LedgerError, LocalCandidateAppendOutcome, StoredEvent,
};
use engram_mcap_adapter::IndexLimits;
use prost::Message;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::actions::{
    ActionLoopError, CancelProcedureInput, CommitActionInput, CommitActionResponse,
    CommitObservedEffectInput, EvaluateActionInput, EvaluateActionResponse, ExecuteProcedureInput,
    ExecuteProcedureResponse, ProcedureSessionResponse, ReconnectProcedureInput,
};
use crate::event_evidence::{
    valid_local_capability, EventEvidence, EventEvidenceResponse, HubEventEvidence,
};
use crate::event_timeline::{
    EventTimeline, TimelineAmbiguity, TimelineCausalTimeConflict, TimelineError, TimelineQuery,
    MAX_RAW_QUERY_BYTES,
};
use crate::identity_workflow::{IdentityHttpState, PostgresIdentityData, IDENTITY_CAPABILITY_ENV};
use crate::inspector::{InspectorHttpState, PostgresInspectorData};
use crate::memory::{MemoryCompileBody, MemoryCompileError, MemoryStore};
use crate::ownership::{OwnershipStore, OwnershipStoreError, OwnershipTrace};
use crate::procedure_assessment_postgres::PostgresAssessmentError;
use crate::procedure_assessment_sqlite::{SqliteAssessmentError, SqliteAssessmentJournal};
use crate::procedure_assessments::workspace::{
    AssessmentAccessAttempt, AssessmentAccessOperation, AssessmentAccessRecord,
    AssessmentAppendGate, AssessmentHistoryCursor, AssessmentPermit, AssessmentScope,
    AssessmentWorkspace, DraftAccessMechanism, EvidenceReferenceOrigin, EvidenceReferenceStatus,
    WorkspaceError,
};
use crate::procedure_assessments::{
    AppendAssessmentCommand, AssessmentAppend, AssessmentError, AssessmentProvenance,
    EffectRefinement, ProcedureAssessmentRecord, ProcedureOperatorProjection, ProjectionCursor,
    MAX_PROJECTION_REVISION,
};
use crate::procedure_runtime::ProcedureRuntime;
use crate::rerun_evidence::{ExactEvidenceRerunOpener, RerunConfigurationError};
use crate::sync_controls::{
    PostgresSyncControlData, SyncControlHttpState, SYNC_CONTROL_CAPABILITY_ENV,
};

const DEFAULT_LISTEN: &str = "127.0.0.1:8081";
const ASSESSMENT_CAPABILITY_HEADER: &str = "x-engram-assessment-capability";
const EVIDENCE_CAPABILITY_HEADER: &str = "x-engram-evidence-capability";
const EVIDENCE_CAPABILITY_ENV: &str = "ENGRAM_LOCAL_EVIDENCE_CAPABILITY";
const HUB_EVIDENCE_ORIGIN_ENV: &str = "ENGRAM_LOCAL_HUB_EVIDENCE_ORIGIN";
const HUB_EVIDENCE_CAPABILITY_ENV: &str = "ENGRAM_LOCAL_HUB_EVIDENCE_CAPABILITY";
const HUB_EVIDENCE_TIMEOUT_ENV: &str = "ENGRAM_LOCAL_HUB_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS";
const MAX_HUB_EVIDENCE_TIMEOUT_MILLISECONDS: u64 = 300_000;
const TIMELINE_CAPABILITY_HEADER: &str = "x-engram-timeline-capability";
const TIMELINE_CAPABILITY_ENV: &str = "ENGRAM_LOCAL_TIMELINE_CAPABILITY";
const TIMELINE_CURSOR_SECRET_ENV: &str = "ENGRAM_LOCAL_TIMELINE_CURSOR_SECRET";
const TIMELINE_TENANT_ID_ENV: &str = "ENGRAM_LOCAL_TIMELINE_TENANT_ID";
const TIMELINE_SITE_ID_ENV: &str = "ENGRAM_LOCAL_TIMELINE_SITE_ID";
const TIMELINE_PRINCIPAL_ID_ENV: &str = "ENGRAM_LOCAL_TIMELINE_PRINCIPAL_ID";
const TIMELINE_PURPOSE_ENV: &str = "ENGRAM_LOCAL_TIMELINE_PURPOSE";
const TIMELINE_AUTHORIZATION_PROFILE: &str = "engram.local-event-timeline-capability/v1";
const MEMORY_CAPABILITY_ENV: &str = "ENGRAM_LOCAL_MEMORY_CAPABILITY";
const RERUN_EXECUTABLE_ENV: &str = "ENGRAM_RERUN_BIN";
const RERUN_ARTIFACT_ROOT_ENV: &str = "ENGRAM_RERUN_ARTIFACT_ROOT";
const USAGE: &str = "usage: engram-http [--bind <address> --tls-cert <pem> --tls-key <pem> --tls-client-ca <pem> | --dev-insecure-loopback] --database <sqlite-path> [--evidence-root <absolute-directory>] [--evidence-catalog <manifest.json>]";
const SOURCE_POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));

#[derive(Clone)]
struct AppState {
    ledger: Arc<Mutex<EdgeLedger>>,
    source_policy: Arc<SourceAdmissionPolicySnapshot>,
    event_evidence: Option<EventEvidenceBackend>,
    event_timeline: Option<Arc<EventTimeline>>,
    inspector: InspectorHttpState,
    ownership: Option<Arc<OwnershipStore>>,
    memory: Option<Arc<MemoryStore>>,
    procedure_runtime: Arc<ProcedureRuntime>,
    assessment_journal: AssessmentJournal,
    assessment_workspace: Arc<AssessmentWorkspace>,
}

#[derive(Clone)]
enum EventEvidenceBackend {
    Local(Arc<EventEvidence>),
    Hub(Arc<HubEventEvidence>),
}

impl EventEvidenceBackend {
    fn authorize_capability(&self, capability: &str) -> bool {
        match self {
            Self::Local(catalog) => catalog.authorize_capability(capability),
            Self::Hub(client) => client.authorize_capability(capability),
        }
    }
}

#[derive(Clone)]
enum AssessmentJournal {
    Postgres,
    Sqlite(Arc<Mutex<SqliteAssessmentJournal>>),
}

#[derive(Debug)]
struct Config {
    listen: SocketAddr,
    tls: Option<listener_tls::OperatorTls>,
    database: PathBuf,
    evidence_root: Option<PathBuf>,
    evidence_catalog: Option<PathBuf>,
}

#[tokio::main]
async fn main() {
    if let Err(message) = run().await {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_args()?;
    let tls = config
        .tls
        .as_ref()
        .map(listener_tls::OperatorTls::load)
        .transpose()?;
    let event_timeline = local_event_timeline()?.map(Arc::new);
    let source_policy = Arc::new(
        SourceAdmissionPolicySnapshot::compile(SOURCE_POLICY.into())
            .map_err(|_| "local source-policy candidate is invalid".to_owned())?,
    );
    let ledger = EdgeLedger::open_local_candidate(&config.database, source_policy.as_ref())
        .map_err(|_| "ledger open failed".to_owned())?;
    let ownership = OwnershipStore::from_environment()?.map(Arc::new);
    let inspector = local_memory_inspector(ownership.clone()).await?;
    let identity_state = local_identity_workflow(ownership.clone())?;
    let sync_control_state = local_sync_controls(ownership.clone())?;
    let procedure_runtime = Arc::new(ProcedureRuntime::from_environment()?);
    let assessment_journal = AssessmentJournal::from_environment(&config.database)?;
    let assessment_workspace =
        Arc::new(assessment_workspace_from_environment(ownership.as_deref())?);
    let (event_evidence, inspector) = local_event_evidence_and_rerun(&config, inspector).await?;
    let state = AppState {
        ledger: Arc::new(Mutex::new(ledger)),
        source_policy,
        event_evidence,
        event_timeline,
        inspector: inspector.clone(),
        memory: MemoryStore::from_environment(ownership.clone())?.map(Arc::new),
        ownership,
        procedure_runtime,
        assessment_journal,
        assessment_workspace,
    };
    let app = Router::new()
        .route("/healthz", get(health))
        .route("/v1/events:append", post(append_event))
        .route("/v1/events", get(list_events))
        .route(
            "/v1/events/{event_id}/evidence/{reference_ordinal}",
            get(open_event_evidence).post(open_event_in_rerun),
        )
        .route("/v1/ownership:project", post(project_ownership))
        .route("/v1/ownership/{subject_entity_id}", get(get_ownership))
        .route("/v1/memory:compile", post(compile_memory))
        .route(
            "/v1/action-proposals:evaluate",
            post(evaluate_action_proposal),
        )
        .route("/v1/action-outcomes:commit", post(commit_action_outcome))
        .route("/v1/procedure-runs:execute", post(execute_procedure_run))
        .route(
            "/v1/procedure-runs:reconnect",
            post(reconnect_procedure_run),
        )
        .route("/v1/procedure-runs:cancel", post(cancel_procedure_run))
        .route(
            "/v1/procedure-runs:assess",
            post(append_procedure_assessment),
        )
        .route(
            "/v1/procedure-runs/{execution_id}/projection",
            get(latest_procedure_projection),
        )
        .route(
            "/v1/procedure-runs/{execution_id}/assessment-workspace",
            get(procedure_assessment_workspace),
        )
        .with_state(state)
        .merge(inspector::router(inspector))
        .merge(identity_workflow::router(identity_state))
        .merge(sync_controls::router(sync_control_state))
        .fallback(not_found)
        .layer(middleware::from_fn(cors));
    serve_inspector(config.listen, tls, app).await
}

async fn serve_inspector(
    address: SocketAddr,
    tls: Option<axum_server::tls_rustls::RustlsConfig>,
    app: Router,
) -> Result<(), String> {
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|_| "localhost bind failed".to_owned())?;
    println!(
        "listening={}://{}",
        if tls.is_some() { "https" } else { "http" },
        listener
            .local_addr()
            .map_err(|_| "listener address failed")?
    );
    if let Some(tls) = tls {
        return axum_server::from_tcp_rustls(
            listener
                .into_std()
                .map_err(|_| "TLS listener unavailable")?,
            tls,
        )
        .map_err(|_| "TLS listener unavailable")?
        .serve(app.into_make_service())
        .await
        .map_err(|_| "TLS server failed".into());
    }
    axum::serve(listener, app)
        .await
        .map_err(|_| "HTTP server failed".to_owned())
}

impl Config {
    fn from_args() -> Result<Self, String> {
        let mut listen = DEFAULT_LISTEN
            .parse::<SocketAddr>()
            .expect("constant listen address must parse");
        let (mut cert, mut key, mut ca) = (None, None, None);
        let mut dev = false;
        let mut explicit_bind = false;
        let mut database = None;
        let mut evidence_root = None;
        let mut evidence_catalog = None;
        let mut arguments = std::env::args_os().skip(1);
        while let Some(flag) = arguments.next() {
            let flag = flag.into_string().map_err(|_| USAGE.to_owned())?;
            if flag == "--dev-insecure-loopback" {
                dev = true;
                continue;
            }
            let value = arguments.next().ok_or_else(|| USAGE.to_owned())?;
            match flag.as_str() {
                "--tls-cert" => cert = Some(PathBuf::from(value)),
                "--tls-key" => key = Some(PathBuf::from(value)),
                "--tls-client-ca" => ca = Some(PathBuf::from(value)),
                "--listen" | "--bind" => {
                    explicit_bind = flag == "--bind";
                    listen = value
                        .into_string()
                        .map_err(|_| USAGE.to_owned())?
                        .parse()
                        .map_err(|_| "--listen must be a socket address".to_owned())?;
                }
                "--database" | "--db" => database = Some(PathBuf::from(value)),
                "--evidence-root" => evidence_root = Some(PathBuf::from(value)),
                "--evidence-catalog" => evidence_catalog = Some(PathBuf::from(value)),
                _ => return Err(USAGE.to_owned()),
            }
        }
        let tls = match (cert, key, ca) {
            (None, None, None) => None,
            (Some(certificate), Some(private_key), Some(client_ca)) if !dev => {
                Some(listener_tls::OperatorTls {
                    certificate,
                    private_key,
                    client_ca,
                })
            }
            _ => {
                return Err(
                    "TLS requires --tls-cert, --tls-key and --tls-client-ca together".into(),
                )
            }
        };
        if !explicit_bind || tls.is_none() || dev {
            validate_listen(listen)?;
        }

        let database = database.ok_or_else(|| USAGE.to_owned())?;
        if evidence_root
            .as_ref()
            .is_some_and(|root| !root.is_absolute())
        {
            return Err("--evidence-root must be absolute".to_owned());
        }
        if evidence_catalog
            .as_ref()
            .is_some_and(|manifest| !manifest.is_absolute())
        {
            return Err("--evidence-catalog must be absolute".to_owned());
        }
        if evidence_catalog.is_some() && evidence_root.is_none() {
            return Err("--evidence-catalog requires --evidence-root".to_owned());
        }
        Ok(Self {
            listen,
            tls,
            database,
            evidence_root,
            evidence_catalog,
        })
    }
}

fn validate_listen(listen: SocketAddr) -> Result<(), String> {
    if !listen.ip().is_loopback() {
        return Err("--listen must use a literal loopback address".to_owned());
    }
    Ok(())
}

impl AssessmentJournal {
    fn from_environment(database: &FsPath) -> Result<Self, String> {
        match std::env::var("ENGRAM_ASSESSMENT_STORE")
            .unwrap_or_else(|_| "postgres".to_owned())
            .as_str()
        {
            "postgres" => Ok(Self::Postgres),
            "sqlite" => {
                let path = std::env::var_os("ENGRAM_ASSESSMENT_SQLITE_PATH")
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        "ENGRAM_ASSESSMENT_SQLITE_PATH is required when \
                         ENGRAM_ASSESSMENT_STORE=sqlite"
                            .to_owned()
                    })?;
                let path = isolated_assessment_sqlite_path(database, FsPath::new(&path))?;
                SqliteAssessmentJournal::open(path)
                    .map(|journal| Self::Sqlite(Arc::new(Mutex::new(journal))))
                    .map_err(|_| "SQLite assessment journal open failed".to_owned())
            }
            _ => Err("ENGRAM_ASSESSMENT_STORE must be postgres or sqlite".to_owned()),
        }
    }
}

fn isolated_assessment_sqlite_path(
    event_database: &FsPath,
    assessment_database: &FsPath,
) -> Result<PathBuf, String> {
    const VARIABLE: &str = "ENGRAM_ASSESSMENT_SQLITE_PATH";
    if !assessment_database.is_absolute() {
        return Err(format!("{VARIABLE} must be absolute"));
    }
    let event_database = fs::canonicalize(event_database)
        .map_err(|_| "--database could not be resolved after ledger open".to_owned())?;
    let assessment_exists = match fs::symlink_metadata(assessment_database) {
        Ok(_) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => return Err(format!("{VARIABLE} could not be resolved")),
    };
    let resolved_assessment = if assessment_exists {
        fs::canonicalize(assessment_database)
            .map_err(|_| format!("{VARIABLE} could not be resolved"))?
    } else {
        let parent = assessment_database
            .parent()
            .ok_or_else(|| format!("{VARIABLE} must name a file"))?;
        let file_name = assessment_database
            .file_name()
            .ok_or_else(|| format!("{VARIABLE} must name a file"))?;
        fs::canonicalize(parent)
            .map_err(|_| format!("{VARIABLE} parent could not be resolved"))?
            .join(file_name)
    };
    let same_existing_file = assessment_exists
        && files_share_identity(&event_database, assessment_database)
            .map_err(|_| format!("{VARIABLE} identity could not be read"))?;
    if resolved_assessment == event_database || same_existing_file {
        return Err(format!(
            "{VARIABLE} must resolve to a different file from --database"
        ));
    }
    Ok(assessment_database.to_path_buf())
}

#[cfg(unix)]
fn files_share_identity(left: &FsPath, right: &FsPath) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt as _;

    let left = fs::metadata(left)?;
    let right = fs::metadata(right)?;
    Ok(left.dev() == right.dev() && left.ino() == right.ino())
}

#[cfg(not(unix))]
fn files_share_identity(_left: &FsPath, _right: &FsPath) -> std::io::Result<bool> {
    Ok(false)
}

fn assessment_workspace_from_environment(
    ownership: Option<&OwnershipStore>,
) -> Result<AssessmentWorkspace, String> {
    const TOKEN: &str = "ENGRAM_ASSESSMENT_CAPABILITY_TOKEN";
    const POLICY: &str = "ENGRAM_ASSESSMENT_CAPABILITY_POLICY_VERSION";
    const EXPIRES: &str = "ENGRAM_ASSESSMENT_CAPABILITY_EXPIRES_AT";
    const CURSOR_KEY: &str = "ENGRAM_ASSESSMENT_HISTORY_CURSOR_KEY";

    let token = std::env::var(TOKEN).ok();
    let policy_version = std::env::var(POLICY).ok();
    let expires_at = std::env::var(EXPIRES).ok();
    let cursor_secret = std::env::var(CURSOR_KEY).ok();
    let configured = [
        (TOKEN, token.is_some()),
        (POLICY, policy_version.is_some()),
        (EXPIRES, expires_at.is_some()),
        (CURSOR_KEY, cursor_secret.is_some()),
    ];
    if configured.iter().all(|(_, present)| !present) {
        return Ok(AssessmentWorkspace::deny_all([0; 32]));
    }
    let missing = configured
        .iter()
        .filter_map(|(name, present)| (!present).then_some(*name))
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(format!(
            "incomplete assessment capability configuration; missing {}",
            missing.join(", ")
        ));
    }
    let store = ownership.ok_or_else(|| {
        "assessment capability configuration requires complete ownership configuration".to_owned()
    })?;
    let (Some(token), Some(policy_version), Some(expires_at), Some(cursor_secret)) =
        (token, policy_version, expires_at, cursor_secret)
    else {
        unreachable!("presence checked above");
    };
    if token.len() < 32 {
        return Err(format!("{TOKEN} must contain at least 32 UTF-8 bytes"));
    }
    if cursor_secret.len() < 32 {
        return Err(format!("{CURSOR_KEY} must contain at least 32 UTF-8 bytes"));
    }
    let expires_at = DateTime::parse_from_rfc3339(&expires_at)
        .map_err(|_| format!("{EXPIRES} must be an RFC 3339 timestamp"))?
        .with_timezone(&Utc);
    let scope = assessment_scope(store)
        .map_err(|_| "ownership scope is invalid for assessment access".to_owned())?;
    let cursor_key = blake3::derive_key(
        "engram.procedure-assessment.history-cursor-key.v1",
        cursor_secret.as_bytes(),
    );
    AssessmentWorkspace::local_capability(scope, policy_version, &token, expires_at, cursor_key)
        .map_err(|_| "assessment capability configuration is invalid".to_owned())
}

async fn local_memory_inspector(
    ownership: Option<Arc<OwnershipStore>>,
) -> Result<InspectorHttpState, String> {
    let Some(capability) = std::env::var(MEMORY_CAPABILITY_ENV).ok() else {
        if native_identity_startup::configured() {
            return Err(native_identity_startup::unavailable());
        }
        return Ok(InspectorHttpState::disabled());
    };
    let ownership = ownership.ok_or_else(|| {
        format!("{MEMORY_CAPABILITY_ENV} requires the complete ENGRAM_DATABASE_URL and ENGRAM_* scope configuration")
    })?;
    let native = native_identity_startup::load(ownership.clone()).await?;
    let evidence = std::env::var_os(native_identity_startup::EVIDENCE_CAPABILITY);
    if evidence.is_some() && native.is_none() {
        return Err(native_identity_startup::unavailable());
    }
    let data = native.unwrap_or_else(|| PostgresInspectorData::new(ownership));
    let state = InspectorHttpState::enabled(&capability, Arc::new(data)).map_err(str::to_owned)?;
    match evidence {
        None => Ok(state),
        Some(token) => state
            .with_native_evidence_capability(
                &token
                    .into_string()
                    .map_err(|_| native_identity_startup::unavailable())?,
            )
            .map_err(|_| native_identity_startup::unavailable()),
    }
}

fn local_rerun_inspector(
    inspector: InspectorHttpState,
    event_evidence: Option<Arc<EventEvidence>>,
) -> Result<InspectorHttpState, String> {
    let executable = std::env::var_os(RERUN_EXECUTABLE_ENV);
    let artifact_root = std::env::var_os(RERUN_ARTIFACT_ROOT_ENV);
    match (executable, artifact_root) {
        (None, None) => Ok(inspector),
        (Some(_), None) | (None, Some(_)) => Err(format!(
            "{RERUN_EXECUTABLE_ENV} and {RERUN_ARTIFACT_ROOT_ENV} must be configured together"
        )),
        (Some(executable), Some(artifact_root)) => {
            if !inspector.is_enabled() {
                return Err(format!(
                    "Rerun opening requires {MEMORY_CAPABILITY_ENV} and complete scoped PostgreSQL configuration"
                ));
            }
            let event_evidence = event_evidence.ok_or_else(|| {
                format!("Rerun opening requires --evidence-catalog and {EVIDENCE_CAPABILITY_ENV}")
            })?;
            let opener = ExactEvidenceRerunOpener::new(
                executable,
                PathBuf::from(artifact_root),
                event_evidence,
            )
            .map_err(|error| match error {
                RerunConfigurationError::InvalidExecutable => {
                    format!("{RERUN_EXECUTABLE_ENV} must name a trusted absolute executable")
                }
                RerunConfigurationError::InvalidArtifactRoot => format!(
                    "{RERUN_ARTIFACT_ROOT_ENV} must name an existing absolute mode-0700 directory"
                ),
            })?;
            Ok(inspector.with_rerun_opener(Arc::new(opener)))
        }
    }
}

async fn local_event_evidence_and_rerun(
    config: &Config,
    inspector: InspectorHttpState,
) -> Result<(Option<EventEvidenceBackend>, InspectorHttpState), String> {
    let local_backend = match (
        config.evidence_catalog.as_deref(),
        config.evidence_root.as_deref(),
    ) {
        (Some(manifest), Some(root)) => Some((manifest, root)),
        (Some(_), None) => return Err("--evidence-catalog requires --evidence-root".to_owned()),
        (None, _) => None,
    };
    let browser_capability = std::env::var(EVIDENCE_CAPABILITY_ENV).ok();
    let hub_origin = std::env::var(HUB_EVIDENCE_ORIGIN_ENV).ok();
    let hub_capability = std::env::var(HUB_EVIDENCE_CAPABILITY_ENV).ok();
    let hub_timeout = std::env::var(HUB_EVIDENCE_TIMEOUT_ENV).ok();
    if ![
        hub_origin.is_some(),
        hub_capability.is_some(),
        hub_timeout.is_some(),
    ]
    .into_iter()
    .all(|present| present == hub_origin.is_some())
    {
        return Err(format!(
            "{HUB_EVIDENCE_ORIGIN_ENV}, {HUB_EVIDENCE_CAPABILITY_ENV}, and {HUB_EVIDENCE_TIMEOUT_ENV} must be configured together"
        ));
    }
    if local_backend.is_some() && hub_origin.is_some() {
        return Err("local and Hub evidence backends are mutually exclusive".to_owned());
    }
    let backend_configured = local_backend.is_some() || hub_origin.is_some();
    if !backend_configured && browser_capability.is_some() {
        return Err(format!(
            "{EVIDENCE_CAPABILITY_ENV} requires one configured evidence backend"
        ));
    }
    if backend_configured && browser_capability.is_none() {
        return Err(format!(
            "the configured evidence backend requires {EVIDENCE_CAPABILITY_ENV}"
        ));
    }
    if browser_capability
        .as_deref()
        .is_some_and(|capability| !valid_local_capability(capability))
    {
        return Err(format!(
            "{EVIDENCE_CAPABILITY_ENV} must be 32 to 256 printable ASCII bytes without spaces"
        ));
    }
    let (event_evidence, local_catalog) = match (
        local_backend,
        browser_capability.as_deref(),
        hub_origin.as_deref(),
        hub_capability.as_deref(),
        hub_timeout.as_deref(),
    ) {
        (Some((manifest, root)), Some(capability), None, None, None) => {
            let catalog =
                EventEvidence::load(manifest, root, prototype_evidence_limits(), capability)
                    .await?;
            (
                Some(EventEvidenceBackend::Local(Arc::clone(&catalog))),
                Some(catalog),
            )
        }
        (None, Some(browser_capability), Some(origin), Some(hub_capability), Some(timeout)) => (
            Some(EventEvidenceBackend::Hub(HubEventEvidence::new(
                origin,
                browser_capability,
                hub_capability,
                hub_evidence_timeout(timeout)?,
            )?)),
            None,
        ),
        (None, None, None, None, None) => (None, None),
        _ => unreachable!("evidence configuration is complete, exclusive, or absent"),
    };
    let inspector = local_catalog
        .as_ref()
        .map_or(inspector.clone(), |evidence| {
            let evidence = Arc::clone(evidence);
            inspector.with_rerun_authorizer(Arc::new(move |capability| {
                evidence.authorize_capability(capability)
            }))
        });
    let inspector = local_rerun_inspector(inspector, local_catalog)?;
    Ok((event_evidence, inspector))
}

fn hub_evidence_timeout(value: &str) -> Result<Duration, String> {
    let milliseconds = value
        .parse::<u64>()
        .ok()
        .filter(|milliseconds| milliseconds.to_string() == value)
        .filter(|milliseconds| (1..=MAX_HUB_EVIDENCE_TIMEOUT_MILLISECONDS).contains(milliseconds))
        .ok_or_else(|| {
            format!(
                "{HUB_EVIDENCE_TIMEOUT_ENV} must be a canonical integer from 1 to {MAX_HUB_EVIDENCE_TIMEOUT_MILLISECONDS}"
            )
        })?;
    Ok(Duration::from_millis(milliseconds))
}

fn local_identity_workflow(
    ownership: Option<Arc<OwnershipStore>>,
) -> Result<IdentityHttpState, String> {
    let capability = std::env::var(IDENTITY_CAPABILITY_ENV).ok();
    identity_workflow_state(capability.as_deref(), ownership)
}

fn local_sync_controls(
    ownership: Option<Arc<OwnershipStore>>,
) -> Result<SyncControlHttpState, String> {
    let capability = std::env::var(SYNC_CONTROL_CAPABILITY_ENV).ok();
    let memory_capability = std::env::var(MEMORY_CAPABILITY_ENV).ok();
    sync_control_state(
        capability.as_deref(),
        memory_capability.as_deref(),
        ownership,
    )
}

fn sync_control_state(
    capability: Option<&str>,
    memory_capability: Option<&str>,
    ownership: Option<Arc<OwnershipStore>>,
) -> Result<SyncControlHttpState, String> {
    match capability {
        None => Ok(SyncControlHttpState::disabled()),
        Some(capability) => {
            SyncControlHttpState::validate_capability(capability)
                .map_err(|message| format!("{SYNC_CONTROL_CAPABILITY_ENV}: {message}"))?;
            if memory_capability == Some(capability) {
                return Err(format!(
                    "{SYNC_CONTROL_CAPABILITY_ENV} must differ from {MEMORY_CAPABILITY_ENV}"
                ));
            }
            let ownership = ownership.ok_or_else(|| {
                format!(
                    "{SYNC_CONTROL_CAPABILITY_ENV} requires the complete ENGRAM_DATABASE_URL and ENGRAM_* scope configuration"
                )
            })?;
            let data = PostgresSyncControlData::new(&ownership);
            SyncControlHttpState::enabled(capability, Arc::new(data))
                .map_err(|message| format!("{SYNC_CONTROL_CAPABILITY_ENV}: {message}"))
        }
    }
}

fn identity_workflow_state(
    capability: Option<&str>,
    ownership: Option<Arc<OwnershipStore>>,
) -> Result<IdentityHttpState, String> {
    match capability {
        None => Ok(IdentityHttpState::disabled()),
        Some(capability) => {
            IdentityHttpState::validate_capability(capability)
                .map_err(|message| format!("{IDENTITY_CAPABILITY_ENV}: {message}"))?;
            let ownership = ownership.ok_or_else(|| {
                format!(
                    "{IDENTITY_CAPABILITY_ENV} requires the complete ENGRAM_DATABASE_URL and ENGRAM_* scope configuration"
                )
            })?;
            let data = PostgresIdentityData::new(&ownership).map_err(str::to_owned)?;
            IdentityHttpState::enabled(capability, Arc::new(data))
                .map_err(|message| format!("{IDENTITY_CAPABILITY_ENV}: {message}"))
        }
    }
}

fn local_event_timeline() -> Result<Option<EventTimeline>, String> {
    let capability = std::env::var(TIMELINE_CAPABILITY_ENV).ok();
    let cursor_secret = std::env::var(TIMELINE_CURSOR_SECRET_ENV).ok();
    let tenant_id = std::env::var(TIMELINE_TENANT_ID_ENV).ok();
    let site_id = std::env::var(TIMELINE_SITE_ID_ENV).ok();
    let principal_id = std::env::var(TIMELINE_PRINCIPAL_ID_ENV).ok();
    let purpose = std::env::var(TIMELINE_PURPOSE_ENV).ok();
    match (
        capability,
        cursor_secret,
        tenant_id,
        site_id,
        principal_id,
        purpose,
    ) {
        (None, None, None, None, None, None) => Ok(None),
        (
            Some(capability),
            Some(cursor_secret),
            Some(tenant_id),
            Some(site_id),
            Some(principal_id),
            Some(purpose),
        ) => EventTimeline::new(
            &capability,
            &cursor_secret,
            &tenant_id,
            &site_id,
            &principal_id,
            &purpose,
        )
        .map(Some)
        .map_err(str::to_owned),
        _ => Err("all six ENGRAM_LOCAL_TIMELINE_* settings must be configured together".to_owned()),
    }
}

fn assessment_scope(store: &OwnershipStore) -> Result<AssessmentScope, WorkspaceError> {
    AssessmentScope::new(
        store.context().tenant_id,
        store.context().site_id,
        store.context().actor_id,
        store.context().purpose.to_string(),
    )
}

async fn cors(request: Request, next: Next) -> Response {
    let private_timeline = request.uri().path() == "/v1/events";
    let private_evidence = request.uri().path().starts_with("/v1/events/")
        && request.uri().path().contains("/evidence/");
    let private_memory = matches!(
        request.uri().path(),
        "/v1/entities" | "/v1/robots" | "/v1/sync" | "/v2/sync"
    ) || [
        "/v1/entities/",
        "/v1/claims/",
        "/v1/beliefs/",
        "/v1/model-proposals/",
        "/v1/homewalk/imports/",
        "/v1/robots/",
        "/v1/sync/",
    ]
    .iter()
    .any(|prefix| request.uri().path().starts_with(prefix))
        || is_exact_event_detail_path(request.uri().path());
    let private_sync_control = request
        .uri()
        .path()
        .strip_prefix("/v1/sync/")
        .is_some_and(|suffix| suffix.ends_with(":pause-evidence"));
    let private_identity = request.uri().path().starts_with("/v1/identity-hypotheses/")
        || request.uri().path().starts_with("/v1/entity-merges/");
    let mut response = if request.method() == Method::OPTIONS {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(request).await
    };
    let headers = response.headers_mut();
    headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    headers.insert(
        ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    headers.insert(
        ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static(
            "Content-Type, Idempotency-Key, X-Engram-Assessment-Capability, X-Engram-Evidence-Capability, X-Engram-Timeline-Capability, X-Engram-Memory-Capability, X-Engram-Identity-Capability, X-Engram-Sync-Control-Capability",
        ),
    );
    if private_sync_control {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(
            VARY,
            HeaderValue::from_static("X-Engram-Sync-Control-Capability"),
        );
    } else if private_identity {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(
            VARY,
            HeaderValue::from_static("X-Engram-Identity-Capability"),
        );
    } else if private_memory {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(VARY, HeaderValue::from_static("X-Engram-Memory-Capability"));
    } else if private_timeline {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(
            VARY,
            HeaderValue::from_static("X-Engram-Timeline-Capability"),
        );
    } else if private_evidence {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(
            VARY,
            HeaderValue::from_static("X-Engram-Evidence-Capability"),
        );
    }
    response
}

fn is_exact_event_detail_path(path: &str) -> bool {
    path.strip_prefix("/v1/events/")
        .is_some_and(|event_id| !event_id.is_empty() && !event_id.contains('/'))
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn append_event(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<AppendResponse>, ApiError> {
    let validated = decode_and_validate(&body, registry().as_slice())
        .map_err(|error| validation_error(&error))?;
    let matched = state
        .source_policy
        .evaluate(validated)
        .map_err(|_| ApiError::invalid("event failed source-policy admission"))?;

    let event = matched.event();
    let _source_sequence = event.source_sequence.ok_or_else(|| {
        ApiError::invalid("prototype append accepts robot events with source_sequence")
    })?;
    if event.robot_id.is_empty() || event.robot_boot_id.is_empty() {
        return Err(ApiError::invalid(
            "prototype append accepts robot-scoped events only",
        ));
    }
    let mut ledger = state
        .ledger
        .lock()
        .map_err(|_| ApiError::internal("ledger lock failed"))?;
    let outcome = ledger
        .append_local_candidate(matched)
        .map_err(|error| ledger_error(&error))?;
    Ok(Json(AppendResponse {
        admission_scope: AdmissionScope::LocalDevelopmentOnly.as_str(),
        status: match outcome {
            LocalCandidateAppendOutcome::Accepted(_) => "ACCEPTED",
            LocalCandidateAppendOutcome::Duplicate(_) => "DUPLICATE",
        },
    }))
}

async fn list_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<EventsResponse>, ApiError> {
    let timeline = state
        .event_timeline
        .clone()
        .ok_or_else(ApiError::timeline_not_configured)?;
    let capability = timeline_capability(&headers)?;
    if !timeline.authorize_capability(capability) {
        return Err(ApiError::timeline_access_denied());
    }
    if uri
        .query()
        .is_some_and(|query| query.len() > MAX_RAW_QUERY_BYTES)
    {
        return Err(ApiError::invalid(
            "event query exceeds the local size limit",
        ));
    }
    let Query(query) = Query::<EventsQuery>::try_from_uri(&uri)
        .map_err(|_| ApiError::invalid("invalid event query"))?;
    let query = TimelineQuery::parse(
        &query.robot_id,
        &query.boot_id,
        query.mode.as_deref(),
        query.event_type.as_deref(),
        query.from_ns.as_deref(),
        query.through_ns.as_deref(),
        query.page_cursor.as_deref(),
    )
    .map_err(timeline_error)?;
    let configuration_id = timeline.configuration_id().to_owned();
    let ledger = Arc::clone(&state.ledger);
    let page = tokio::task::spawn_blocking(move || {
        let ledger = ledger
            .lock()
            .map_err(|_| TimelineError::LedgerUnavailable)?;
        timeline.page(&ledger, &query)
    })
    .await
    .map_err(|_| ApiError::internal("event timeline worker failed"))?
    .map_err(timeline_error)?;
    let events = page
        .events
        .iter()
        .map(EventJson::decode)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(EventsResponse {
        authority_evaluated: false,
        authorization_profile: TIMELINE_AUTHORIZATION_PROFILE,
        scope_configuration_id: configuration_id,
        profile: page.profile,
        mode: page.mode,
        events,
        ambiguities: page.ambiguities,
        causal_time_conflicts: page.causal_time_conflicts,
        next_page_cursor: page.next_page_cursor,
    }))
}

async fn open_event_evidence(
    State(state): State<AppState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    AxumPath((event_id, reference_ordinal)): AxumPath<(String, String)>,
) -> Result<Json<EventEvidenceResponse>, ApiError> {
    let backend = state
        .event_evidence
        .as_ref()
        .ok_or_else(ApiError::evidence_not_configured)?;
    let capability = evidence_capability(&headers)?;
    if !backend.authorize_capability(capability) {
        return Err(ApiError::evidence_access_denied());
    }
    if uri.query().is_some() {
        return Err(ApiError::invalid(
            "exact event evidence requests must not contain a query",
        ));
    }
    let event_id = parse_uuid(&event_id)?;
    if reference_ordinal.is_empty()
        || (reference_ordinal.len() > 1 && reference_ordinal.starts_with('0'))
    {
        return Err(ApiError::invalid(
            "reference ordinal must be a canonical uint8 decimal string",
        ));
    }
    let reference_ordinal = reference_ordinal.parse::<u8>().map_err(|_| {
        ApiError::invalid("reference ordinal must be a canonical uint8 decimal string")
    })?;
    let response = match backend {
        EventEvidenceBackend::Local(catalog) => {
            let stored = {
                let ledger = state
                    .ledger
                    .lock()
                    .map_err(|_| ApiError::internal("ledger lock failed"))?;
                ledger
                    .read_event(&event_id)
                    .map_err(|_| ApiError::internal("ledger read failed"))?
            }
            .ok_or_else(ApiError::evidence_unavailable)?;
            let event = EventEnvelope::decode(stored.protobuf.as_slice())
                .map_err(|_| ApiError::internal("stored event Protobuf is corrupt"))?;
            catalog
                .open(
                    stored.protobuf.as_slice(),
                    &event,
                    usize::from(reference_ordinal),
                )
                .await
        }
        EventEvidenceBackend::Hub(client) => {
            client
                .open(Uuid::from_bytes(event_id), reference_ordinal)
                .await
        }
    };
    response.map(Json).map_err(event_evidence_error)
}

async fn open_event_in_rerun(
    State(state): State<AppState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    request: Request,
) -> Response {
    inspector::open_event_in_rerun_response(state.inspector, headers, uri, request.into_body())
        .await
}

async fn project_ownership(
    State(state): State<AppState>,
    body: Result<Json<OwnershipProjectRequest>, JsonRejection>,
) -> Result<Json<OwnershipTrace>, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::invalid("invalid ownership projection JSON"))?;
    let subject_entity_id = Uuid::from_bytes(parse_uuid(&body.subject_entity_id)?);
    let world_at = ownership::parse_world_at(&body.world_at)
        .ok_or_else(|| ApiError::invalid("world_at must be an in-range RFC3339 timestamp"))?;
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::ownership_not_configured)?;
    store
        .project(subject_entity_id, world_at)
        .await
        .map_err(ownership_error)?
        .map(Json)
        .ok_or_else(ApiError::ownership_not_found)
}

async fn get_ownership(
    State(state): State<AppState>,
    AxumPath(subject_entity_id): AxumPath<String>,
) -> Result<Json<OwnershipTrace>, ApiError> {
    let subject_entity_id = Uuid::from_bytes(parse_uuid(&subject_entity_id)?);
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::ownership_not_configured)?;
    store
        .get(subject_entity_id)
        .await
        .map_err(ownership_error)?
        .map(Json)
        .ok_or_else(ApiError::ownership_not_found)
}

async fn compile_memory(
    State(state): State<AppState>,
    body: Result<Json<MemoryCompileBody>, JsonRejection>,
) -> Result<Json<engram_compiler::CompiledMemory>, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::invalid("invalid memory compilation JSON"))?;
    let store = state
        .memory
        .as_deref()
        .ok_or_else(ApiError::memory_not_configured)?;
    store.compile(body).await.map(Json).map_err(memory_error)
}

async fn evaluate_action_proposal(
    State(state): State<AppState>,
    body: Result<Json<EvaluateActionBody>, JsonRejection>,
) -> Result<Json<EvaluateActionResponse>, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::invalid("invalid action evaluation JSON"))?;
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::action_loop_not_configured)?;
    actions::evaluate_action(
        store,
        state.procedure_runtime.as_ref(),
        EvaluateActionInput {
            subject_entity_id: Uuid::from_bytes(parse_uuid(&body.subject_entity_id)?),
            intended_recipient_id: Uuid::from_bytes(parse_uuid(&body.intended_recipient_id)?),
            action: body.action,
            robot_id: body.robot_id,
            repairs: RepairAvailability {
                inspect: body.repairs.inspect,
                ask_authorized_person: body.repairs.ask_authorized_person,
            },
        },
    )
    .await
    .map_err(action_loop_error)?
    .map(Json)
    .ok_or_else(ApiError::action_loop_not_found)
}

async fn commit_action_outcome(
    State(state): State<AppState>,
    body: Result<Json<CommitActionBody>, JsonRejection>,
) -> Result<Json<CommitActionResponse>, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::invalid("invalid action outcome JSON"))?;
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::action_loop_not_configured)?;
    let started_at = actions::parse_action_time(&body.started_at).ok_or_else(|| {
        ApiError::invalid("started_at must be an RFC3339 whole-millisecond timestamp")
    })?;
    let ended_at = body
        .ended_at
        .as_deref()
        .map(|value| {
            actions::parse_action_time(value).ok_or_else(|| {
                ApiError::invalid("ended_at must be an RFC3339 whole-millisecond timestamp")
            })
        })
        .transpose()?;
    let status = actions::parse_outcome_status(&body.status)
        .ok_or_else(|| ApiError::invalid("status is not a supported action outcome status"))?;
    let observed_effects = body
        .observed_effects
        .into_iter()
        .map(|effect| {
            Ok(CommitObservedEffectInput {
                effect_type: effect.effect_type,
                resource_id: Uuid::from_bytes(parse_uuid(&effect.resource_id)?),
                observed_value: effect.observed_value,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    actions::commit_action(
        store,
        CommitActionInput {
            proposal_id: Uuid::from_bytes(parse_uuid(&body.proposal_id)?),
            decision_id: Uuid::from_bytes(parse_uuid(&body.decision_id)?),
            started_at,
            ended_at,
            status,
            observed_effects,
        },
    )
    .await
    .map_err(action_loop_error)?
    .map(Json)
    .ok_or_else(ApiError::action_loop_not_found)
}

async fn execute_procedure_run(
    State(state): State<AppState>,
    body: Result<Json<ExecuteProcedureBody>, JsonRejection>,
) -> Result<Json<ExecuteProcedureResponse>, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::invalid("invalid procedure execution JSON"))?;
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::action_loop_not_configured)?;
    Box::pin(actions::execute_procedure(
        store,
        state.procedure_runtime.as_ref(),
        ExecuteProcedureInput {
            proposal_id: Uuid::from_bytes(parse_uuid(&body.proposal_id)?),
            decision_id: Uuid::from_bytes(parse_uuid(&body.decision_id)?),
            robot_id: body.robot_id,
            idempotency_key: body.idempotency_key,
        },
    ))
    .await
    .map_err(action_loop_error)?
    .map(Json)
    .ok_or_else(ApiError::action_loop_not_found)
}

async fn reconnect_procedure_run(
    State(state): State<AppState>,
    body: Result<Json<ReconnectProcedureBody>, JsonRejection>,
) -> Result<Json<ProcedureSessionResponse>, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::invalid("invalid procedure reconnection JSON"))?;
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::action_loop_not_configured)?;
    Box::pin(actions::reconnect_procedure(
        store,
        state.procedure_runtime.as_ref(),
        ReconnectProcedureInput {
            execution_id: Uuid::from_bytes(parse_uuid(&body.execution_id)?),
            after_cursor: parse_procedure_cursor(&body.after_cursor)?,
        },
    ))
    .await
    .map_err(action_loop_error)?
    .map(Json)
    .ok_or_else(ApiError::procedure_execution_not_found)
}

async fn cancel_procedure_run(
    State(state): State<AppState>,
    body: Result<Json<CancelProcedureBody>, JsonRejection>,
) -> Result<Json<ProcedureSessionResponse>, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::invalid("invalid procedure cancellation JSON"))?;
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::action_loop_not_configured)?;
    actions::cancel_procedure(
        store,
        state.procedure_runtime.as_ref(),
        CancelProcedureInput {
            execution_id: Uuid::from_bytes(parse_uuid(&body.execution_id)?),
            cancel_request_id: Uuid::from_bytes(parse_uuid(&body.cancel_request_id)?),
            reason: body.reason,
        },
    )
    .await
    .map_err(action_loop_error)?
    .map(Json)
    .ok_or_else(ApiError::procedure_execution_not_found)
}

async fn append_procedure_assessment(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<AppendProcedureAssessmentBody>, JsonRejection>,
) -> Result<Json<ProcedureAssessmentResponse>, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::invalid("invalid procedure assessment JSON"))?;
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::action_loop_not_configured)?;
    validate_projection_hash(&body.based_on.projection_hash)?;
    if body.based_on.revision > MAX_PROJECTION_REVISION {
        return Err(ApiError::invalid(
            "based_on.revision exceeds the exact supported projection range",
        ));
    }
    validate_assessment_gate_hash(&body.assessment_gate_hash)?;
    let command = AppendAssessmentCommand {
        assessment_id: Uuid::from_bytes(parse_uuid(&body.assessment_id)?),
        execution_id: Uuid::from_bytes(parse_uuid(&body.execution_id)?),
        based_on: body.based_on,
        effect_refinements: body.effect_refinements,
    };
    let execution_id = command.execution_id;
    let capability = assessment_capability(&headers)?;
    let permit = assessment_permit(
        state.assessment_workspace.as_ref(),
        store,
        execution_id,
        AssessmentAccessOperation::Append,
        capability,
        Utc::now(),
    )?;
    let (outcome, access_receipt, latest) = match &state.assessment_journal {
        AssessmentJournal::Postgres => {
            let result = procedure_assessment_postgres::append(
                store,
                state.assessment_workspace.as_ref(),
                &command,
                permit,
                &body.assessment_gate_hash,
            )
            .await
            .map_err(|error| procedure_assessment_error(error, execution_id))?
            .ok_or_else(ApiError::procedure_execution_not_found)?;
            let latest = ProcedureProjectionResponse {
                execution_id,
                cursor: result.latest.cursor,
                latest_assessment: result.latest.records.last().cloned(),
                current_projection: result.latest.current,
            };
            (result.outcome, result.access_record, latest)
        }
        AssessmentJournal::Sqlite(journal) => {
            let revision_zero = procedure_assessment_postgres::revision_zero(store, execution_id)
                .await
                .map_err(|error| procedure_assessment_error(error, execution_id))?
                .ok_or_else(ApiError::procedure_execution_not_found)?;
            let provenance = AssessmentProvenance {
                actor_id: store.context().actor_id,
                projector_id: "engram-http/procedure-assessment".to_owned(),
                projector_version: "draft-1".to_owned(),
                recorded_at: Utc::now(),
            };
            let outcome = journal
                .lock()
                .map_err(|_| ApiError::internal("SQLite assessment journal lock failed"))?
                .append(
                    &revision_zero,
                    &command,
                    &provenance,
                    state.assessment_workspace.as_ref(),
                    &permit,
                    &body.assessment_gate_hash,
                )
                .map_err(|error| sqlite_assessment_error(error, execution_id))?;
            let latest = ProcedureProjectionResponse {
                execution_id,
                cursor: outcome.latest.cursor,
                latest_assessment: outcome.latest.records.last().cloned(),
                current_projection: outcome.latest.current,
            };
            (outcome.outcome, outcome.access_record, latest)
        }
    };
    let (replayed, assessment) = match outcome {
        AssessmentAppend::Appended(record) => (false, record),
        AssessmentAppend::Replayed(record) => (true, record),
    };
    Ok(Json(ProcedureAssessmentResponse {
        execution_id,
        replayed,
        assessment,
        access_receipt,
        latest,
    }))
}

async fn latest_procedure_projection(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(execution_id): AxumPath<String>,
) -> Result<Response, ApiError> {
    let execution_id = Uuid::from_bytes(parse_uuid(&execution_id)?);
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::action_loop_not_configured)?;
    let capability = assessment_capability(&headers)?;
    let permit = assessment_permit(
        state.assessment_workspace.as_ref(),
        store,
        execution_id,
        AssessmentAccessOperation::ReadLatest,
        capability,
        Utc::now(),
    )?;
    let response = match &state.assessment_journal {
        AssessmentJournal::Postgres => {
            let snapshot = procedure_assessment_postgres::latest(
                store,
                state.assessment_workspace.as_ref(),
                &permit,
                execution_id,
            )
            .await
            .map_err(|error| procedure_assessment_error(error, execution_id))?
            .ok_or_else(ApiError::procedure_execution_not_found)?;
            ProcedureProjectionResponse {
                execution_id,
                cursor: snapshot.cursor,
                latest_assessment: snapshot.records.last().cloned(),
                current_projection: snapshot.current,
            }
        }
        AssessmentJournal::Sqlite(journal) => {
            let revision_zero = procedure_assessment_postgres::revision_zero(store, execution_id)
                .await
                .map_err(|error| procedure_assessment_error(error, execution_id))?
                .ok_or_else(ApiError::procedure_execution_not_found)?;
            let journal = journal
                .lock()
                .map_err(|_| ApiError::internal("SQLite assessment journal lock failed"))?;
            let snapshot = journal
                .snapshot(
                    execution_id,
                    &revision_zero,
                    state.assessment_workspace.as_ref(),
                    &permit,
                )
                .map_err(|error| sqlite_assessment_error(error, execution_id))?;
            ProcedureProjectionResponse {
                execution_id,
                cursor: snapshot.cursor,
                latest_assessment: snapshot.records.last().cloned(),
                current_projection: snapshot.current,
            }
        }
    };
    Ok(private_assessment_response(response))
}

async fn procedure_assessment_workspace(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(execution_id): AxumPath<String>,
    query: Result<Query<AssessmentWorkspaceQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let execution_id = Uuid::from_bytes(parse_uuid(&execution_id)?);
    let Query(query) = query.map_err(|_| ApiError::invalid("invalid assessment history query"))?;
    let store = state
        .ownership
        .as_deref()
        .ok_or_else(ApiError::action_loop_not_configured)?;
    let capability = assessment_capability(&headers)?;
    let evaluated_at = Utc::now();
    let history_permit = assessment_permit(
        state.assessment_workspace.as_ref(),
        store,
        execution_id,
        AssessmentAccessOperation::ReadHistory,
        capability,
        evaluated_at,
    )?;
    let gate_permit = assessment_permit(
        state.assessment_workspace.as_ref(),
        store,
        execution_id,
        AssessmentAccessOperation::ReadLatest,
        capability,
        evaluated_at,
    )?;
    let provenance_permit = assessment_permit(
        state.assessment_workspace.as_ref(),
        store,
        execution_id,
        AssessmentAccessOperation::ReadEvidenceProvenance,
        capability,
        evaluated_at,
    )?;
    let AssessmentHistory {
        terminal_receipt,
        revision_zero,
        records,
        access_records,
    } = load_assessment_history(&state, store, &history_permit, execution_id).await?;
    if records.len() != access_records.len() {
        return Err(ApiError::internal(
            "procedure assessment access history is misaligned",
        ));
    }
    let cursor = query.page_cursor.map(AssessmentHistoryCursor);
    let page = state
        .assessment_workspace
        .history_page(
            &history_permit,
            &revision_zero,
            &records,
            cursor.as_ref(),
            evaluated_at,
        )
        .map_err(workspace_error)?;
    let frozen_records = records_at_snapshot(&records, page.snapshot.revision)?;
    let current_projection =
        projection_at_snapshot(execution_id, &revision_zero, frozen_records, &page.snapshot)?;
    let append_gate = state
        .assessment_workspace
        .append_gate(&gate_permit, &page.snapshot, &revision_zero)
        .map_err(workspace_error)?;
    let evidence_references = state
        .assessment_workspace
        .evidence_provenance_all(&provenance_permit, &revision_zero, frozen_records)
        .map_err(workspace_error)?
        .into_iter()
        .map(AssessmentEvidenceReferenceResponse::from)
        .collect();
    let history_items = assessment_history_items(page.records, &records, &access_records)?;
    Ok(private_assessment_response(
        ProcedureAssessmentWorkspaceResponse {
            execution_id,
            terminal_receipt,
            snapshot: ProcedureAssessmentWorkspaceSnapshot {
                cursor: page.snapshot.clone(),
                current_projection,
            },
            append_gate: ProcedureAssessmentAppendGateResponse::from(append_gate),
            history: ProcedureAssessmentHistoryResponse {
                snapshot_cursor: page.snapshot,
                items: history_items,
                next_page_cursor: page.next_cursor.map(|cursor| cursor.0),
            },
            evidence_references,
        },
    ))
}

fn assessment_history_items(
    page_records: Vec<ProcedureAssessmentRecord>,
    records: &[ProcedureAssessmentRecord],
    access_records: &[Option<AssessmentAccessRecord>],
) -> Result<Vec<ProcedureAssessmentHistoryItem>, ApiError> {
    page_records
        .into_iter()
        .map(|assessment| {
            let index = usize::try_from(assessment.revision - 1)
                .map_err(|_| ApiError::internal("assessment revision cannot be indexed"))?;
            let stored = records
                .get(index)
                .ok_or_else(|| ApiError::internal("assessment history is incomplete"))?;
            if stored.assessment_id != assessment.assessment_id {
                return Err(ApiError::internal("assessment history order is invalid"));
            }
            Ok(ProcedureAssessmentHistoryItem {
                assessment,
                access_receipt: access_records[index].clone(),
            })
        })
        .collect()
}

struct AssessmentHistory {
    terminal_receipt: serde_json::Value,
    revision_zero: ProcedureOperatorProjection,
    records: Vec<ProcedureAssessmentRecord>,
    access_records: Vec<Option<AssessmentAccessRecord>>,
}

async fn load_assessment_history(
    state: &AppState,
    store: &OwnershipStore,
    permit: &AssessmentPermit,
    execution_id: Uuid,
) -> Result<AssessmentHistory, ApiError> {
    match &state.assessment_journal {
        AssessmentJournal::Postgres => {
            let snapshot = procedure_assessment_postgres::latest(
                store,
                state.assessment_workspace.as_ref(),
                permit,
                execution_id,
            )
            .await
            .map_err(|error| procedure_assessment_error(error, execution_id))?
            .ok_or_else(ApiError::procedure_execution_not_found)?;
            Ok(AssessmentHistory {
                terminal_receipt: snapshot.terminal_receipt,
                revision_zero: snapshot.revision_zero,
                records: snapshot.records,
                access_records: snapshot.access_records,
            })
        }
        AssessmentJournal::Sqlite(journal) => {
            let (terminal_receipt, revision_zero) =
                procedure_assessment_postgres::terminal(store, execution_id)
                    .await
                    .map_err(|error| procedure_assessment_error(error, execution_id))?
                    .ok_or_else(ApiError::procedure_execution_not_found)?;
            let snapshot = journal
                .lock()
                .map_err(|_| ApiError::internal("SQLite assessment journal lock failed"))?
                .snapshot(
                    execution_id,
                    &revision_zero,
                    state.assessment_workspace.as_ref(),
                    permit,
                )
                .map_err(|error| sqlite_assessment_error(error, execution_id))?;
            Ok(AssessmentHistory {
                terminal_receipt,
                revision_zero,
                records: snapshot.records,
                access_records: snapshot.access_records,
            })
        }
    }
}

fn private_assessment_response<T: Serialize>(body: T) -> Response {
    (
        [
            (CACHE_CONTROL, "no-store"),
            (VARY, "X-Engram-Assessment-Capability"),
        ],
        Json(body),
    )
        .into_response()
}

fn assessment_capability(headers: &HeaderMap) -> Result<&str, ApiError> {
    let token = headers
        .get(ASSESSMENT_CAPABILITY_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty() && !value.contains('\0'))
        .ok_or_else(ApiError::assessment_access_denied)?;
    Ok(token)
}

fn evidence_capability(headers: &HeaderMap) -> Result<&str, ApiError> {
    let mut values = headers.get_all(EVIDENCE_CAPABILITY_HEADER).iter();
    let capability = values
        .next()
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty() && !value.contains('\0'))
        .ok_or_else(ApiError::evidence_access_denied)?;
    if values.next().is_some() {
        return Err(ApiError::evidence_access_denied());
    }
    Ok(capability)
}

fn timeline_capability(headers: &HeaderMap) -> Result<&str, ApiError> {
    let mut values = headers.get_all(TIMELINE_CAPABILITY_HEADER).iter();
    let capability = values
        .next()
        .and_then(|value| value.to_str().ok())
        .ok_or_else(ApiError::timeline_access_denied)?;
    if values.next().is_some() {
        return Err(ApiError::timeline_access_denied());
    }
    Ok(capability)
}

fn assessment_permit(
    workspace: &AssessmentWorkspace,
    store: &OwnershipStore,
    execution_id: Uuid,
    operation: AssessmentAccessOperation,
    capability: &str,
    evaluated_at: DateTime<Utc>,
) -> Result<AssessmentPermit, ApiError> {
    let scope = assessment_scope(store).map_err(workspace_error)?;
    workspace
        .authorize(&AssessmentAccessAttempt::new(
            scope,
            operation,
            execution_id,
            capability,
            evaluated_at,
        ))
        .map_err(workspace_error)
}

fn records_at_snapshot(
    records: &[ProcedureAssessmentRecord],
    revision: u64,
) -> Result<&[ProcedureAssessmentRecord], ApiError> {
    let length = usize::try_from(revision)
        .map_err(|_| ApiError::internal("assessment snapshot cannot be indexed"))?;
    records
        .get(..length)
        .ok_or_else(|| ApiError::internal("assessment snapshot exceeds durable history"))
}

fn projection_at_snapshot(
    execution_id: Uuid,
    revision_zero: &ProcedureOperatorProjection,
    records: &[ProcedureAssessmentRecord],
    cursor: &ProjectionCursor,
) -> Result<ProcedureOperatorProjection, ApiError> {
    let projection = records.last().map_or_else(
        || revision_zero.clone(),
        |record| record.resulting_projection.clone(),
    );
    let actual = crate::procedure_assessments::projection_cursor(&projection)
        .map_err(|error| assessment_domain_error(error, execution_id))?;
    if actual != *cursor {
        return Err(ApiError::internal(
            "assessment snapshot projection does not match its cursor",
        ));
    }
    Ok(projection)
}

fn validate_assessment_gate_hash(hash: &str) -> Result<(), ApiError> {
    if hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        Err(ApiError::invalid(
            "assessment_gate_hash must be exactly 64 lowercase hexadecimal characters",
        ))
    }
}

fn validate_projection_hash(hash: &str) -> Result<(), ApiError> {
    if hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        Err(ApiError::invalid(
            "projection_hash must be exactly 64 lowercase hexadecimal characters",
        ))
    }
}

fn ownership_error(error: OwnershipStoreError) -> ApiError {
    if error.retryable() {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_RETRYABLE",
            "ownership persistence is temporarily unavailable",
            true,
            "Retry after PostgreSQL is available.",
        )
    } else {
        ApiError::internal("ownership projection or persisted lineage is invalid")
    }
}

fn memory_error(error: MemoryCompileError) -> ApiError {
    match error {
        MemoryCompileError::InvalidRequest => {
            ApiError::invalid("memory request or compilation budget is invalid")
        }
        MemoryCompileError::Database => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_RETRYABLE",
            "memory retrieval is temporarily unavailable",
            true,
            "Retry after PostgreSQL is available.",
        ),
        MemoryCompileError::InvalidStoredState => {
            ApiError::internal("memory belief, history, or claim lineage is invalid")
        }
    }
}

fn action_loop_error(error: ActionLoopError) -> ApiError {
    match error {
        ActionLoopError::Database => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_RETRYABLE",
            "action persistence is temporarily unavailable",
            true,
            "Retry after PostgreSQL is available.",
        ),
        ActionLoopError::DecisionRejected {
            proposal_id,
            decision_id,
            reason,
        } => ApiError::decision_rejected(proposal_id, decision_id, reason),
        ActionLoopError::IdempotencyConflict { idempotency_key } => {
            ApiError::idempotency_conflict(idempotency_key)
        }
        ActionLoopError::ExecutionPending { execution_id } => {
            ApiError::execution_pending(execution_id)
        }
        ActionLoopError::InvalidInput => ApiError::invalid("action request input is invalid"),
        ActionLoopError::InvalidStoredState => {
            ApiError::internal("action projection or persisted lineage is invalid")
        }
    }
}

fn procedure_assessment_error(error: PostgresAssessmentError, execution_id: Uuid) -> ApiError {
    match error {
        PostgresAssessmentError::Database => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_RETRYABLE",
            "procedure assessment persistence is temporarily unavailable",
            true,
            "Retry the identical assessment ID after PostgreSQL is available.",
        ),
        PostgresAssessmentError::InvalidStoredState => {
            ApiError::internal("stored procedure assessment history is invalid")
        }
        PostgresAssessmentError::Assessment(error) => assessment_domain_error(error, execution_id),
        PostgresAssessmentError::Workspace(error) => workspace_error(error),
    }
}

fn sqlite_assessment_error(error: SqliteAssessmentError, execution_id: Uuid) -> ApiError {
    match error {
        SqliteAssessmentError::Database(_) => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_RETRYABLE",
            "edge-local procedure assessment persistence is temporarily unavailable",
            true,
            "Retry the identical assessment ID after SQLite is available.",
        ),
        SqliteAssessmentError::Assessment(error) => assessment_domain_error(error, execution_id),
        SqliteAssessmentError::Workspace(error) => workspace_error(error),
        SqliteAssessmentError::Json(_)
        | SqliteAssessmentError::Timestamp(_)
        | SqliteAssessmentError::InvalidStoredState(_) => {
            ApiError::internal("edge-local procedure assessment history is invalid")
        }
    }
}

fn workspace_error(error: WorkspaceError) -> ApiError {
    match error {
        WorkspaceError::AccessDenied => ApiError::assessment_access_denied(),
        WorkspaceError::GateMismatch => ApiError::assessment_gate_stale(),
        WorkspaceError::CursorRejected => ApiError::assessment_cursor_rejected(),
        WorkspaceError::InvalidConfiguration => {
            ApiError::internal("procedure assessment access configuration is invalid")
        }
        WorkspaceError::InvalidAccessRecord => {
            ApiError::internal("procedure assessment access receipt is invalid")
        }
        WorkspaceError::InvalidHistory => {
            ApiError::internal("procedure assessment history is invalid")
        }
        WorkspaceError::EvidenceReferenceNotFound => {
            ApiError::internal("procedure assessment evidence lineage is invalid")
        }
    }
}

fn assessment_domain_error(error: AssessmentError, execution_id: Uuid) -> ApiError {
    match error {
        AssessmentError::StaleCursor { current, .. } => {
            ApiError::assessment_stale(execution_id, &current)
        }
        AssessmentError::IdempotencyConflict(assessment_id) => {
            ApiError::assessment_idempotency_conflict(assessment_id)
        }
        AssessmentError::InvalidRevisionZero
        | AssessmentError::InvalidHistory
        | AssessmentError::InvalidMetadata
        | AssessmentError::RevisionOverflow
        | AssessmentError::Hashing => {
            ApiError::internal("procedure assessment projection or history is invalid")
        }
        AssessmentError::ExecutionMismatch
        | AssessmentError::EmptyRefinements
        | AssessmentError::DuplicateSequence(_)
        | AssessmentError::UnknownSequence(_)
        | AssessmentError::EmptyEvidence(_)
        | AssessmentError::DuplicateEvidence(_)
        | AssessmentError::UnknownRevisionZeroEvidence { .. }
        | AssessmentError::InvalidReasonVerdict(_) => {
            ApiError::invalid("procedure assessment refinement is invalid")
        }
    }
}

async fn not_found() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "ENGRAM_INVALID_ARGUMENT",
        "HTTP resource does not exist",
        false,
        "Use one of the documented prototype routes.",
    )
}

fn registry() -> [EventSchemaRegistration<'static>; 1] {
    [evidence_object_schema_registration()]
}

fn validation_error(error: &engram_core::event::EventValidationError) -> ApiError {
    if matches!(
        error,
        engram_core::event::EventValidationError::UnregisteredSchema(_)
    ) {
        ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "ENGRAM_UNSUPPORTED_SCHEMA",
            "event schema is not registered by this prototype",
            false,
            "Use the bundled draft EvidenceObject event schema.",
        )
    } else {
        ApiError::invalid("event envelope failed schema validation")
    }
}

fn ledger_error(error: &LedgerError) -> ApiError {
    match error {
        LedgerError::Busy => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_RETRYABLE",
            "edge ledger is temporarily busy",
            true,
            "Retry the identical event after a bounded delay.",
        ),
        LedgerError::DiskFull => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_DEGRADED_MODE",
            "edge ledger has no durable storage space available",
            false,
            "Restore edge storage capacity before retrying the identical event.",
        ),
        LedgerError::PolicyAuthorityUnavailable | LedgerError::StalePolicyMatch => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_AUTHORITY_STALE",
            "edge source-policy authority is unavailable or stale",
            true,
            "Refresh the server-owned policy state before retrying the identical event.",
        ),
        LedgerError::DuplicateIdentityConflict => ApiError::new(
            StatusCode::CONFLICT,
            "ENGRAM_EVENT_DUPLICATE",
            "event identity is already bound to different immutable bytes",
            false,
            "Use the original exact event or create a new event identity.",
        ),
        LedgerError::InvalidIndexedEvent => {
            ApiError::invalid("event is not a valid robot-scoped ledger input")
        }
        LedgerError::LocalCandidatePolicyRegression
        | LedgerError::LocalCandidatePolicyEpochCollision
        | LedgerError::LegacySchemaDetected
        | LedgerError::LegacyMigrationLimitExceeded
        | LedgerError::SchemaVersionMismatch
        | LedgerError::ReplayLimitExceeded
        | LedgerError::StorageCorrupt
        | LedgerError::StorageFailure => ApiError::internal("edge ledger state is invalid"),
    }
}

fn event_evidence_error(error: EvidenceCatalogError) -> ApiError {
    match error {
        EvidenceCatalogError::NotFound
        | EvidenceCatalogError::InvalidReference
        | EvidenceCatalogError::SelectionEmpty
        | EvidenceCatalogError::PolicyDenied
        | EvidenceCatalogError::ScopeMismatch => ApiError::evidence_unavailable(),
        EvidenceCatalogError::ContentChanged
        | EvidenceCatalogError::Corrupt
        | EvidenceCatalogError::CatalogConflict
        | EvidenceCatalogError::SelectionAmbiguous => ApiError::new(
            StatusCode::CONFLICT,
            "ENGRAM_EVIDENCE_CHANGED",
            "event evidence no longer matches its immutable catalog",
            false,
            "Restore the exact cataloged MCAP object before retrying.",
        ),
        EvidenceCatalogError::StorageUnavailable => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_RETRYABLE",
            "event evidence storage is temporarily unavailable",
            true,
            "Retry after the configured evidence storage is available.",
        ),
        EvidenceCatalogError::LimitExceeded => ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "ENGRAM_RESOURCE_LIMIT",
            "event evidence exceeds the configured local resource limits",
            false,
            "Use evidence within the reviewed local catalog limits.",
        ),
        EvidenceCatalogError::InvalidContext
        | EvidenceCatalogError::InvalidCapability
        | EvidenceCatalogError::InvalidSource
        | EvidenceCatalogError::UnsupportedSource => {
            ApiError::internal("event evidence catalog configuration is invalid")
        }
    }
}

fn timeline_error(error: TimelineError) -> ApiError {
    match error {
        TimelineError::InvalidQuery(message) => ApiError::invalid(message),
        TimelineError::CursorRejected => ApiError::timeline_cursor_rejected(),
        TimelineError::ResourceLimit => ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "ENGRAM_RESOURCE_LIMIT",
            "event timeline exceeds the bounded local replay limit",
            false,
            "Use one causally closed robot boot with at most 64 events and 4 MiB of exact Protobuf.",
        ),
        TimelineError::ReplayUnavailable => ApiError::new(
            StatusCode::CONFLICT,
            "ENGRAM_TIMELINE_UNAVAILABLE",
            "event timeline cannot produce a causally closed replay",
            false,
            "Repair the bounded boot snapshot before retrying.",
        ),
        TimelineError::LedgerUnavailable => ApiError::internal("event timeline ledger read failed"),
        TimelineError::ClockUnavailable => {
            ApiError::internal("event timeline clock is unavailable")
        }
    }
}

fn parse_uuid(text: &str) -> Result<[u8; 16], ApiError> {
    if text.len() != 36
        || ![8, 13, 18, 23]
            .iter()
            .all(|index| text.as_bytes()[*index] == b'-')
    {
        return Err(ApiError::invalid("ID must be a canonical UUID string"));
    }
    let compact = text
        .bytes()
        .filter(|byte| *byte != b'-')
        .collect::<Vec<_>>();
    let mut output = [0_u8; 16];
    for (index, pair) in compact.chunks_exact(2).enumerate() {
        output[index] = (hex_nibble(pair[0])? << 4) | hex_nibble(pair[1])?;
    }
    if output[6] >> 4 != 7 || output[8] & 0xc0 != 0x80 {
        return Err(ApiError::invalid("ID must be an RFC 9562 UUIDv7"));
    }
    Ok(output)
}

fn parse_procedure_cursor(text: &str) -> Result<u64, ApiError> {
    let cursor = text
        .parse::<u64>()
        .map_err(|_| ApiError::invalid("after_cursor must be an exact uint64 decimal string"))?;
    if cursor.to_string() != text {
        return Err(ApiError::invalid(
            "after_cursor must be an exact uint64 decimal string",
        ));
    }
    Ok(cursor)
}

fn hex_nibble(byte: u8) -> Result<u8, ApiError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(ApiError::invalid("ID must be a canonical UUID string")),
    }
}

fn uuid_text(bytes: &[u8]) -> Result<String, ApiError> {
    let uuid = Uuid::from_slice(bytes)
        .map_err(|_| ApiError::internal("stored event contains an invalid UUID"))?;
    if uuid.get_version_num() != 7 {
        return Err(ApiError::internal("stored event contains an invalid UUID"));
    }
    Ok(uuid.hyphenated().to_string())
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut encoded, "{byte:02x}").expect("writing to a String cannot fail");
    }
    encoded
}

fn timestamp_ns(timestamp: &prost_types::Timestamp) -> String {
    (i128::from(timestamp.seconds) * 1_000_000_000 + i128::from(timestamp.nanos)).to_string()
}

fn required_timestamp(
    timestamp: Option<&prost_types::Timestamp>,
    field: &'static str,
) -> Result<String, ApiError> {
    timestamp
        .map(timestamp_ns)
        .ok_or_else(|| ApiError::internal(field))
}

fn privacy_name(value: i32) -> Result<&'static str, ApiError> {
    PrivacyClass::try_from(value)
        .map(|value| value.as_str_name())
        .map_err(|_| ApiError::internal("stored event contains an invalid privacy class"))
}

fn retention_name(value: i32) -> Result<&'static str, ApiError> {
    RetentionClass::try_from(value)
        .map(|value| value.as_str_name())
        .map_err(|_| ApiError::internal("stored event contains an invalid retention class"))
}

fn prototype_evidence_limits() -> IndexLimits {
    // ponytail: duplicated prototype CLI policy until M1 defines authoritative shared limits.
    IndexLimits {
        max_file_bytes: 64 * 1024 * 1024,
        max_record_bytes: 16 * 1024 * 1024,
        max_chunks: 1_024,
        max_decoded_chunk_bytes: 64 * 1024 * 1024,
        max_total_decoded_chunk_bytes: 256 * 1024 * 1024,
        max_schema_records: 4_096,
        max_schema_bytes: 32 * 1024 * 1024,
        max_channel_records: 4_096,
        max_message_records: 1_000_000,
        max_message_bytes: 256 * 1024 * 1024,
        max_metadata_records: 4_096,
        max_metadata_bytes: 32 * 1024 * 1024,
        max_string_bytes: 64 * 1024,
        max_attachment_records: 1_024,
    }
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

#[derive(Serialize)]
struct AppendResponse {
    admission_scope: &'static str,
    status: &'static str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EventsQuery {
    robot_id: String,
    boot_id: String,
    mode: Option<String>,
    event_type: Option<String>,
    from_ns: Option<String>,
    through_ns: Option<String>,
    page_cursor: Option<String>,
}

#[derive(Serialize)]
struct EventsResponse {
    authority_evaluated: bool,
    authorization_profile: &'static str,
    scope_configuration_id: String,
    profile: &'static str,
    mode: &'static str,
    events: Vec<EventJson>,
    ambiguities: Vec<TimelineAmbiguity>,
    causal_time_conflicts: Vec<TimelineCausalTimeConflict>,
    next_page_cursor: Option<String>,
}

#[derive(Clone, Serialize)]
pub(crate) struct EventJson {
    admission_scope: String,
    event_id: String,
    tenant_id: String,
    site_id: String,
    source_actor_id: String,
    robot_id: Option<String>,
    robot_boot_id: Option<String>,
    source_sequence: Option<String>,
    event_type: String,
    schema_version: String,
    observed_at_ns: String,
    recorded_at_ns: String,
    clock_uncertainty_ms: String,
    causal_parent_ids: Vec<String>,
    content_hash: String,
    signature: Option<SignatureJson>,
    privacy_class: &'static str,
    retention_class: &'static str,
    trace_id: String,
    evidence_refs: Vec<EvidenceReferenceJson>,
}

impl EventJson {
    fn decode(stored: &StoredEvent) -> Result<Self, ApiError> {
        let event = EventEnvelope::decode(stored.protobuf.as_slice())
            .map_err(|_| ApiError::internal("stored event Protobuf is corrupt"))?;
        Self::from_envelope(stored.admission_scope.as_str(), event)
    }

    pub(crate) fn from_envelope(
        admission_scope: &str,
        event: EventEnvelope,
    ) -> Result<Self, ApiError> {
        let robot_identity = match (
            event.robot_id.is_empty(),
            event.robot_boot_id.is_empty(),
            event.source_sequence,
        ) {
            (true, true, None) => (None, None, None),
            (false, false, Some(sequence)) => (
                Some(uuid_text(&event.robot_id)?),
                Some(uuid_text(&event.robot_boot_id)?),
                Some(sequence.to_string()),
            ),
            _ => {
                return Err(ApiError::internal(
                    "stored event has an incomplete robot source identity",
                ));
            }
        };
        let signature = event
            .signature
            .as_ref()
            .map(|signature| {
                Ok(SignatureJson {
                    algorithm: signature.algorithm.clone(),
                    key_id: hex_bytes(&signature.key_id),
                    value: hex_bytes(&signature.value),
                    signed_at_ns: required_timestamp(
                        signature.signed_at.as_ref(),
                        "stored signature has no signed time",
                    )?,
                })
            })
            .transpose()?;
        let evidence_refs = event
            .evidence_refs
            .iter()
            .enumerate()
            .map(|(ordinal, reference)| EvidenceReferenceJson::from_event(ordinal, reference))
            .collect::<Result<Vec<_>, _>>()?;
        let causal_parent_ids = event
            .causal_parent_ids
            .iter()
            .map(|event_id| uuid_text(event_id))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            admission_scope: admission_scope.to_owned(),
            event_id: uuid_text(&event.event_id)?,
            tenant_id: uuid_text(&event.tenant_id)?,
            site_id: uuid_text(&event.site_id)?,
            source_actor_id: uuid_text(&event.source_actor_id)?,
            robot_id: robot_identity.0,
            robot_boot_id: robot_identity.1,
            source_sequence: robot_identity.2,
            event_type: event.event_type,
            schema_version: event.schema_version,
            observed_at_ns: required_timestamp(
                event.observed_at.as_ref(),
                "stored event has no observed time",
            )?,
            recorded_at_ns: required_timestamp(
                event.recorded_at.as_ref(),
                "stored event has no recorded time",
            )?,
            clock_uncertainty_ms: event.clock_uncertainty_ms.to_string(),
            causal_parent_ids,
            content_hash: hex_bytes(&event.content_hash),
            signature,
            privacy_class: privacy_name(event.privacy_class)?,
            retention_class: retention_name(event.retention_class)?,
            trace_id: hex_bytes(&event.trace_id),
            evidence_refs,
        })
    }

    pub(crate) fn mark_exact_mcap_available(
        &mut self,
        reference_ordinal: usize,
    ) -> Result<(), ApiError> {
        let reference = self
            .evidence_refs
            .get_mut(reference_ordinal)
            .ok_or_else(|| {
                ApiError::internal("normalized evidence reference ordinal is out of bounds")
            })?;
        if reference.reference_ordinal as usize != reference_ordinal {
            return Err(ApiError::internal(
                "signed evidence reference ordinal does not match its array index",
            ));
        }
        reference.exact_mcap_available = true;
        Ok(())
    }
}

#[derive(Clone, Serialize)]
struct SignatureJson {
    algorithm: String,
    key_id: String,
    value: String,
    signed_at_ns: String,
}

#[derive(Clone, Serialize)]
struct EvidenceReferenceJson {
    reference_ordinal: u8,
    exact_mcap_available: bool,
    evidence_id: String,
    start_time_ns: Option<String>,
    end_time_ns: Option<String>,
    frame_start: Option<String>,
    frame_end: Option<String>,
    coordinate_frame: String,
    channel_or_topic: String,
    transcript_span: String,
}

impl EvidenceReferenceJson {
    fn from_event(ordinal: usize, reference: &EvidenceReference) -> Result<Self, ApiError> {
        Ok(Self {
            reference_ordinal: u8::try_from(ordinal)
                .map_err(|_| ApiError::internal("stored event has too many evidence references"))?,
            exact_mcap_available: false,
            evidence_id: uuid_text(&reference.evidence_id)?,
            start_time_ns: reference.start_time.as_ref().map(timestamp_ns),
            end_time_ns: reference.end_time.as_ref().map(timestamp_ns),
            frame_start: reference.frame_start.map(|value| value.to_string()),
            frame_end: reference.frame_end.map(|value| value.to_string()),
            coordinate_frame: reference.coordinate_frame.clone(),
            channel_or_topic: reference.channel_or_topic.clone(),
            transcript_span: reference.transcript_span.clone(),
        })
    }
}

#[derive(Deserialize)]
struct OwnershipProjectRequest {
    subject_entity_id: String,
    world_at: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EvaluateActionBody {
    subject_entity_id: String,
    intended_recipient_id: String,
    action: String,
    robot_id: Option<String>,
    repairs: EvaluateRepairsBody,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EvaluateRepairsBody {
    inspect: bool,
    ask_authorized_person: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommitActionBody {
    proposal_id: String,
    decision_id: String,
    started_at: String,
    ended_at: Option<String>,
    status: String,
    observed_effects: Vec<CommitObservedEffectBody>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommitObservedEffectBody {
    effect_type: String,
    resource_id: String,
    observed_value: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExecuteProcedureBody {
    proposal_id: String,
    decision_id: String,
    robot_id: String,
    idempotency_key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReconnectProcedureBody {
    execution_id: String,
    after_cursor: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CancelProcedureBody {
    execution_id: String,
    cancel_request_id: String,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppendProcedureAssessmentBody {
    assessment_id: String,
    execution_id: String,
    based_on: ProjectionCursor,
    effect_refinements: Vec<EffectRefinement>,
    assessment_gate_hash: String,
}

#[derive(Serialize)]
struct ProcedureAssessmentResponse {
    execution_id: Uuid,
    replayed: bool,
    assessment: ProcedureAssessmentRecord,
    access_receipt: Option<AssessmentAccessRecord>,
    latest: ProcedureProjectionResponse,
}

#[derive(Serialize)]
struct ProcedureProjectionResponse {
    execution_id: Uuid,
    cursor: ProjectionCursor,
    latest_assessment: Option<ProcedureAssessmentRecord>,
    current_projection: ProcedureOperatorProjection,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssessmentWorkspaceQuery {
    page_cursor: Option<String>,
}

#[derive(Serialize)]
struct ProcedureAssessmentWorkspaceResponse {
    execution_id: Uuid,
    terminal_receipt: serde_json::Value,
    snapshot: ProcedureAssessmentWorkspaceSnapshot,
    append_gate: ProcedureAssessmentAppendGateResponse,
    history: ProcedureAssessmentHistoryResponse,
    evidence_references: Vec<AssessmentEvidenceReferenceResponse>,
}

#[derive(Serialize)]
struct ProcedureAssessmentWorkspaceSnapshot {
    cursor: ProjectionCursor,
    current_projection: ProcedureOperatorProjection,
}

#[derive(Serialize)]
struct ProcedureAssessmentAppendGateResponse {
    gate_hash: String,
    actor_id: Uuid,
    mechanism: DraftAccessMechanism,
    policy_version: String,
    configuration_hash: String,
    expires_at: DateTime<Utc>,
    authority_evaluated: bool,
}

impl From<AssessmentAppendGate> for ProcedureAssessmentAppendGateResponse {
    fn from(gate: AssessmentAppendGate) -> Self {
        Self {
            gate_hash: gate.assessment_gate_hash,
            actor_id: gate.actor_id,
            mechanism: gate.mechanism,
            policy_version: gate.policy_version,
            configuration_hash: gate.configuration_hash,
            expires_at: gate.expires_at,
            authority_evaluated: gate.authority_evaluated,
        }
    }
}

#[derive(Serialize)]
struct ProcedureAssessmentHistoryResponse {
    snapshot_cursor: ProjectionCursor,
    items: Vec<ProcedureAssessmentHistoryItem>,
    next_page_cursor: Option<String>,
}

#[derive(Serialize)]
struct ProcedureAssessmentHistoryItem {
    assessment: ProcedureAssessmentRecord,
    access_receipt: Option<AssessmentAccessRecord>,
}

#[derive(Serialize)]
struct AssessmentEvidenceReferenceResponse {
    reference: String,
    origins: Vec<AssessmentEvidenceOriginResponse>,
    reuse_count: u64,
    latest_reuse_revision: Option<u64>,
    catalog_status: EvidenceReferenceStatus,
}

impl From<crate::procedure_assessments::workspace::EvidenceReferenceProvenance>
    for AssessmentEvidenceReferenceResponse
{
    fn from(
        provenance: crate::procedure_assessments::workspace::EvidenceReferenceProvenance,
    ) -> Self {
        Self {
            reference: provenance.evidence_ref,
            origins: provenance
                .origins
                .into_iter()
                .map(AssessmentEvidenceOriginResponse::from)
                .collect(),
            reuse_count: provenance.assessment_reuse_count,
            latest_reuse_revision: provenance.latest_reuse_revision,
            catalog_status: provenance.status,
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
enum AssessmentEvidenceOriginResponse {
    Effect { effect_sequence: u32 },
    SafeStop,
}

impl From<EvidenceReferenceOrigin> for AssessmentEvidenceOriginResponse {
    fn from(origin: EvidenceReferenceOrigin) -> Self {
        match origin {
            EvidenceReferenceOrigin::Effect { sequence } => Self::Effect {
                effect_sequence: sequence,
            },
            EvidenceReferenceOrigin::SafeStop => Self::SafeStop,
        }
    }
}

#[derive(Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: &'static str,
    retryable: bool,
    trace_id: Option<String>,
    related_object_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason_code: Option<&'static str>,
    suggested_recovery: &'static str,
}

struct ApiError {
    status: StatusCode,
    body: Box<ErrorEnvelope>,
}

impl ApiError {
    fn new(
        status: StatusCode,
        code: &'static str,
        message: &'static str,
        retryable: bool,
        suggested_recovery: &'static str,
    ) -> Self {
        Self {
            status,
            body: Box::new(ErrorEnvelope {
                error: ErrorBody {
                    code,
                    message,
                    retryable,
                    trace_id: None,
                    related_object_ids: Vec::new(),
                    reason_code: None,
                    suggested_recovery,
                },
            }),
        }
    }

    fn invalid(message: &'static str) -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "ENGRAM_INVALID_ARGUMENT",
            message,
            false,
            "Correct the request and retry.",
        )
    }

    fn evidence_unavailable() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "ENGRAM_EVIDENCE_MISSING",
            "event evidence is unavailable",
            false,
            "Check the authorized event binding and exact evidence reference.",
        )
    }

    fn evidence_access_denied() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "ENGRAM_EVIDENCE_ACCESS_DENIED",
            "event evidence access was denied",
            false,
            "Present the configured Draft local evidence capability.",
        )
    }

    fn evidence_not_configured() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_NOT_CONFIGURED",
            "event-linked evidence catalog is not configured",
            false,
            "Restart with a reviewed server-owned local evidence catalog manifest.",
        )
    }

    fn timeline_access_denied() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "ENGRAM_TIMELINE_ACCESS_DENIED",
            "event timeline access was denied",
            false,
            "Present the configured local timeline capability.",
        )
    }

    fn timeline_cursor_rejected() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "ENGRAM_TIMELINE_CURSOR_REJECTED",
            "event timeline cursor was rejected",
            false,
            "Restart pagination with the same exact timeline query.",
        )
    }

    fn timeline_not_configured() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_NOT_CONFIGURED",
            "event timeline is not configured",
            false,
            "Configure the local timeline capability and independent cursor secret, then restart.",
        )
    }

    fn ownership_not_configured() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_NOT_CONFIGURED",
            "ownership projection is not configured",
            false,
            "Set all five documented ENGRAM ownership database variables and restart.",
        )
    }

    fn ownership_not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "ENGRAM_NOT_FOUND",
            "ownership subject or persisted belief does not exist",
            false,
            "Check the scoped subject ID or project it first.",
        )
    }

    fn action_loop_not_configured() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_NOT_CONFIGURED",
            "action evaluation is not configured",
            false,
            "Set all five documented ENGRAM ownership database variables and restart.",
        )
    }

    fn assessment_access_denied() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "ENGRAM_ASSESSMENT_ACCESS_DENIED",
            "procedure assessment access was denied",
            false,
            "Present the configured Draft local assessment capability.",
        )
    }

    fn assessment_gate_stale() -> Self {
        Self::new(
            StatusCode::CONFLICT,
            "ENGRAM_ASSESSMENT_GATE_STALE",
            "procedure assessment append gate no longer matches the current snapshot",
            false,
            "Load the assessment workspace again and make an explicit new decision.",
        )
    }

    fn assessment_cursor_rejected() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "ENGRAM_ASSESSMENT_CURSOR_REJECTED",
            "assessment history cursor is invalid, expired, or outside the current scope",
            false,
            "Reload the first assessment workspace page.",
        )
    }

    fn memory_not_configured() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_NOT_CONFIGURED",
            "memory compilation is not configured",
            false,
            "Set the documented ownership and memory scope variables and restart.",
        )
    }

    fn action_loop_not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "ENGRAM_NOT_FOUND",
            "action proposal, decision, or persisted ownership belief does not exist",
            false,
            "Project ownership before evaluation and commit a returned proposal and Decision.",
        )
    }

    fn procedure_execution_not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "ENGRAM_NOT_FOUND",
            "procedure execution does not exist or is not visible",
            false,
            "Check the scoped execution ID or start the procedure before reconnecting or cancelling it.",
        )
    }

    fn decision_rejected(
        proposal_id: Uuid,
        decision_id: Uuid,
        reason: engram_decision::CommitRejectionReason,
    ) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            body: Box::new(ErrorEnvelope {
                error: ErrorBody {
                    code: "ENGRAM_DECISION_REJECTED",
                    message: "action outcome was not committed",
                    retryable: false,
                    trace_id: None,
                    related_object_ids: vec![proposal_id.to_string(), decision_id.to_string()],
                    reason_code: Some(actions::rejection_reason_code(reason)),
                    suggested_recovery: "Evaluate again against current policy and memory.",
                },
            }),
        }
    }

    fn idempotency_conflict(idempotency_key: String) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            body: Box::new(ErrorEnvelope {
                error: ErrorBody {
                    code: "ENGRAM_IDEMPOTENCY_CONFLICT",
                    message: "idempotency key or Decision was already reserved for another procedure request",
                    retryable: false,
                    trace_id: None,
                    related_object_ids: vec![idempotency_key],
                    reason_code: None,
                    suggested_recovery: "Replay the original request and key, or evaluate a new proposal and Decision for a new dispatch.",
                },
            }),
        }
    }

    fn execution_pending(execution_id: Uuid) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            body: Box::new(ErrorEnvelope {
                error: ErrorBody {
                    code: "ENGRAM_EXECUTION_RECONCILIATION_REQUIRED",
                    message: "procedure execution has no central durable receipt yet",
                    retryable: true,
                    trace_id: None,
                    related_object_ids: vec![execution_id.to_string()],
                    reason_code: None,
                    suggested_recovery: "Retry the identical request and idempotency key to reconcile robot-local state without duplicate dispatch.",
                },
            }),
        }
    }

    fn assessment_stale(execution_id: Uuid, current: &ProjectionCursor) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            body: Box::new(ErrorEnvelope {
                error: ErrorBody {
                    code: "ENGRAM_PROJECTION_STALE",
                    message: "procedure assessment was based on a stale projection",
                    retryable: false,
                    trace_id: None,
                    related_object_ids: vec![
                        execution_id.to_string(),
                        format!("{}:{}", current.revision, current.projection_hash),
                    ],
                    reason_code: None,
                    suggested_recovery:
                        "Read the latest projection and make an explicit new assessment decision.",
                },
            }),
        }
    }

    fn assessment_idempotency_conflict(assessment_id: Uuid) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            body: Box::new(ErrorEnvelope {
                error: ErrorBody {
                    code: "ENGRAM_IDEMPOTENCY_CONFLICT",
                    message: "assessment ID was already used for different content",
                    retryable: false,
                    trace_id: None,
                    related_object_ids: vec![assessment_id.to_string()],
                    reason_code: None,
                    suggested_recovery:
                        "Replay the exact original command or use a new UUIDv7 assessment ID.",
                },
            }),
        }
    }

    fn internal(message: &'static str) -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ENGRAM_INTERNAL",
            message,
            false,
            "Inspect the local server and ledger state.",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(*self.body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use tower::ServiceExt as _;

    use super::*;

    #[test]
    fn assessment_wire_requires_gate_and_capability() {
        let body = serde_json::json!({
            "assessment_id": "01940000-0000-7000-8000-000000000801",
            "execution_id": "01940000-0000-7000-8000-000000000701",
            "based_on": {"revision": 0, "projection_hash": "0".repeat(64)},
            "effect_refinements": []
        });
        assert!(serde_json::from_value::<AppendProcedureAssessmentBody>(body).is_err());
        assert!(validate_assessment_gate_hash(&"0".repeat(64)).is_ok());
        for invalid in ["", "0", &"A".repeat(64), &"0".repeat(65)] {
            assert!(validate_assessment_gate_hash(invalid).is_err());
        }

        let mut headers = HeaderMap::new();
        assert_eq!(
            assessment_capability(&headers).unwrap_err().status,
            StatusCode::FORBIDDEN
        );
        headers.insert(
            ASSESSMENT_CAPABILITY_HEADER,
            HeaderValue::from_static("a capability token"),
        );
        assert_eq!(
            assessment_capability(&headers).ok(),
            Some("a capability token")
        );
    }

    #[test]
    fn capability_protected_assessment_reads_are_not_cacheable() {
        let response = private_assessment_response(serde_json::json!({"status": "draft"}));
        assert_eq!(
            response.headers().get(CACHE_CONTROL),
            Some(&HeaderValue::from_static("no-store"))
        );
        assert_eq!(
            response.headers().get(VARY),
            Some(&HeaderValue::from_static("X-Engram-Assessment-Capability"))
        );
    }

    #[tokio::test]
    async fn capability_protected_memory_reads_are_not_cacheable() {
        let app = Router::new()
            .route("/v1/entities", get(|| async { StatusCode::NO_CONTENT }))
            .route("/v1/robots", get(|| async { StatusCode::NO_CONTENT }))
            .route(
                "/v1/robots/{robot_id}/manifest-history",
                get(|| async { StatusCode::NO_CONTENT }),
            )
            .route("/v1/sync", get(|| async { StatusCode::NO_CONTENT }))
            .route("/v2/sync", get(|| async { StatusCode::NO_CONTENT }))
            .route(
                "/v1/sync/{robot_id}/boots/{robot_boot_id}/event-errors",
                get(|| async { StatusCode::NO_CONTENT }),
            )
            .route(
                "/v1/entities/{id}",
                get(|| async { StatusCode::NO_CONTENT }),
            )
            .route(
                "/v1/model-proposals/{event_id}",
                get(|| async { StatusCode::NO_CONTENT }),
            )
            .layer(middleware::from_fn(cors));
        for path in [
            "/v1/entities",
            "/v1/robots",
            "/v1/robots/01950000-0000-7000-8000-000000000601/manifest-history",
            "/v1/sync",
            "/v2/sync",
            "/v1/sync/01950000-0000-7000-8000-000000000601/boots/01950000-0000-7000-8000-000000000602/event-errors",
            "/v1/entities/01950000-0000-7000-8000-000000000601",
            "/v1/model-proposals/01950000-0000-7000-8000-000000000604",
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .body(axum::body::Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                response.headers().get(CACHE_CONTROL),
                Some(&HeaderValue::from_static("no-store"))
            );
            assert_eq!(
                response.headers().get(VARY),
                Some(&HeaderValue::from_static("X-Engram-Memory-Capability"))
            );
            assert!(response
                .headers()
                .get(ACCESS_CONTROL_ALLOW_HEADERS)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.contains("X-Engram-Memory-Capability")));
        }
    }

    #[tokio::test]
    async fn exact_event_detail_is_private_without_catching_evidence_hops() {
        let app = Router::new()
            .route(
                "/v1/events/{event_id}",
                get(|| async { StatusCode::NO_CONTENT }),
            )
            .route(
                "/v1/events/{event_id}/evidence/{ordinal}",
                get(|| async { StatusCode::NO_CONTENT }).post(|| async { StatusCode::NO_CONTENT }),
            )
            .layer(middleware::from_fn(cors));
        let detail = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/events/01950000-0000-7000-8000-000000000604")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            detail.headers().get(VARY),
            Some(&HeaderValue::from_static("X-Engram-Memory-Capability"))
        );
        let evidence = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/events/01950000-0000-7000-8000-000000000604/evidence/0")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            evidence.headers().get(VARY),
            Some(&HeaderValue::from_static("X-Engram-Evidence-Capability"))
        );
        let rerun = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/events/01950000-0000-7000-8000-000000000604/evidence/0:open-rerun")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            rerun.headers().get(CACHE_CONTROL),
            Some(&HeaderValue::from_static("no-store"))
        );
        assert_eq!(
            rerun.headers().get(VARY),
            Some(&HeaderValue::from_static("X-Engram-Evidence-Capability"))
        );
    }

    #[tokio::test]
    async fn capability_protected_identity_routes_are_private_and_cors_visible() {
        let app = Router::new()
            .route(
                "/v1/identity-hypotheses/{id}",
                get(|| async { StatusCode::NO_CONTENT }),
            )
            .layer(middleware::from_fn(cors));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v1/identity-hypotheses/01950000-0000-7000-8000-000000000901")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            response.headers().get(CACHE_CONTROL),
            Some(&HeaderValue::from_static("no-store"))
        );
        assert_eq!(
            response.headers().get(VARY),
            Some(&HeaderValue::from_static("X-Engram-Identity-Capability"))
        );
        assert!(response
            .headers()
            .get(ACCESS_CONTROL_ALLOW_HEADERS)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains("X-Engram-Identity-Capability")));
    }

    #[tokio::test]
    async fn capability_protected_sync_control_routes_are_private_and_cors_visible() {
        let app = Router::new()
            .route(
                "/v1/sync/{robot_id}/boots/{boot_action}",
                post(|| async { StatusCode::NO_CONTENT }),
            )
            .layer(middleware::from_fn(cors));
        let response = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(
                        "/v1/sync/01950000-0000-7000-8000-000000000601/boots/01950000-0000-7000-8000-000000000602:pause-evidence",
                    )
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            response.headers().get(CACHE_CONTROL),
            Some(&HeaderValue::from_static("no-store"))
        );
        assert_eq!(
            response.headers().get(VARY),
            Some(&HeaderValue::from_static(
                "X-Engram-Sync-Control-Capability"
            ))
        );
        let allowed_headers = response
            .headers()
            .get(ACCESS_CONTROL_ALLOW_HEADERS)
            .and_then(|value| value.to_str().ok())
            .expect("CORS must enumerate sync-control request headers");
        assert!(allowed_headers
            .split(", ")
            .any(|value| value.eq_ignore_ascii_case("x-engram-sync-control-capability")));
        assert!(allowed_headers
            .split(", ")
            .any(|value| value.eq_ignore_ascii_case("Idempotency-Key")));
    }

    #[test]
    fn identity_workflow_configuration_is_optional_and_validated() {
        assert!(identity_workflow_state(None, None).is_ok());
        let incomplete =
            identity_workflow_state(Some("local-identity-capability-0123456789abcdef"), None)
                .err()
                .expect("identity capability must require ownership configuration");
        assert!(incomplete.contains("complete ENGRAM_DATABASE_URL"));
        let invalid = identity_workflow_state(Some("too-short"), None)
            .err()
            .expect("short identity capability must be rejected");
        assert!(invalid.contains("identity capability must be 32 to 256"));
    }

    #[test]
    fn sync_control_configuration_is_optional_and_validated() {
        assert!(sync_control_state(None, None, None).is_ok());
        let incomplete = sync_control_state(
            Some("local-sync-control-capability-0123456789abcdef"),
            None,
            None,
        )
        .err()
        .expect("sync-control capability must require ownership configuration");
        assert!(incomplete.contains("complete ENGRAM_DATABASE_URL"));
        let invalid = sync_control_state(Some("too-short"), None, None)
            .err()
            .expect("short sync-control capability must be rejected");
        assert!(invalid.contains("sync-control capability must be 32 to 256"));
        let reused = sync_control_state(
            Some("shared-local-capability-0123456789abcdef"),
            Some("shared-local-capability-0123456789abcdef"),
            None,
        )
        .err()
        .expect("memory-read capability reuse must be rejected");
        assert!(reused.contains("must differ"));
    }

    #[test]
    fn assessment_workspace_errors_are_typed_without_resource_facts() {
        let denied = workspace_error(WorkspaceError::AccessDenied);
        assert_eq!(denied.status, StatusCode::FORBIDDEN);
        assert_eq!(denied.body.error.code, "ENGRAM_ASSESSMENT_ACCESS_DENIED");
        assert!(denied.body.error.related_object_ids.is_empty());

        let stale = workspace_error(WorkspaceError::GateMismatch);
        assert_eq!(stale.status, StatusCode::CONFLICT);
        assert_eq!(stale.body.error.code, "ENGRAM_ASSESSMENT_GATE_STALE");

        let cursor = workspace_error(WorkspaceError::CursorRejected);
        assert_eq!(cursor.status, StatusCode::BAD_REQUEST);
        assert_eq!(cursor.body.error.code, "ENGRAM_ASSESSMENT_CURSOR_REJECTED");
    }

    #[test]
    fn internal_gate_maps_to_the_stable_public_envelope() {
        let gate = AssessmentAppendGate {
            assessment_gate_hash: "0".repeat(64),
            actor_id: Uuid::parse_str("01940000-0000-7000-8000-000000000801").unwrap(),
            mechanism: DraftAccessMechanism::DraftLocalCapabilityV1,
            policy_version: "assessment-access-draft-1".to_owned(),
            configuration_hash: "1".repeat(64),
            expires_at: "2026-08-07T10:00:00Z".parse().unwrap(),
            authority_evaluated: false,
        };
        let value = serde_json::to_value(ProcedureAssessmentAppendGateResponse::from(gate))
            .expect("gate serializes");
        assert_eq!(value["gate_hash"], "0".repeat(64));
        assert_eq!(value["mechanism"], "DRAFT_LOCAL_CAPABILITY_V1");
        assert_eq!(value["authority_evaluated"], false);
        assert!(value.get("assessment_gate_hash").is_none());
    }

    #[test]
    fn procedure_resume_cursor_is_an_exact_uint64_decimal_string() {
        let body = serde_json::from_value::<ReconnectProcedureBody>(serde_json::json!({
            "execution_id": "01940000-0000-7000-8000-000000000701",
            "after_cursor": "18446744073709551615"
        }))
        .expect("wire cursor remains a string");
        assert_eq!(body.after_cursor, "18446744073709551615");
        assert!(
            serde_json::from_value::<ReconnectProcedureBody>(serde_json::json!({
                "execution_id": "01940000-0000-7000-8000-000000000701",
                "after_cursor": u64::MAX
            }))
            .is_err()
        );

        assert_eq!(parse_procedure_cursor("0").ok(), Some(0));
        assert_eq!(
            parse_procedure_cursor("18446744073709551615").ok(),
            Some(u64::MAX)
        );
        for invalid in ["", "+1", "01", "1.0", " 1", "18446744073709551616"] {
            assert!(
                parse_procedure_cursor(invalid).is_err(),
                "{invalid:?} must not be accepted as an exact cursor"
            );
        }
    }

    #[test]
    fn pending_execution_requests_same_request_reconciliation() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let error = ApiError::execution_pending(execution_id);

        assert_eq!(error.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            error.body.error.code,
            "ENGRAM_EXECUTION_RECONCILIATION_REQUIRED"
        );
        assert!(error.body.error.retryable);
        assert_eq!(
            error.body.error.related_object_ids,
            vec![execution_id.to_string()]
        );
        assert!(error
            .body
            .error
            .suggested_recovery
            .contains("identical request and idempotency key"));
    }

    #[test]
    fn missing_procedure_execution_uses_execution_specific_recovery() {
        let error = ApiError::procedure_execution_not_found();

        assert_eq!(error.status, StatusCode::NOT_FOUND);
        assert_eq!(error.body.error.code, "ENGRAM_NOT_FOUND");
        assert_eq!(
            error.body.error.message,
            "procedure execution does not exist or is not visible"
        );
        assert!(error.body.error.suggested_recovery.contains("execution ID"));
        assert!(!error.body.error.suggested_recovery.contains("ownership"));
        assert!(!error.body.error.suggested_recovery.contains("Decision"));
    }

    #[test]
    fn authorized_evidence_unavailability_has_one_nondisclosing_envelope() {
        let unavailable = [
            EvidenceCatalogError::NotFound,
            EvidenceCatalogError::InvalidReference,
            EvidenceCatalogError::SelectionEmpty,
            EvidenceCatalogError::PolicyDenied,
            EvidenceCatalogError::ScopeMismatch,
        ]
        .map(event_evidence_error);
        let expected = serde_json::to_value(unavailable[0].body.as_ref()).unwrap();
        for error in unavailable {
            assert_eq!(error.status, StatusCode::NOT_FOUND);
            assert_eq!(serde_json::to_value(error.body.as_ref()).unwrap(), expected);
        }
    }

    #[test]
    fn http_listener_remains_literal_loopback_only() {
        for address in ["127.0.0.1:8081", "[::1]:8081"] {
            assert!(validate_listen(address.parse().unwrap()).is_ok());
        }
        for address in ["0.0.0.0:8081", "192.0.2.1:8081", "[::]:8081"] {
            assert_eq!(
                validate_listen(address.parse().unwrap()).unwrap_err(),
                "--listen must use a literal loopback address"
            );
        }
    }

    #[test]
    fn hub_evidence_timeout_is_canonical_and_bounded() {
        assert_eq!(hub_evidence_timeout("1").unwrap(), Duration::from_millis(1));
        assert_eq!(
            hub_evidence_timeout("300000").unwrap(),
            Duration::from_mins(5)
        );
        for invalid in ["", "0", "01", "+1", "300001", "2000ms"] {
            assert!(hub_evidence_timeout(invalid).is_err(), "{invalid:?}");
        }
    }
}
