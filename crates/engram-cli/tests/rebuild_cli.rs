#[path = "../src/commands/rebuild.rs"]
mod rebuild;

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rebuild::{
    parse_rebuild_beliefs_verify, rebuild_beliefs_verify_help, run_rebuild_beliefs_verify,
    RebuildCommandOperationError, RebuildOutputMode, RebuildVerification,
};
use uuid::Uuid;

const TENANT_ID: &str = "01890f47-e7c1-7cc6-8000-000000000001";
const SITE_ID: &str = "01890f47-e7c1-7cc6-8000-000000000002";
const ACTOR_ID: &str = "01890f47-e7c1-7cc6-8000-000000000003";
const BELIEF_ID: &str = "01890f47-e7c1-7cc6-8000-000000000004";
const DATABASE_URL: &str = "postgresql://rebuild@127.0.0.1/engram";
const REMOTE_DATABASE_URL: &str = "postgresql://rebuild@198.51.100.3/engram";
const DATABASE_ENV: &str = "ENGRAM_REBUILD_DATABASE_URL";

static FIXTURE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct FixtureDirectory(PathBuf);

impl FixtureDirectory {
    fn new(label: &str) -> Self {
        let sequence = FIXTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "engram-rebuild-cli-{label}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create isolated CLI fixture directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for FixtureDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn no_environment(_: &OsStr) -> Option<OsString> {
    None
}

#[test]
fn raw_database_url_option_is_rejected() {
    let arguments = vec![
        "--database-url".to_owned(),
        "postgresql://secret@example.invalid/engram".to_owned(),
    ];

    let error = parse_rebuild_beliefs_verify(&arguments, no_environment)
        .expect_err("raw database URLs must not be accepted on the command line");

    assert_eq!(error.code(), "INVALID_ARGUMENT");
    assert_eq!(error.exit_code(), 2);
}

fn valid_arguments(seed: &Path, report: &Path) -> Vec<String> {
    [
        "--tenant-id",
        TENANT_ID,
        "--site-id",
        SITE_ID,
        "--actor-id",
        ACTOR_ID,
        "--purpose",
        "rebuild-verification",
        "--database-url-env",
        DATABASE_ENV,
        "--signing-seed",
        seed.to_str().expect("fixture seed path is UTF-8"),
        "--recorded-through",
        "2026-08-11T16:17:18.123456789+05:30",
        "--report",
        report.to_str().expect("fixture report path is UTF-8"),
    ]
    .map(str::to_owned)
    .to_vec()
}

fn database_environment(name: &OsStr) -> Option<OsString> {
    (name == OsStr::new(DATABASE_ENV)).then(|| OsString::from(DATABASE_URL))
}

fn remote_database_environment(name: &OsStr) -> Option<OsString> {
    (name == OsStr::new(DATABASE_ENV)).then(|| OsString::from(REMOTE_DATABASE_URL))
}

fn write_seed(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).expect("write signing seed fixture");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .expect("make signing seed private");
    }
}

#[test]
fn valid_inputs_load_database_and_exact_seed_out_of_band() {
    let fixture = FixtureDirectory::new("valid-input");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 32]);

    let request = parse_rebuild_beliefs_verify(
        &valid_arguments(&seed_path, &report_path),
        database_environment,
    )
    .expect("valid exact rebuild inputs");

    assert_eq!(request.database_url(), DATABASE_URL);
    assert_eq!(request.context().tenant_id().to_string(), TENANT_ID);
    assert_eq!(request.context().site_id().to_string(), SITE_ID);
    assert_eq!(request.context().actor_id().to_string(), ACTOR_ID);
    assert_eq!(request.context().purpose(), "rebuild-verification");
    assert_eq!(request.signing_seed(), &[0x42; 32]);
    assert_eq!(request.report_path(), report_path);
    let recorded_through = request
        .recorded_through()
        .expect("recorded-through was supplied");
    assert_eq!(recorded_through.seconds(), 1_786_445_238);
    assert_eq!(recorded_through.nanos(), 123_456_789);
    let debug = format!("{request:?}");
    assert!(!debug.contains(DATABASE_URL));
    assert!(!debug.contains("42424242"));
}

#[test]
fn no_tls_candidate_rejects_nonlocal_database_endpoints() {
    let fixture = FixtureDirectory::new("remote-database");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 32]);

    let error = parse_rebuild_beliefs_verify(
        &valid_arguments(&seed_path, &report_path),
        remote_database_environment,
    )
    .expect_err("a no-TLS rebuild must not connect to a remote database");

    assert_eq!(error.code(), "REBUILD_DATABASE_URL_INVALID");
    assert_eq!(error.exit_code(), 1);
}

