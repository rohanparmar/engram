#![cfg(unix)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use engram_rerun_adapter::{
    ArtifactRejection, ExactArtifactLimits, ExactArtifactSha256, ExactEvidenceArtifact,
    LaunchError, NativeRerunAdapter, MAX_CONCURRENT_LAUNCHES, PINNED_RERUN_VERSION,
};

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);
static TEST_LOCK: Mutex<()> = Mutex::new(());
const OPAQUE_NAME: &str = "0123456789abcdef0123456789abcdef.mcap";
const LIMITS: ExactArtifactLimits = ExactArtifactLimits { max_bytes: 64 };
const EXACT_SHA256: ExactArtifactSha256 = ExactArtifactSha256::from_bytes([
    0x42, 0x01, 0x3e, 0x20, 0xc1, 0x38, 0x67, 0x90, 0x45, 0x2e, 0xec, 0x95, 0xb7, 0x63, 0x02, 0x0b,
    0xe4, 0x81, 0xa5, 0xc7, 0x5f, 0x09, 0x54, 0xa7, 0x3c, 0x67, 0x25, 0xf3, 0xb6, 0xcd, 0x49, 0xcc,
]);
const BYTES_SHA256: ExactArtifactSha256 = ExactArtifactSha256::from_bytes([
    0x27, 0x70, 0x89, 0xd9, 0x1c, 0x0b, 0xdf, 0x4f, 0x2e, 0x68, 0x62, 0xba, 0x7e, 0x4a, 0x07, 0x60,
    0x51, 0x19, 0x43, 0x1f, 0x5d, 0x13, 0xf7, 0x26, 0xdd, 0x35, 0x2b, 0x06, 0xf1, 0xb2, 0x06, 0xa9,
]);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "engram-rerun-adapter-{label}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create private test directory");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .expect("make test directory private");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_file(path: &Path, bytes: &[u8], mode: u32) {
    fs::write(path, bytes).expect("write fixture");
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("set fixture mode");
}

fn owned_artifact_path(parent: &Path, name: &str) -> PathBuf {
    parent
        .join(name.strip_suffix(".mcap").expect("test artifact extension"))
        .join(name)
}

fn write_fake_rerun(
    directory: &Path,
    reported_version: &str,
    calls: &Path,
    environment: &Path,
) -> PathBuf {
    fn shell_quote(path: &Path) -> String {
        format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
    }

    let executable = directory.join("rerun");
    let script = format!(
        "#!/bin/sh\n\
         if [ \"$1\" = \"--version\" ]; then\n\
           printf '%s\\n' 'rerun-cli {reported_version}'\n\
           printf '%s\\n' 'version' >> {}\n\
           exit 0\n\
         fi\n\
         if [ \"$1\" = \"analytics\" ]; then\n\
           [ \"$2\" = \"disable\" ] || exit 91\n\
           printf '%s\\n' 'analytics-disable' >> {}\n\
           exit 0\n\
         fi\n\
         printf '%s\\n' \"$@\" >> {}\n\
         env > {}\n",
        shell_quote(calls),
        shell_quote(calls),
        shell_quote(calls),
        shell_quote(environment),
    );
    write_file(&executable, script.as_bytes(), 0o700);
    executable
}

