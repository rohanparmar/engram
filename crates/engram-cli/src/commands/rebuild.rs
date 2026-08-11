use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt::{self, Debug, Formatter};
use std::fs::{self, File, OpenOptions};
use std::future::Future;
use std::io::{Read, Write};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{DateTime, FixedOffset};
use engram_core::claim::ExactTimestamp;
use engram_hub::claims::ClaimStoreContext;
use serde_json::json;
use tokio_postgres::config::Host;
use tokio_postgres::Config;
use uuid::{Uuid, Variant};
use zeroize::{Zeroize, Zeroizing};

const MAX_ARGUMENTS: usize = 16;
const MAX_ARGUMENT_BYTES: usize = 16 * 1024;
const MAX_DATABASE_URL_BYTES: usize = 16 * 1024;
const MAX_ENVIRONMENT_NAME_BYTES: usize = 128;
const MAX_REPORT_BYTES: usize = 1024 * 1024;
const SIGNING_SEED_BYTES: u64 = 32;
const REPORT_TEMP_ATTEMPTS: u64 = 16;
const USAGE: &str = "Usage: engram rebuild beliefs verify --tenant-id <uuidv7> --site-id <uuidv7> --actor-id <uuidv7> --purpose <purpose> --database-url-env <name> --signing-seed <32-byte-file> [--recorded-through <RFC3339>] --report <path> [--json]";

static REPORT_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Parsed, bounded inputs for one scoped Belief-rebuild verification.
pub struct RebuildCliRequest {
    database_url: String,
    context: ClaimStoreContext,
    recorded_through: Option<ExactTimestamp>,
    signing_seed: [u8; 32],
    report_path: PathBuf,
}

impl Drop for RebuildCliRequest {
    fn drop(&mut self) {
        self.signing_seed.zeroize();
    }
}

impl RebuildCliRequest {
    #[must_use]
    pub fn database_url(&self) -> &str {
        &self.database_url
    }

    #[must_use]
    pub const fn context(&self) -> &ClaimStoreContext {
        &self.context
    }

    #[must_use]
    pub const fn recorded_through(&self) -> Option<ExactTimestamp> {
        self.recorded_through
    }

    #[must_use]
    pub const fn signing_seed(&self) -> &[u8; 32] {
        &self.signing_seed
    }

    #[must_use]
    pub fn report_path(&self) -> &Path {
        &self.report_path
    }
}

impl Debug for RebuildCliRequest {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let recorded_through = self
            .recorded_through
            .map(|value| (value.seconds(), value.nanos()));
        formatter
            .debug_struct("RebuildCliRequest")
            .field("database_url", &"[REDACTED]")
            .field("context", &self.context)
            .field("recorded_through", &recorded_through)
            .field("signing_seed", &"[REDACTED]")
            .field("report_path", &"[REDACTED]")
            .finish()
    }
}

/// Human or stable JSON command rendering selected by the root CLI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RebuildOutputMode {
    Human,
    Json,
}

/// Service result adapted to the CLI without exposing persistence internals.
pub enum RebuildVerification {
    VerifiedCurrent {
        signed_report: Box<[u8]>,
        checked_beliefs: u64,
    },
    VerifiedHistorical {
        signed_report: Box<[u8]>,
        checked_beliefs: u64,
    },
    Diverged {
        signed_report: Box<[u8]>,
        checked_beliefs: u64,
        first_divergent_belief_id: Uuid,
    },
}

impl RebuildVerification {
    /// Builds a verified-current result after the projection module signs it.
    ///
    /// # Errors
    ///
    /// Rejects an empty or over-budget signed report.
    pub fn verified_current(
        signed_report: impl Into<Box<[u8]>>,
        checked_beliefs: u64,
    ) -> Result<Self, RebuildCommandOperationError> {
        let signed_report = signed_report.into();
        validate_report(&signed_report)?;
        Ok(Self::VerifiedCurrent {
            signed_report,
            checked_beliefs,
        })
    }

    /// Builds a verified historical result that is never promotion-eligible.
    ///
    /// # Errors
    ///
    /// Rejects an empty or over-budget signed report.
    pub fn verified_historical(
        signed_report: impl Into<Box<[u8]>>,
        checked_beliefs: u64,
    ) -> Result<Self, RebuildCommandOperationError> {
        let signed_report = signed_report.into();
        validate_report(&signed_report)?;
        Ok(Self::VerifiedHistorical {
            signed_report,
            checked_beliefs,
        })
    }