#[test]
fn non_v7_scope_and_non_exact_seed_fail_closed() {
    let fixture = FixtureDirectory::new("invalid-input");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 31]);
    let mut arguments = valid_arguments(&seed_path, &report_path);
    arguments[1] = "550e8400-e29b-41d4-a716-446655440000".to_owned();

    let scope_error = parse_rebuild_beliefs_verify(&arguments, database_environment)
        .expect_err("v4 tenant identity must fail");
    assert_eq!(scope_error.code(), "INVALID_ARGUMENT");

    arguments[1] = TENANT_ID.to_owned();
    let seed_error = parse_rebuild_beliefs_verify(&arguments, database_environment)
        .expect_err("31-byte signing seed must fail");
    assert_eq!(seed_error.code(), "REBUILD_SIGNING_SEED_INVALID");
    assert_eq!(seed_error.exit_code(), 1);
}

#[test]
fn missing_named_database_environment_is_an_operation_failure() {
    let fixture = FixtureDirectory::new("missing-env");
    let seed_path = fixture.path().join("rebuild.seed");
    write_seed(&seed_path, &[0x42; 32]);

    let error = parse_rebuild_beliefs_verify(
        &valid_arguments(&seed_path, &fixture.path().join("report.json")),
        no_environment,
    )
    .expect_err("missing named database URL must fail");

    assert_eq!(error.code(), "REBUILD_DATABASE_URL_UNAVAILABLE");
    assert_eq!(error.exit_code(), 1);
}

#[test]
fn malformed_environment_name_and_record_time_are_usage_failures() {
    let fixture = FixtureDirectory::new("invalid-option-values");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 32]);
    let mut arguments = valid_arguments(&seed_path, &report_path);
    arguments[9] = "ENGRAM-REBUILD-URL".to_owned();
    let environment_error = parse_rebuild_beliefs_verify(&arguments, database_environment)
        .expect_err("non-identifier environment name must fail");
    assert_eq!(environment_error.code(), "INVALID_ARGUMENT");

    arguments[9] = DATABASE_ENV.to_owned();
    arguments[13] = "2026-08-11".to_owned();
    let time_error = parse_rebuild_beliefs_verify(&arguments, database_environment)
        .expect_err("date without RFC3339 time and offset must fail");
    assert_eq!(time_error.code(), "INVALID_ARGUMENT");
}

#[cfg(unix)]
#[test]
fn signing_seed_rejects_public_permissions_and_symlinks() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let fixture = FixtureDirectory::new("seed-security");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 32]);
    fs::set_permissions(&seed_path, fs::Permissions::from_mode(0o640))
        .expect("make seed group-readable");
    let permission_error = parse_rebuild_beliefs_verify(
        &valid_arguments(&seed_path, &report_path),
        database_environment,
    )
    .expect_err("group-readable signing seed must fail");
    assert_eq!(permission_error.code(), "REBUILD_SIGNING_SEED_INVALID");

    fs::set_permissions(&seed_path, fs::Permissions::from_mode(0o600))
        .expect("restore private seed");
    let symlink_path = fixture.path().join("seed-link");
    symlink(&seed_path, &symlink_path).expect("create seed symlink fixture");
    let symlink_error = parse_rebuild_beliefs_verify(
        &valid_arguments(&symlink_path, &report_path),
        database_environment,
    )
    .expect_err("signing seed symlink must fail");
    assert_eq!(symlink_error.code(), "REBUILD_SIGNING_SEED_INVALID");
}

#[tokio::test]
async fn verified_current_writes_exact_report_and_returns_zero_json() {
    let fixture = FixtureDirectory::new("verified");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 32]);
    let signed_report =
        br#"{"profile":"engram.belief-rebuild-report/v1","status":"VERIFIED_CURRENT"}"#;

    let result = run_rebuild_beliefs_verify(
        &valid_arguments(&seed_path, &report_path),
        RebuildOutputMode::Json,
        database_environment,
        move |request| async move {
            assert_eq!(request.database_url(), DATABASE_URL);
            RebuildVerification::verified_current(signed_report.as_slice(), 7)
        },
    )
    .await;

    assert_eq!(result.exit_code(), 0);
    assert!(result.stderr().is_none());
    let output: serde_json::Value =
        serde_json::from_str(result.stdout().expect("verified result has stdout"))
            .expect("stable JSON output");
    assert_eq!(output["command"], "rebuild.beliefs.verify");
    assert_eq!(output["status"], "VERIFIED_CURRENT");
    assert_eq!(output["checked_beliefs"], "7");
    assert!(output["first_divergent_belief_id"].is_null());
    assert_eq!(fs::read(&report_path).expect("read report"), signed_report);
}

