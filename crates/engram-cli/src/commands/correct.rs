use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt::{self, Debug, Formatter};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::{read as read_input, InputKind};
use engram_core::claim_edge::{
    EdgeId, EventEvidenceReferenceKey, MAX_EVENT_EVIDENCE_REFERENCE_ORDINAL,
};
use engram_core::entity::{ActorId, ClaimId, EventId};
use engram_hub::corrections::{
    CorrectionCandidate, CorrectionError, CorrectionEvidence as HubCorrectionEvidence,
    CorrectionIds,
};
use serde_json::json;
use tokio_postgres::Config;
use uuid::{Uuid, Variant};

const MAX_ARGUMENTS: usize = 16;
const MAX_ARGUMENT_BYTES: usize = 16 * 1024;
const MAX_DATABASE_URL_BYTES: usize = 16 * 1024;
const MAX_ENVIRONMENT_NAME_BYTES: usize = 128;
const USAGE: &str = "Usage: engram correct memory --event-file <signed-event.pb> --actor-id <uuidv7> --new-claim-id <uuidv7> --corrects-edge-id <uuidv7> [--evidence-event-id <uuidv7> --evidence-ordinal <u32> --evidence-edge-id <uuidv7>] --database-url-env <name> [--json]";

/// Exact, bounded CLI inputs for one non-destructive Claim correction.
pub struct CorrectionCliRequest {
    database_url: String,
    actor_id: Uuid,
    event_file: PathBuf,
    new_claim_id: Uuid,
    corrects_edge_id: Uuid,
    evidence: Option<CorrectionEvidence>,
}

impl CorrectionCliRequest {
    #[must_use]
    pub fn database_url(&self) -> &str {
        &self.database_url
    }

    #[must_use]
    pub const fn actor_id(&self) -> Uuid {
        self.actor_id
    }

    #[must_use]
    pub fn event_file(&self) -> &Path {
        &self.event_file
    }

    #[must_use]
    pub const fn new_claim_id(&self) -> Uuid {
        self.new_claim_id
    }

    #[must_use]
    pub const fn corrects_edge_id(&self) -> Uuid {
        self.corrects_edge_id
    }

    #[must_use]
    pub const fn evidence(&self) -> Option<&CorrectionEvidence> {
        self.evidence.as_ref()
    }
}

impl Debug for CorrectionCliRequest {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CorrectionCliRequest([REDACTED])")
    }
}

/// Exact evidence identity for an optional correction-support edge.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct CorrectionEvidence {
    event_id: Uuid,
    reference_ordinal: u32,
    edge_id: Uuid,
}

impl Debug for CorrectionEvidence {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CorrectionEvidence([REDACTED])")
    }
}

impl CorrectionEvidence {
    #[must_use]
    pub const fn event_id(self) -> Uuid {
        self.event_id
    }

    #[must_use]
    pub const fn reference_ordinal(self) -> u32 {
        self.reference_ordinal
    }

    #[must_use]
    pub const fn edge_id(self) -> Uuid {
        self.edge_id
    }
}

/// Human or stable JSON correction rendering selected by the root CLI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CorrectionOutputMode {
    Human,
    Json,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CorrectionDisposition {
    Projected,
    AcceptedPendingProjection,
}

/// Canonical correction receipt returned by the Hub runner adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CorrectionReceipt {
    correction_event_id: Uuid,
    new_claim_id: Uuid,
    target_claim_id: Uuid,
    corrects_edge_id: Uuid,
    disposition: CorrectionDisposition,
}

impl CorrectionReceipt {
    /// Builds a receipt after the affected Belief was reprojected.
    ///
    /// # Errors
    ///
    /// Rejects non-v7 identities or reuse of the target Claim identity.
    pub fn projected(
        correction_event_id: Uuid,
        new_claim_id: Uuid,
        target_claim_id: Uuid,
        corrects_edge_id: Uuid,
    ) -> Result<Self, CorrectionCommandOperationError> {
        Self::new(
            correction_event_id,
            new_claim_id,
            target_claim_id,
            corrects_edge_id,
            CorrectionDisposition::Projected,
        )
    }