    /// Builds a divergent result containing its first deterministic witness.
    ///
    /// # Errors
    ///
    /// Rejects an empty or over-budget signed report or a non-v7 Belief ID.
    pub fn diverged(
        signed_report: impl Into<Box<[u8]>>,
        checked_beliefs: u64,
        first_divergent_belief_id: Uuid,
    ) -> Result<Self, RebuildCommandOperationError> {
        let signed_report = signed_report.into();
        validate_report(&signed_report)?;
        if !is_uuid_v7(first_divergent_belief_id) {
            return Err(RebuildCommandOperationError::InvalidResult);
        }
        Ok(Self::Diverged {
            signed_report,
            checked_beliefs,
            first_divergent_belief_id,
        })
    }
}

impl Debug for RebuildVerification {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let (status, report_len, checked_beliefs) = match self {
            Self::VerifiedCurrent {
                signed_report,
                checked_beliefs,
            } => ("VERIFIED_CURRENT", signed_report.len(), checked_beliefs),
            Self::VerifiedHistorical {
                signed_report,
                checked_beliefs,
            } => ("VERIFIED_HISTORICAL", signed_report.len(), checked_beliefs),
            Self::Diverged {
                signed_report,
                checked_beliefs,
                ..
            } => ("DIVERGED", signed_report.len(), checked_beliefs),
        };
        formatter
            .debug_struct("RebuildVerification")
            .field("status", &status)
            .field("signed_report_bytes", &report_len)
            .field("checked_beliefs", checked_beliefs)
            .finish_non_exhaustive()
    }
}

/// Stable redacted failure returned by the projection-module adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RebuildCommandOperationError {
    InvalidRequest,
    InputLimitExceeded,
    NotFound,
    Projection,
    Database,
    InvalidStoredState,
    Signing,
    InvalidResult,
}

impl RebuildCommandOperationError {
    const fn code(self) -> &'static str {
        match self {
            Self::InvalidRequest => "REBUILD_INVALID_REQUEST",
            Self::InputLimitExceeded => "REBUILD_INPUT_LIMIT_EXCEEDED",
            Self::NotFound => "REBUILD_SCOPE_NOT_FOUND",
            Self::Projection => "REBUILD_PROJECTION_FAILED",
            Self::Database => "REBUILD_DATABASE_FAILED",
            Self::InvalidStoredState => "REBUILD_STORED_STATE_INVALID",
            Self::Signing => "REBUILD_REPORT_SIGNING_FAILED",
            Self::InvalidResult => "REBUILD_RESULT_INVALID",
        }
    }

    const fn message(self) -> &'static str {
        match self {
            Self::InvalidRequest => "belief rebuild request is invalid",
            Self::InputLimitExceeded => "belief rebuild input exceeds its bounded limit",
            Self::NotFound => "belief rebuild scope was not found",
            Self::Projection => "belief reconstruction failed",
            Self::Database => "belief rebuild database operation failed",
            Self::InvalidStoredState => "belief rebuild durable state is invalid",
            Self::Signing => "belief rebuild report signing failed",
            Self::InvalidResult => "belief rebuild result is invalid",
        }
    }
}

/// Fully rendered result for the root CLI to print and return.
#[derive(Debug, Eq, PartialEq)]
pub struct RebuildCommandResult {
    exit_code: u8,
    stdout: Option<String>,
    stderr: Option<String>,
}