#[tokio::test]
async fn verified_historical_is_successful_but_never_labeled_current() {
    let fixture = FixtureDirectory::new("verified-historical");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 32]);
    let signed_report = br#"{"status":"VERIFIED_HISTORICAL"}"#;

    let result =
        run_rebuild_beliefs_verify(
            &valid_arguments(&seed_path, &report_path),
            RebuildOutputMode::Json,
            database_environment,
            move |_| async move {
                RebuildVerification::verified_historical(signed_report.as_slice(), 3)
            },
        )
        .await;

    assert_eq!(result.exit_code(), 0);
    assert!(result.stderr().is_none());
    let output: serde_json::Value =
        serde_json::from_str(result.stdout().expect("historical result has stdout"))
            .expect("stable JSON output");
    assert_eq!(output["status"], "VERIFIED_HISTORICAL");
    assert_ne!(output["status"], "VERIFIED_CURRENT");
    assert_eq!(fs::read(&report_path).expect("read report"), signed_report);
}

#[tokio::test]
async fn divergence_writes_report_and_returns_three_with_first_belief() {
    let fixture = FixtureDirectory::new("diverged");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 32]);
    let signed_report = b"signed-divergence-report";
    let belief_id = Uuid::parse_str(BELIEF_ID).expect("fixture Belief UUIDv7");

    let result =
        run_rebuild_beliefs_verify(
            &valid_arguments(&seed_path, &report_path),
            RebuildOutputMode::Human,
            database_environment,
            move |_| async move {
                RebuildVerification::diverged(signed_report.as_slice(), 4, belief_id)
            },
        )
        .await;

    assert_eq!(result.exit_code(), 3);
    assert!(result.stderr().is_none());
    let output = result.stdout().expect("divergence has stdout");
    assert!(output.contains("DIVERGED"));
    assert!(output.contains(BELIEF_ID));
    assert_eq!(fs::read(&report_path).expect("read report"), signed_report);
}

#[tokio::test]
async fn existing_report_is_not_overwritten() {
    let fixture = FixtureDirectory::new("no-overwrite");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 32]);
    fs::write(&report_path, b"existing-report").expect("write existing report");

    let result = run_rebuild_beliefs_verify(
        &valid_arguments(&seed_path, &report_path),
        RebuildOutputMode::Json,
        database_environment,
        |_| async { RebuildVerification::verified_current(b"new-report".as_slice(), 1) },
    )
    .await;

    assert_eq!(result.exit_code(), 1);
    assert!(result.stdout().is_none());
    assert!(result
        .stderr()
        .expect("report error has stderr")
        .contains("REBUILD_REPORT_EXISTS"));
    assert_eq!(
        fs::read(&report_path).expect("read preserved report"),
        b"existing-report"
    );
}

#[tokio::test]
async fn operation_failure_writes_no_report_and_returns_one() {
    let fixture = FixtureDirectory::new("operation-error");
    let seed_path = fixture.path().join("rebuild.seed");
    let report_path = fixture.path().join("report.json");
    write_seed(&seed_path, &[0x42; 32]);

    let result = run_rebuild_beliefs_verify(
        &valid_arguments(&seed_path, &report_path),
        RebuildOutputMode::Json,
        database_environment,
        |_| async { Err(RebuildCommandOperationError::Database) },
    )
    .await;

    assert_eq!(result.exit_code(), 1);
    assert!(result.stdout().is_none());
    assert!(result
        .stderr()
        .expect("operation error has stderr")
        .contains("REBUILD_DATABASE_FAILED"));
    assert!(!report_path.exists());
}

#[test]
fn signed_report_and_first_divergent_identity_are_bounded() {
    let oversized = vec![0_u8; 1024 * 1024 + 1];
    assert!(matches!(
        RebuildVerification::verified_current(oversized, 1),
        Err(RebuildCommandOperationError::InvalidResult)
    ));
    let v4 = Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").expect("fixture UUIDv4");
    assert!(matches!(
        RebuildVerification::diverged(b"signed".as_slice(), 1, v4),
        Err(RebuildCommandOperationError::InvalidResult)
    ));
}

#[test]
fn help_and_adapter_failures_have_stable_public_vocabulary() {
    assert!(rebuild_beliefs_verify_help().starts_with("Usage: engram rebuild beliefs verify"));
    let errors = [
        RebuildCommandOperationError::InvalidRequest,
        RebuildCommandOperationError::InputLimitExceeded,
        RebuildCommandOperationError::NotFound,
        RebuildCommandOperationError::Projection,
        RebuildCommandOperationError::Database,
        RebuildCommandOperationError::InvalidStoredState,
        RebuildCommandOperationError::Signing,
        RebuildCommandOperationError::InvalidResult,
    ];
    assert_eq!(errors.len(), 8);
}