    /// Builds a receipt for committed history awaiting Belief reprojection.
    ///
    /// # Errors
    ///
    /// Rejects non-v7 identities or reuse of the target Claim identity.
    pub fn accepted_pending_projection(
        correction_event_id: Uuid,
        new_claim_id: Uuid,
        target_claim_id: Uuid,
        corrects_edge_id: Uuid,
    ) -> Result<Self, CorrectionCommandOperationError> {
        Self::new(
            correction_event_id,
            new_claim_id,
            target_claim_id,
            corrects_edge_id,
            CorrectionDisposition::AcceptedPendingProjection,
        )
    }

    fn new(
        correction_event_id: Uuid,
        new_claim_id: Uuid,
        target_claim_id: Uuid,
        corrects_edge_id: Uuid,
        disposition: CorrectionDisposition,
    ) -> Result<Self, CorrectionCommandOperationError> {
        let identifiers = [
            correction_event_id,
            new_claim_id,
            target_claim_id,
            corrects_edge_id,
        ];
        if identifiers
            .iter()
            .any(|identifier| !is_uuid_v7(*identifier))
            || new_claim_id == target_claim_id
        {
            return Err(CorrectionCommandOperationError::InvalidResult);
        }
        Ok(Self {
            correction_event_id,
            new_claim_id,
            target_claim_id,
            corrects_edge_id,
            disposition,
        })
    }

    const fn status(self) -> &'static str {
        match self.disposition {
            CorrectionDisposition::Projected => "PROJECTED",
            CorrectionDisposition::AcceptedPendingProjection => "ACCEPTED_PENDING_PROJECTION",
        }
    }

    const fn validation_status(self) -> &'static str {
        match self.disposition {
            CorrectionDisposition::Projected => "REVALIDATED_AND_PROJECTED",
            CorrectionDisposition::AcceptedPendingProjection => "REVALIDATION_NOT_PROVEN",
        }
    }
}

/// Stable redacted failure returned by the Hub correction adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CorrectionCommandOperationError {
    AuthorityUnavailable,
    Unauthorized,
    InvalidEvent,
    InvalidRequest,
    NotFound,
    Conflict,
    Database,
    InvalidResult,
}

impl CorrectionCommandOperationError {
    const fn code(self) -> &'static str {
        match self {
            Self::AuthorityUnavailable => "CORRECTION_AUTHORITY_UNAVAILABLE",
            Self::Unauthorized => "CORRECTION_UNAUTHORIZED",
            Self::InvalidEvent => "CORRECTION_EVENT_INVALID",
            Self::InvalidRequest => "CORRECTION_INVALID_REQUEST",
            Self::NotFound => "CORRECTION_TARGET_NOT_FOUND",
            Self::Conflict => "CORRECTION_CONFLICT",
            Self::Database => "CORRECTION_DATABASE_FAILED",
            Self::InvalidResult => "CORRECTION_RESULT_INVALID",
        }
    }

    const fn message(self) -> &'static str {
        match self {
            Self::AuthorityUnavailable => "correction authority is unavailable",
            Self::Unauthorized => "correction is not authorized",
            Self::InvalidEvent => "correction Event is invalid",
            Self::InvalidRequest => "correction request is invalid",
            Self::NotFound => "correction target was not found",
            Self::Conflict => "correction conflicts with stored history",
            Self::Database => "correction database operation failed",
            Self::InvalidResult => "correction result is invalid",
        }
    }
}

/// Fully rendered result for the root CLI to print and return.
#[derive(Debug, Eq, PartialEq)]
pub struct CorrectionCommandResult {
    exit_code: u8,
    stdout: Option<String>,
    stderr: Option<String>,
}

impl CorrectionCommandResult {
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        self.exit_code
    }

    #[must_use]
    pub fn stdout(&self) -> Option<&str> {
        self.stdout.as_deref()
    }

    #[must_use]
    pub fn stderr(&self) -> Option<&str> {
        self.stderr.as_deref()
    }
}

/// Stable CLI-side parsing failure.
#[derive(Debug, Eq, PartialEq)]
pub struct CorrectionCommandError {
    code: &'static str,
    message: &'static str,
    exit_code: u8,
}

impl CorrectionCommandError {
    const fn usage(message: &'static str) -> Self {
        Self {
            code: "INVALID_ARGUMENT",
            message,
            exit_code: 2,
        }
    }