impl RebuildCommandResult {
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

/// Stable CLI-side parsing and report-I/O failure.
#[derive(Debug, Eq, PartialEq)]
pub struct RebuildCommandError {
    code: &'static str,
    message: &'static str,
    exit_code: u8,
}

impl RebuildCommandError {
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

/// Parses all CLI-owned trust-boundary inputs.
///
/// The database URL is loaded only from the named environment variable. Raw
/// URL arguments are unknown options and fail before any secret-file read.
///
/// # Errors
///
/// Returns a stable usage or input error for malformed, missing, duplicate, or
/// over-budget options, scope, timestamp, environment value, or signing seed.
pub fn parse_rebuild_beliefs_verify<E>(
    arguments: &[String],
    environment: E,
) -> Result<RebuildCliRequest, RebuildCommandError>
where
    E: Fn(&OsStr) -> Option<OsString>,
{
    if arguments.len() > MAX_ARGUMENTS
        || arguments
            .iter()
            .any(|argument| argument.len() > MAX_ARGUMENT_BYTES)
        || !arguments.len().is_multiple_of(2)
    {
        return Err(RebuildCommandError::usage("invalid rebuild options"));
    }
    let allowed = [
        "--tenant-id",
        "--site-id",
        "--actor-id",
        "--purpose",
        "--database-url-env",
        "--signing-seed",
        "--recorded-through",
        "--report",
    ];
    let mut options = BTreeMap::new();
    for pair in arguments.chunks_exact(2) {
        if !allowed.contains(&pair[0].as_str()) {
            return Err(RebuildCommandError::usage("unknown rebuild option"));
        }
        if pair[1].is_empty() || options.insert(pair[0].as_str(), pair[1].as_str()).is_some() {
            return Err(RebuildCommandError::usage(
                "invalid or duplicate rebuild option",
            ));
        }
    }

    let tenant_id = required_uuid(&options, "--tenant-id")?;
    let site_id = required_uuid(&options, "--site-id")?;
    let actor_id = required_uuid(&options, "--actor-id")?;
    let purpose = required(&options, "--purpose")?;
    let context = ClaimStoreContext::new(tenant_id, site_id, actor_id, purpose)
        .map_err(|_| RebuildCommandError::usage("invalid rebuild scope"))?;
    let environment_name = required(&options, "--database-url-env")?;
    if !valid_environment_name(environment_name) {
        return Err(RebuildCommandError::usage(
            "database URL environment name is invalid",
        ));
    }
    let database_url = environment(OsStr::new(environment_name))
        .ok_or_else(|| {
            RebuildCommandError::operation(
                "REBUILD_DATABASE_URL_UNAVAILABLE",
                "belief rebuild database URL is unavailable",
            )
        })?
        .into_string()
        .map_err(|_| {
            RebuildCommandError::operation(
                "REBUILD_DATABASE_URL_INVALID",
                "belief rebuild database URL is invalid",
            )
        })?;
    if database_url.is_empty()
        || database_url.len() > MAX_DATABASE_URL_BYTES
        || database_url.bytes().any(|byte| byte.is_ascii_control())
        || !is_local_database_url(&database_url)
    {
        return Err(RebuildCommandError::operation(
            "REBUILD_DATABASE_URL_INVALID",
            "belief rebuild database URL is invalid",
        ));
    }
    let recorded_through = options
        .get("--recorded-through")
        .map(|value| parse_recorded_through(value))
        .transpose()?;
    let signing_seed = read_signing_seed(Path::new(required(&options, "--signing-seed")?))?;
    let report_path = PathBuf::from(required(&options, "--report")?);
    validate_report_path(&report_path)?;

    Ok(RebuildCliRequest {
        database_url,
        context,
        recorded_through,
        signing_seed,
        report_path,
    })
}

fn is_local_database_url(database_url: &str) -> bool {
    let Ok(config) = Config::from_str(database_url) else {
        return false;
    };
    let hosts_are_local = !config.get_hosts().is_empty()
        && config.get_hosts().iter().all(|host| match host {
            Host::Tcp(hostname) => hostname
                .parse::<IpAddr>()
                .is_ok_and(|address| address.is_loopback()),
            #[cfg(unix)]
            Host::Unix(_) => true,
        });
    hosts_are_local && config.get_hostaddrs().iter().all(IpAddr::is_loopback)
}

/// Executes the CLI-owned parse, projection adapter, report-write, and rendering
/// flow. The root binary supplies one closure that adapts projection-engine
/// public types to [`RebuildVerification`].
pub async fn run_rebuild_beliefs_verify<E, V, F>(
    arguments: &[String],
    output_mode: RebuildOutputMode,
    environment: E,
    verify: V,
) -> RebuildCommandResult
where
    E: Fn(&OsStr) -> Option<OsString>,
    V: FnOnce(RebuildCliRequest) -> F,
    F: Future<Output = Result<RebuildVerification, RebuildCommandOperationError>>,
{
    let request = match parse_rebuild_beliefs_verify(arguments, environment) {
        Ok(request) => request,
        Err(error) => return rendered_error(error.code(), error.message(), error.exit_code()),
    };
    let report_path = request.report_path().to_path_buf();
    let verification = match verify(request).await {
        Ok(verification) => verification,
        Err(error) => return rendered_error(error.code(), error.message(), 1),
    };
    let (signed_report, checked_beliefs, status, first_divergent, exit_code) = match verification {
        RebuildVerification::VerifiedCurrent {
            signed_report,
            checked_beliefs,
        } => (signed_report, checked_beliefs, "VERIFIED_CURRENT", None, 0),
        RebuildVerification::VerifiedHistorical {
            signed_report,
            checked_beliefs,
        } => (
            signed_report,
            checked_beliefs,
            "VERIFIED_HISTORICAL",
            None,
            0,
        ),
        RebuildVerification::Diverged {
            signed_report,
            checked_beliefs,
            first_divergent_belief_id,
        } => (
            signed_report,
            checked_beliefs,
            "DIVERGED",
            Some(first_divergent_belief_id),
            3,
        ),
    };
    if let Err(error) = write_report_atomic(&report_path, &signed_report) {
        return rendered_error(error.code(), error.message(), 1);
    }
    let value = json!({
        "checked_beliefs": checked_beliefs.to_string(),
        "command": "rebuild.beliefs.verify",
        "first_divergent_belief_id": first_divergent.map(|value| value.to_string()),
        "report": report_path,
        "status": status,
    });
    let human = match first_divergent {
        Some(belief_id) => format!(
            "belief rebuild DIVERGED: checked={checked_beliefs} first_divergent_belief_id={belief_id} report={}",
            report_path.display()
        ),
        None => format!(
            "belief rebuild {status}: checked={checked_beliefs} report={}", report_path.display()
        ),
    };
    RebuildCommandResult {
        exit_code,
        stdout: Some(match output_mode {
            RebuildOutputMode::Human => human,
            RebuildOutputMode::Json => value.to_string(),
        }),
        stderr: None,
    }
}

fn required<'a>(
    options: &'a BTreeMap<&str, &str>,
    name: &str,
) -> Result<&'a str, RebuildCommandError> {
    options
        .get(name)
        .copied()
        .ok_or_else(|| RebuildCommandError::usage("required rebuild option is missing"))
}