fn wait_for(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for child process"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn test_guard() -> MutexGuard<'static, ()> {
    TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn exact_artifact_launch_is_private_pinned_and_value_free() {
    let _guard = test_guard();
    let directory = TempDir::new("launch");
    let artifact_path = owned_artifact_path(directory.path(), OPAQUE_NAME);
    let calls = directory.path().join("calls");
    let environment = directory.path().join("environment");
    let executable = write_fake_rerun(directory.path(), PINNED_RERUN_VERSION, &calls, &environment);

    std::env::set_var("ENGRAM_TEST_SECRET_CAPABILITY", "must-not-cross-seam");
    let artifact = ExactEvidenceArtifact::create(
        directory.path(),
        OPAQUE_NAME,
        b"exact derived bytes",
        EXACT_SHA256,
        LIMITS,
    )
    .expect("materialize exact artifact");
    assert_eq!(
        fs::metadata(&artifact_path)
            .expect("stat exact artifact")
            .mode()
            & 0o7777,
        0o600
    );
    assert_eq!(
        fs::metadata(artifact_path.parent().expect("owned artifact root"))
            .expect("stat owned root")
            .mode()
            & 0o7777,
        0o700
    );
    let receipt = NativeRerunAdapter::new(&executable)
        .expect("admit pinned native viewer")
        .launch(artifact)
        .expect("launch exact evidence");
    std::env::remove_var("ENGRAM_TEST_SECRET_CAPABILITY");

    assert_eq!(
        std::mem::size_of_val(&receipt),
        0,
        "receipt carries no values"
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while artifact_path.exists() {
        assert!(
            Instant::now() < deadline,
            "artifact was not cleaned after viewer exit"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !artifact_path
            .parent()
            .expect("owned artifact root")
            .exists(),
        "adapter-owned directory was not cleaned"
    );
    wait_for(&environment);
    let observed_calls = fs::read_to_string(&calls).expect("read captured calls");
    let expected = format!(
        "version\nanalytics-disable\n--bind\n127.0.0.1\n--port\nauto\n{}\n",
        artifact_path.display()
    );
    assert_eq!(observed_calls, expected, "launch argv must not drift");
    assert!(!observed_calls.contains("--persist-state"));

    let observed_environment = fs::read_to_string(&environment).expect("read child environment");
    assert!(!observed_environment.contains("ENGRAM_TEST_SECRET_CAPABILITY"));
    assert!(!observed_environment.contains("must-not-cross-seam"));
    assert!(observed_environment.contains("XDG_CONFIG_HOME="));
    assert!(observed_environment.contains("XDG_DATA_HOME="));
}

#[test]
fn hostile_names_and_owned_directory_collisions_fail_closed() {
    let _guard = test_guard();
    let directory = TempDir::new("hostile");

    let error = ExactEvidenceArtifact::create(
        directory.path(),
        "event-123-camera.mcap",
        b"bytes",
        BYTES_SHA256,
        LIMITS,
    )
    .expect_err("semantic filename must fail closed");
    assert_eq!(
        error,
        LaunchError::ArtifactRejected(ArtifactRejection::NonOpaqueName)
    );
    assert!(!format!("{error:?} {error}").contains("event-123-camera"));

    let target = directory.path().join("outside");
    fs::create_dir(&target).expect("create symlink target");
    let owned_root = directory.path().join("0123456789abcdef0123456789abcdef");
    symlink(&target, &owned_root).expect("create owned-root collision symlink");
    assert_eq!(
        ExactEvidenceArtifact::create(
            directory.path(),
            OPAQUE_NAME,
            b"exact derived bytes",
            EXACT_SHA256,
            LIMITS,
        )
        .expect_err("symlink collision must fail"),
        LaunchError::CreationFailed
    );
    assert!(
        owned_root.is_symlink(),
        "existing symlink must not be replaced"
    );
}

#[test]
fn version_drift_fails_before_analytics_or_viewer_launch() {
    let _guard = test_guard();
    let directory = TempDir::new("version-drift");
    let artifact_path = owned_artifact_path(directory.path(), OPAQUE_NAME);
    let calls = directory.path().join("calls");
    let environment = directory.path().join("environment");
    let executable = write_fake_rerun(directory.path(), "0.36.1", &calls, &environment);

    let artifact = ExactEvidenceArtifact::create(
        directory.path(),
        OPAQUE_NAME,
        b"exact derived bytes",
        EXACT_SHA256,
        LIMITS,
    )
    .expect("materialize exact artifact");
    let error = NativeRerunAdapter::new(&executable)
        .expect("admit executable")
        .launch(artifact)
        .expect_err("version drift must fail closed");

    assert_eq!(error, LaunchError::VersionMismatch);
    assert_eq!(
        fs::read_to_string(calls).expect("read captured calls"),
        "version\n"
    );
    assert!(!environment.exists());
    assert!(
        !artifact_path.exists(),
        "failed launch must clean consumed artifact"
    );
}

#[test]
fn executable_must_be_an_absolute_regular_file() {
    let _guard = test_guard();
    assert_eq!(
        NativeRerunAdapter::new(OsStr::new("rerun")).expect_err("relative binary must fail"),
        LaunchError::ExecutableRejected
    );
}

#[test]
fn reservations_bound_work_before_projection_or_artifact_creation() {
    let _guard = test_guard();
    let directory = TempDir::new("reservations");
    let executable = directory.path().join("rerun");
    write_file(&executable, b"#!/bin/sh\nexit 0\n", 0o700);
    let adapter = NativeRerunAdapter::new(&executable).expect("admit executable");
    let mut reservations = (0..MAX_CONCURRENT_LAUNCHES)
        .map(|_| adapter.reserve().expect("reserve within capacity"))
        .collect::<Vec<_>>();

    assert_eq!(
        adapter.reserve().expect_err("fifth reservation must fail"),
        LaunchError::CapacityExhausted
    );
    reservations.pop();
    let replacement = adapter
        .reserve()
        .expect("dropping an unconsumed reservation releases capacity");
    drop(replacement);
}

#[test]
fn concurrent_viewers_are_bounded_process_wide() {
    let _guard = test_guard();
    let directory = TempDir::new("capacity");
    let release = directory.path().join("release");
    let executable = directory.path().join("rerun");
    let script = format!(
        "#!/bin/sh\n\
         if [ \"$1\" = \"--version\" ]; then\n\
           printf '%s\\n' 'rerun-cli {PINNED_RERUN_VERSION}'\n\
           exit 0\n\
         fi\n\
         if [ \"$1\" = \"analytics\" ]; then exit 0; fi\n\
         while [ ! -f '{}' ]; do sleep 1; done\n",
        release.display()
    );
    write_file(&executable, script.as_bytes(), 0o700);
    let adapter = NativeRerunAdapter::new(&executable).expect("admit executable");
    let mut active_paths = Vec::new();

    for ordinal in 0..MAX_CONCURRENT_LAUNCHES {
        let name = format!("{ordinal:032x}.mcap");
        let path = owned_artifact_path(directory.path(), &name);
        let artifact = ExactEvidenceArtifact::create(
            directory.path(),
            &name,
            b"exact derived bytes",
            EXACT_SHA256,
            LIMITS,
        )
        .expect("materialize exact artifact");
        adapter.launch(artifact).expect("launch within capacity");
        active_paths.push(path);
    }

    let rejected_name = format!("{MAX_CONCURRENT_LAUNCHES:032x}.mcap");
    let rejected_path = owned_artifact_path(directory.path(), &rejected_name);
    let rejected = ExactEvidenceArtifact::create(
        directory.path(),
        &rejected_name,
        b"exact derived bytes",
        EXACT_SHA256,
        LIMITS,
    )
    .expect("materialize exact artifact");
    assert_eq!(
        adapter.launch(rejected),
        Err(LaunchError::CapacityExhausted)
    );
    assert!(
        !rejected_path.exists(),
        "rejected consumed artifact must be cleaned"
    );

    fs::write(&release, b"release").expect("release fake viewers");
    for path in active_paths {
        let deadline = Instant::now() + Duration::from_secs(5);
        while path.exists() {
            assert!(Instant::now() < deadline, "active artifact was not reaped");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn viewer_spawn_failure_rolls_back_owned_artifact() {
    let _guard = test_guard();
    let directory = TempDir::new("spawn-failure");
    let artifact_path = owned_artifact_path(directory.path(), OPAQUE_NAME);
    let executable = directory.path().join("rerun");
    let moved = directory.path().join("rerun-disabled");
    let script = format!(
        "#!/bin/sh\n\
         if [ \"$1\" = \"--version\" ]; then\n\
           printf '%s\\n' 'rerun-cli {PINNED_RERUN_VERSION}'\n\
           exit 0\n\
         fi\n\
         if [ \"$1\" = \"analytics\" ]; then\n\
           mv '{}' '{}'\n\
           exit 0\n\
         fi\n\
         exit 99\n",
        executable.display(),
        moved.display()
    );
    write_file(&executable, script.as_bytes(), 0o700);
    let adapter = NativeRerunAdapter::new(&executable).expect("admit executable");
    let artifact = ExactEvidenceArtifact::create(
        directory.path(),
        OPAQUE_NAME,
        b"exact derived bytes",
        EXACT_SHA256,
        LIMITS,
    )
    .expect("materialize exact artifact");

    assert_eq!(adapter.launch(artifact), Err(LaunchError::LaunchFailed));
    assert!(
        !artifact_path.exists(),
        "spawn failure must clean consumed artifact"
    );
}

#[test]
fn trailing_pinned_build_metadata_is_accepted() {
    let _guard = test_guard();
    let directory = TempDir::new("version-metadata");
    let calls = directory.path().join("calls");
    let environment = directory.path().join("environment");
    let executable = write_fake_rerun(
        directory.path(),
        "0.36.0 (base 0.36.0) [rustc 1.97.0] aarch64-apple-darwin",
        &calls,
        &environment,
    );
    let artifact = ExactEvidenceArtifact::create(
        directory.path(),
        OPAQUE_NAME,
        b"exact derived bytes",
        EXACT_SHA256,
        LIMITS,
    )
    .expect("materialize exact artifact");

    NativeRerunAdapter::new(&executable)
        .expect("admit executable")
        .launch(artifact)
        .expect("accept pinned version with build metadata");
    let deadline = Instant::now() + Duration::from_secs(5);
    while owned_artifact_path(directory.path(), OPAQUE_NAME).exists() {
        assert!(
            Instant::now() < deadline,
            "metadata-version launch was not reaped"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn same_inode_mutation_between_admission_and_spawn_fails_closed() {
    let _guard = test_guard();
    let directory = TempDir::new("mutated");
    let artifact_path = owned_artifact_path(directory.path(), OPAQUE_NAME);
    let calls = directory.path().join("calls");
    let environment = directory.path().join("environment");
    let executable = write_fake_rerun(directory.path(), PINNED_RERUN_VERSION, &calls, &environment);
    let artifact = ExactEvidenceArtifact::create(
        directory.path(),
        OPAQUE_NAME,
        b"exact derived bytes",
        EXACT_SHA256,
        LIMITS,
    )
    .expect("materialize exact artifact");

    write_file(&artifact_path, b"mutated bytes here!", 0o600);
    let error = NativeRerunAdapter::new(&executable)
        .expect("admit executable")
        .launch(artifact)
        .expect_err("same-inode mutation must fail closed");

    assert_eq!(
        error,
        LaunchError::ArtifactRejected(ArtifactRejection::Changed)
    );
    assert!(!calls.exists(), "mutated bytes must not reach Rerun");
    assert!(
        !artifact_path.exists(),
        "mutated consumed artifact must be cleaned"
    );
}

#[test]
fn atomic_creation_rejects_untrusted_root_digest_and_collisions() {
    let _guard = test_guard();
    let directory = TempDir::new("create-hostile");
    fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o755))
        .expect("make root non-private");
    assert_eq!(
        ExactEvidenceArtifact::create(
            directory.path(),
            OPAQUE_NAME,
            b"exact derived bytes",
            EXACT_SHA256,
            LIMITS,
        )
        .expect_err("non-private root must fail"),
        LaunchError::ArtifactRejected(ArtifactRejection::PrivateRootRequired)
    );
    assert!(!owned_artifact_path(directory.path(), OPAQUE_NAME).exists());

    fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700))
        .expect("restore private root");
    assert_eq!(
        ExactEvidenceArtifact::create(
            directory.path(),
            OPAQUE_NAME,
            b"exact derived bytes",
            ExactArtifactSha256::from_bytes([0x55; 32]),
            LIMITS,
        )
        .expect_err("digest mismatch must fail"),
        LaunchError::ArtifactRejected(ArtifactRejection::DigestMismatch)
    );
    assert!(!owned_artifact_path(directory.path(), OPAQUE_NAME).exists());

    let existing_root = directory.path().join("0123456789abcdef0123456789abcdef");
    fs::create_dir(&existing_root).expect("create colliding owned directory");
    let existing = existing_root.join("marker");
    write_file(&existing, b"do not replace", 0o600);
    assert_eq!(
        ExactEvidenceArtifact::create(
            directory.path(),
            OPAQUE_NAME,
            b"exact derived bytes",
            EXACT_SHA256,
            LIMITS,
        )
        .expect_err("collision must fail"),
        LaunchError::CreationFailed
    );
    assert_eq!(
        fs::read(existing).expect("read existing file"),
        b"do not replace"
    );

    let limited_name = "fedcba9876543210fedcba9876543210.mcap";
    assert_eq!(
        ExactEvidenceArtifact::create(
            directory.path(),
            limited_name,
            b"exact derived bytes",
            EXACT_SHA256,
            ExactArtifactLimits { max_bytes: 8 },
        )
        .expect_err("explicit byte ceiling must fail"),
        LaunchError::ArtifactRejected(ArtifactRejection::LimitExceeded)
    );
    assert!(!owned_artifact_path(directory.path(), limited_name).exists());
}