    const fn operation(code: &'static str, message: &'static str) -> Self {
        Self {
            code,
            message,
            exit_code: 1,
        }
    }

    #[must_use]
    pub const fn code(&self) -> &'static str {
        self.code
    }

    #[must_use]
    pub const fn message(&self) -> &'static str {
        self.message
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        self.exit_code
    }
}

/// Parses all CLI-owned correction inputs without reading the signed Event file.
///
/// The database URL is loaded only from the named environment variable. The
/// execution seam later performs bounded reading and schema binding before it
/// invokes the injected runner.
///
/// # Errors
///
/// Returns a stable usage or operation error for malformed, missing, duplicate,
/// over-budget, or unavailable inputs.
pub fn parse_correct_memory<E>(
    arguments: &[String],
    environment: E,
) -> Result<CorrectionCliRequest, CorrectionCommandError>
where
    E: Fn(&OsStr) -> Option<OsString>,
{
    if arguments.len() > MAX_ARGUMENTS
        || arguments
            .iter()
            .any(|argument| argument.len() > MAX_ARGUMENT_BYTES)
        || !arguments.len().is_multiple_of(2)
    {
        return Err(CorrectionCommandError::usage("invalid correction options"));
    }
    let allowed = [
        "--event-file",
        "--actor-id",
        "--new-claim-id",
        "--corrects-edge-id",
        "--evidence-event-id",
        "--evidence-ordinal",
        "--evidence-edge-id",
        "--database-url-env",
    ];
    let mut options = BTreeMap::new();
    for pair in arguments.chunks_exact(2) {
        if !allowed.contains(&pair[0].as_str()) {
            return Err(CorrectionCommandError::usage("unknown correction option"));
        }
        if pair[1].is_empty() || options.insert(pair[0].as_str(), pair[1].as_str()).is_some() {
            return Err(CorrectionCommandError::usage(
                "invalid or duplicate correction option",
            ));
        }
    }

    let event_file_value = required(&options, "--event-file")?;
    let event_file = PathBuf::from(event_file_value);
    if event_file_value.chars().any(char::is_control)
        || event_file.as_os_str().is_empty()
        || event_file.file_name().is_none()
    {
        return Err(CorrectionCommandError::usage(
            "correction Event file path is invalid",
        ));
    }
    let actor_id = required_uuid(&options, "--actor-id")?;
    let new_claim_id = required_uuid(&options, "--new-claim-id")?;
    let corrects_edge_id = required_uuid(&options, "--corrects-edge-id")?;
    let evidence = parse_evidence(&options)?;
    let environment_name = required(&options, "--database-url-env")?;
    if !valid_environment_name(environment_name) {
        return Err(CorrectionCommandError::usage(
            "database URL environment name is invalid",
        ));
    }
    let database_url = environment(OsStr::new(environment_name))
        .ok_or_else(|| {
            CorrectionCommandError::operation(
                "CORRECTION_DATABASE_URL_UNAVAILABLE",
                "correction database URL is unavailable",
            )
        })?
        .into_string()
        .map_err(|_| {
            CorrectionCommandError::operation(
                "CORRECTION_DATABASE_URL_INVALID",
                "correction database URL is invalid",
            )
        })?;
    if database_url.is_empty()
        || database_url.len() > MAX_DATABASE_URL_BYTES
        || database_url.bytes().any(|byte| byte.is_ascii_control())
        || Config::from_str(&database_url).is_err()
    {
        return Err(CorrectionCommandError::operation(
            "CORRECTION_DATABASE_URL_INVALID",
            "correction database URL is invalid",
        ));
    }

    Ok(CorrectionCliRequest {
        database_url,
        actor_id,
        event_file,
        new_claim_id,
        corrects_edge_id,
        evidence,
    })
}