fn required_uuid(options: &BTreeMap<&str, &str>, name: &str) -> Result<Uuid, RebuildCommandError> {
    let value = required(options, name)?;
    let parsed = Uuid::parse_str(value)
        .map_err(|_| RebuildCommandError::usage("rebuild ID must be a canonical UUIDv7"))?;
    if parsed.to_string() != value || !is_uuid_v7(parsed) {
        return Err(RebuildCommandError::usage(
            "rebuild ID must be a canonical UUIDv7",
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

fn parse_recorded_through(value: &str) -> Result<ExactTimestamp, RebuildCommandError> {
    let parsed: DateTime<FixedOffset> = DateTime::parse_from_rfc3339(value)
        .map_err(|_| RebuildCommandError::usage("recorded-through must be RFC3339"))?;
    ExactTimestamp::new(parsed.timestamp(), parsed.timestamp_subsec_nanos())
        .map_err(|_| RebuildCommandError::usage("recorded-through is outside the exact time range"))
}

fn read_signing_seed(path: &Path) -> Result<[u8; 32], RebuildCommandError> {
    let path_metadata = path.symlink_metadata().map_err(|_| {
        RebuildCommandError::operation(
            "REBUILD_SIGNING_SEED_UNAVAILABLE",
            "belief rebuild signing seed is unavailable",
        )
    })?;
    if path_metadata.file_type().is_symlink() || !path_metadata.is_file() {
        return Err(RebuildCommandError::operation(
            "REBUILD_SIGNING_SEED_INVALID",
            "belief rebuild signing seed must be an exact 32-byte file",
        ));
    }
    let mut file = File::open(path).map_err(|_| {
        RebuildCommandError::operation(
            "REBUILD_SIGNING_SEED_UNAVAILABLE",
            "belief rebuild signing seed is unavailable",
        )
    })?;
    let opened_metadata = file.metadata().map_err(|_| {
        RebuildCommandError::operation(
            "REBUILD_SIGNING_SEED_UNAVAILABLE",
            "belief rebuild signing seed is unavailable",
        )
    })?;
    if !opened_metadata.is_file()
        || !same_file_identity(&path_metadata, &opened_metadata)
        || opened_metadata.len() != SIGNING_SEED_BYTES
        || !signing_seed_permissions_are_private(&opened_metadata)
    {
        return Err(RebuildCommandError::operation(
            "REBUILD_SIGNING_SEED_INVALID",
            "belief rebuild signing seed must be an exact private 32-byte file",
        ));
    }
    let mut seed = Zeroizing::new([0_u8; 32]);
    file.read_exact(seed.as_mut()).map_err(|_| {
        RebuildCommandError::operation(
            "REBUILD_SIGNING_SEED_INVALID",
            "belief rebuild signing seed must be an exact 32-byte file",
        )
    })?;
    let mut trailing = [0_u8; 1];
    if file.read(&mut trailing).map_err(|_| {
        RebuildCommandError::operation(
            "REBUILD_SIGNING_SEED_INVALID",
            "belief rebuild signing seed must be an exact 32-byte file",
        )
    })? != 0
    {
        return Err(RebuildCommandError::operation(
            "REBUILD_SIGNING_SEED_INVALID",
            "belief rebuild signing seed must be an exact 32-byte file",
        ));
    }
    Ok(*seed)
}

#[cfg(unix)]
fn same_file_identity(before: &fs::Metadata, opened: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;

    before.dev() == opened.dev() && before.ino() == opened.ino()
}

#[cfg(not(unix))]
const fn same_file_identity(_: &fs::Metadata, _: &fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn signing_seed_permissions_are_private(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;

    // Divisibility by 0o100 means the group/other permission bits are zero.
    metadata.mode().is_multiple_of(0o100)
}

#[cfg(not(unix))]
const fn signing_seed_permissions_are_private(_: &fs::Metadata) -> bool {
    false
}

fn validate_report(report: &[u8]) -> Result<(), RebuildCommandOperationError> {
    if report.is_empty() || report.len() > MAX_REPORT_BYTES {
        Err(RebuildCommandOperationError::InvalidResult)
    } else {
        Ok(())
    }
}

fn validate_report_path(path: &Path) -> Result<(), RebuildCommandError> {
    if path.file_name().is_none() || path.as_os_str().is_empty() {
        return Err(RebuildCommandError::usage("report path is invalid"));
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(RebuildCommandError::operation(
            "REBUILD_REPORT_DIRECTORY_UNAVAILABLE",
            "belief rebuild report directory is unavailable",
        ));
    }
    Ok(())
}

fn write_report_atomic(path: &Path, report: &[u8]) -> Result<(), RebuildCommandError> {
    if report.is_empty() || report.len() > MAX_REPORT_BYTES {
        return Err(RebuildCommandError::operation(
            "REBUILD_REPORT_INVALID",
            "belief rebuild signed report is invalid",
        ));
    }
    validate_report_path(path)?;
    if path.exists() {
        return Err(report_exists());
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path.file_name().ok_or_else(|| {
        RebuildCommandError::operation(
            "REBUILD_REPORT_WRITE_FAILED",
            "belief rebuild report could not be written",
        )
    })?;
    let mut temporary = None;
    for _ in 0..REPORT_TEMP_ATTEMPTS {
        let sequence = REPORT_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let mut temporary_name = file_name.to_os_string();
        temporary_name.push(format!(".{}.{}.tmp", std::process::id(), sequence));
        let candidate = parent.join(temporary_name);
        match OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&candidate)
        {
            Ok(file) => {
                temporary = Some((candidate, file));
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(report_write_failed()),
        }
    }
    let Some((temporary_path, mut temporary_file)) = temporary else {
        return Err(report_write_failed());
    };
    let persisted = (|| {
        temporary_file
            .write_all(report)
            .and_then(|()| temporary_file.sync_all())?;
        drop(temporary_file);
        fs::hard_link(&temporary_path, path)?;
        File::open(parent)?.sync_all()?;
        fs::remove_file(&temporary_path)?;
        File::open(parent)?.sync_all()
    })();
    if let Err(error) = persisted {
        let _ = fs::remove_file(&temporary_path);
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            return Err(report_exists());
        }
        return Err(report_write_failed());
    }
    Ok(())
}

const fn report_exists() -> RebuildCommandError {
    RebuildCommandError::operation(
        "REBUILD_REPORT_EXISTS",
        "belief rebuild report already exists",
    )
}

const fn report_write_failed() -> RebuildCommandError {
    RebuildCommandError::operation(
        "REBUILD_REPORT_WRITE_FAILED",
        "belief rebuild report could not be written",
    )
}

fn rendered_error(
    code: &'static str,
    message: &'static str,
    exit_code: u8,
) -> RebuildCommandResult {
    RebuildCommandResult {
        exit_code,
        stdout: None,
        stderr: Some(json!({"error": {"code": code, "message": message}}).to_string()),
    }
}

#[must_use]
pub const fn rebuild_beliefs_verify_help() -> &'static str {
    USAGE
}