/// Executes CLI parsing, bounded Event reading, Hub candidate binding, one Hub
/// runner call, receipt binding, and rendering.
///
/// [`CorrectionCandidate::decode`] binds the exact Event's semantic fields and
/// principal to the parsed actor. The runner remains responsible for integrity,
/// source-policy, current-Authority, and durable admission before appending any
/// correction history.
pub async fn run_correct_memory<E, C, F>(
    arguments: &[String],
    output_mode: CorrectionOutputMode,
    environment: E,
    correct: C,
) -> CorrectionCommandResult
where
    E: Fn(&OsStr) -> Option<OsString>,
    C: FnOnce(CorrectionCliRequest, CorrectionCandidate) -> F,
    F: Future<Output = Result<CorrectionReceipt, CorrectionCommandOperationError>>,
{
    let request = match parse_correct_memory(arguments, environment) {
        Ok(request) => request,
        Err(error) => return rendered_error(error.code(), error.message(), error.exit_code()),
    };
    let expected_new_claim_id = request.new_claim_id;
    let expected_corrects_edge_id = request.corrects_edge_id;
    let candidate = match decode_candidate(&request) {
        Ok(candidate) => candidate,
        Err(error) => return rendered_error(error.code(), error.message(), 1),
    };
    let expected_correction_event_id =
        Uuid::from_bytes(candidate.correction_event_id().into_bytes());
    let expected_target_claim_id = Uuid::from_bytes(candidate.target_claim_id().into_bytes());
    let receipt = match correct(request, candidate).await {
        Ok(receipt)
            if receipt.correction_event_id == expected_correction_event_id
                && receipt.new_claim_id == expected_new_claim_id
                && receipt.target_claim_id == expected_target_claim_id
                && receipt.corrects_edge_id == expected_corrects_edge_id =>
        {
            receipt
        }
        Ok(_) => {
            let error = CorrectionCommandOperationError::InvalidResult;
            return rendered_error(error.code(), error.message(), 1);
        }
        Err(error) => return rendered_error(error.code(), error.message(), 1),
    };
    let value = json!({
        "command": "correct.memory",
        "correction_event_id": receipt.correction_event_id.to_string(),
        "corrects_edge_id": receipt.corrects_edge_id.to_string(),
        "new_claim_id": receipt.new_claim_id.to_string(),
        "new_claim_validation_status": receipt.validation_status(),
        "original_claim_preserved": true,
        "relation": "CORRECTS",
        "status": receipt.status(),
        "target_claim_id": receipt.target_claim_id.to_string(),
    });
    let human = format!(
        "memory correction {}: original claim {} remains preserved; new claim {} validation={}; event={} edge={}",
        receipt.status(),
        receipt.target_claim_id,
        receipt.new_claim_id,
        receipt.validation_status(),
        receipt.correction_event_id,
        receipt.corrects_edge_id,
    );
    CorrectionCommandResult {
        exit_code: 0,
        stdout: Some(match output_mode {
            CorrectionOutputMode::Human => human,
            CorrectionOutputMode::Json => value.to_string(),
        }),
        stderr: None,
    }
}

fn decode_candidate(
    request: &CorrectionCliRequest,
) -> Result<CorrectionCandidate, CorrectionCommandOperationError> {
    let input = read_input(InputKind::Event, request.event_file())
        .map_err(|_| CorrectionCommandOperationError::InvalidEvent)?;
    let exact_event_wire = input
        .event_wires
        .into_iter()
        .next()
        .ok_or(CorrectionCommandOperationError::InvalidEvent)?;
    let actor_id = ActorId::from_bytes(*request.actor_id.as_bytes())
        .map_err(|_| CorrectionCommandOperationError::InvalidRequest)?;
    let new_claim_id = ClaimId::from_bytes(*request.new_claim_id.as_bytes())
        .map_err(|_| CorrectionCommandOperationError::InvalidRequest)?;
    let corrects_edge_id = EdgeId::from_bytes(*request.corrects_edge_id.as_bytes())
        .map_err(|_| CorrectionCommandOperationError::InvalidRequest)?;
    let evidence = request
        .evidence
        .map(|evidence| {
            let event_id = EventId::from_bytes(*evidence.event_id.as_bytes())
                .map_err(|_| CorrectionCommandOperationError::InvalidRequest)?;
            let edge_id = EdgeId::from_bytes(*evidence.edge_id.as_bytes())
                .map_err(|_| CorrectionCommandOperationError::InvalidRequest)?;
            let reference = EventEvidenceReferenceKey::new(event_id, evidence.reference_ordinal)
                .map_err(|_| CorrectionCommandOperationError::InvalidRequest)?;
            Ok(HubCorrectionEvidence::new(edge_id, reference))
        })
        .transpose()?;
    let ids = CorrectionIds::new(new_claim_id, corrects_edge_id, evidence)
        .map_err(map_hub_correction_error)?;
    let candidate = CorrectionCandidate::decode(exact_event_wire, actor_id, ids)
        .map_err(map_hub_correction_error)?;
    if candidate.ids().new_claim_id() == candidate.target_claim_id() {
        return Err(CorrectionCommandOperationError::InvalidRequest);
    }
    Ok(candidate)
}

const fn map_hub_correction_error(error: CorrectionError) -> CorrectionCommandOperationError {
    match error {
        CorrectionError::InvalidEvent => CorrectionCommandOperationError::InvalidEvent,
        CorrectionError::InvalidRequest => CorrectionCommandOperationError::InvalidRequest,
        CorrectionError::AuthorityUnavailable => {
            CorrectionCommandOperationError::AuthorityUnavailable
        }
        CorrectionError::Unauthorized => CorrectionCommandOperationError::Unauthorized,
        CorrectionError::NotFound => CorrectionCommandOperationError::NotFound,
        CorrectionError::Conflict => CorrectionCommandOperationError::Conflict,
        CorrectionError::Database => CorrectionCommandOperationError::Database,
        _ => CorrectionCommandOperationError::InvalidResult,
    }
}

fn rendered_error(
    code: &'static str,
    message: &'static str,
    exit_code: u8,
) -> CorrectionCommandResult {
    CorrectionCommandResult {
        exit_code,
        stdout: None,
        stderr: Some(json!({"error": {"code": code, "message": message}}).to_string()),
    }
}

#[must_use]
pub const fn correct_memory_help() -> &'static str {
    USAGE
}

fn required<'a>(
    options: &'a BTreeMap<&str, &str>,
    name: &str,
) -> Result<&'a str, CorrectionCommandError> {
    options
        .get(name)
        .copied()
        .ok_or_else(|| CorrectionCommandError::usage("required correction option is missing"))
}

fn required_uuid(
    options: &BTreeMap<&str, &str>,
    name: &str,
) -> Result<Uuid, CorrectionCommandError> {
    parse_uuid_value(required(options, name)?)
}

fn parse_evidence(
    options: &BTreeMap<&str, &str>,
) -> Result<Option<CorrectionEvidence>, CorrectionCommandError> {
    let values = (
        options.get("--evidence-event-id"),
        options.get("--evidence-ordinal"),
        options.get("--evidence-edge-id"),
    );
    match values {
        (None, None, None) => Ok(None),
        (Some(event_id), Some(reference_ordinal), Some(edge_id)) => {
            let event_id = parse_uuid_value(event_id)?;
            let edge_id = parse_uuid_value(edge_id)?;
            let reference_ordinal = reference_ordinal.parse().map_err(|_| {
                CorrectionCommandError::usage("evidence ordinal must be an unsigned integer")
            })?;
            if reference_ordinal > MAX_EVENT_EVIDENCE_REFERENCE_ORDINAL {
                return Err(CorrectionCommandError::usage(
                    "evidence ordinal must be between 0 and 255",
                ));
            }
            Ok(Some(CorrectionEvidence {
                event_id,
                reference_ordinal,
                edge_id,
            }))
        }
        _ => Err(CorrectionCommandError::usage(
            "evidence event ID, ordinal, and edge ID must be supplied together",
        )),
    }
}

fn parse_uuid_value(value: &str) -> Result<Uuid, CorrectionCommandError> {
    let parsed = Uuid::parse_str(value)
        .map_err(|_| CorrectionCommandError::usage("correction ID must be a canonical UUIDv7"))?;
    if parsed.to_string() != value || !is_uuid_v7(parsed) {
        return Err(CorrectionCommandError::usage(
            "correction ID must be a canonical UUIDv7",
        ));
    }
    Ok(parsed)
}

fn is_uuid_v7(value: Uuid) -> bool {
    value.get_version_num() == 7 && value.get_variant() == Variant::RFC4122
}

fn valid_environment_name(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_ENVIRONMENT_NAME_BYTES {
        return false;
    }
    let mut bytes = value.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}
