//! Private native Rerun launch adapter for exact Engram evidence projections.
//!
//! The interface accepts no source locator, selector, capability, or arbitrary
//! Rerun argument. The caller hands off already-authorized exact bytes, their
//! digest, and an explicit byte ceiling; this adapter materializes and owns the
//! opaque artifact directory through Viewer exit.

#![forbid(unsafe_code)]

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use sha2::{Digest, Sha256};

/// Native Viewer version whose command behavior this adapter implements.
pub const PINNED_RERUN_VERSION: &str = "0.36.0";

/// Process-wide upper bound for simultaneously open native Viewers.
pub const MAX_CONCURRENT_LAUNCHES: usize = 4;

static ACTIVE_LAUNCHES: AtomicUsize = AtomicUsize::new(0);

/// Stable, value-free reasons an exact artifact can be rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtifactRejection {
    InvalidPath,
    NonOpaqueName,
    Missing,
    Symlink,
    NotRegular,
    PrivateModeRequired,
    MultipleLinks,
    Empty,
    LimitExceeded,
    PrivateRootRequired,
    DigestMismatch,
    Changed,
    UnsupportedPlatform,
}

/// Stable, value-free native launch failures safe for logs and response mapping.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaunchError {
    ArtifactRejected(ArtifactRejection),
    ExecutableRejected,
    CreationFailed,
    StateUnavailable,
    VersionProbeFailed,
    VersionMismatch,
    AnalyticsDisableFailed,
    CapacityExhausted,
    LaunchFailed,
    ReaperUnavailable,
}

impl fmt::Display for LaunchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ArtifactRejected(reason) => {
                write!(formatter, "exact evidence artifact rejected: {reason:?}")
            }
            Self::ExecutableRejected => formatter.write_str("Rerun executable rejected"),
            Self::CreationFailed => formatter.write_str("exact evidence artifact creation failed"),
            Self::StateUnavailable => formatter.write_str("private Rerun state unavailable"),
            Self::VersionProbeFailed => formatter.write_str("Rerun version probe failed"),
            Self::VersionMismatch => formatter.write_str("Rerun version mismatch"),
            Self::AnalyticsDisableFailed => formatter.write_str("Rerun analytics disable failed"),
            Self::CapacityExhausted => formatter.write_str("Rerun launch capacity exhausted"),
            Self::LaunchFailed => formatter.write_str("Rerun launch failed"),
            Self::ReaperUnavailable => formatter.write_str("Rerun reaper unavailable"),
        }
    }
}

impl std::error::Error for LaunchError {}

/// Expected exact-byte SHA-256 from the Engram projection receipt.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct ExactArtifactSha256([u8; 32]);

impl ExactArtifactSha256 {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for ExactArtifactSha256 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ExactArtifactSha256(REDACTED)")
    }
}

/// Caller policy for the maximum exact artifact admitted to a Viewer launch.
///
/// There is deliberately no default: the authorized projection policy must
/// supply its already-enforced output ceiling again at this filesystem seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExactArtifactLimits {
    pub max_bytes: u64,
}

/// Consumed ownership of one exact, opaque Engram projection.
///
/// The path is intentionally absent from `Debug`, errors, and receipts. The
/// artifact must be a non-empty, single-link, regular Unix file with exact
/// mode `0600` and a 128-bit lowercase hexadecimal basename plus `.mcap`.
pub struct ExactEvidenceArtifact {
    expected_sha256: ExactArtifactSha256,
    open_file: Option<File>,
    owned_root: Option<PathBuf>,
    path: PathBuf,
    snapshot: ArtifactSnapshot,
}

impl ExactEvidenceArtifact {
    /// Atomically creates, verifies, and owns one exact projection in a private root.
    ///
    /// The parent root must be an absolute, non-symlink Unix directory with
    /// exact mode `0700`. The adapter creates and owns one opaque mode-`0700`
    /// child directory. The filename must be 128-bit lowercase hexadecimal plus
    /// `.mcap`. Creation uses descriptor-relative `create_new` semantics and
    /// exact mode `0600`; an existing path is never replaced. The bytes must
    /// match the expected projection receipt and fit the explicit caller policy
    /// before any filesystem mutation occurs.
    ///
    /// # Errors
    ///
    /// Returns a value-free [`LaunchError`] and removes only the file created by
    /// this call if a write, sync, or admission check fails.
    pub fn create(
        root: impl AsRef<Path>,
        opaque_name: impl AsRef<OsStr>,
        bytes: &[u8],
        expected_sha256: ExactArtifactSha256,
        limits: ExactArtifactLimits,
    ) -> Result<Self, LaunchError> {
        create_artifact(
            root.as_ref(),
            opaque_name.as_ref(),
            bytes,
            expected_sha256,
            limits,
        )
    }

    #[cfg(unix)]
    fn revalidate(&self) -> Result<(), LaunchError> {
        use std::os::unix::fs::MetadataExt;

        let open_metadata = self
            .open_file
            .as_ref()
            .ok_or(LaunchError::ArtifactRejected(ArtifactRejection::Changed))?
            .metadata()
            .map_err(|_| LaunchError::ArtifactRejected(ArtifactRejection::Changed))?;
        let current = fs::symlink_metadata(&self.path)
            .map_err(|_| LaunchError::ArtifactRejected(ArtifactRejection::Changed))?;
        if current.file_type().is_symlink()
            || !current.is_file()
            || current.dev() != open_metadata.dev()
            || current.ino() != open_metadata.ino()
            || current.len() != open_metadata.len()
            || current.mode() & 0o7777 != 0o600
            || current.nlink() != 1
            || ArtifactSnapshot::from_metadata(&current) != self.snapshot
            || hash_file(
                self.open_file
                    .as_ref()
                    .ok_or(LaunchError::ArtifactRejected(ArtifactRejection::Changed))?,
            ) != Some(self.expected_sha256)
        {
            return Err(LaunchError::ArtifactRejected(ArtifactRejection::Changed));
        }
        Ok(())
    }

    #[cfg(not(unix))]
    const fn revalidate(&self) -> Result<(), LaunchError> {
        Err(LaunchError::ArtifactRejected(
            ArtifactRejection::UnsupportedPlatform,
        ))
    }
}

impl fmt::Debug for ExactEvidenceArtifact {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ExactEvidenceArtifact(REDACTED)")
    }
}

impl Drop for ExactEvidenceArtifact {
    fn drop(&mut self) {
        let Some(open_file) = self.open_file.take() else {
            return;
        };
        let remove_same_file = same_file(&open_file, &self.path);
        drop(open_file);
        if remove_same_file {
            let _ = fs::remove_file(&self.path);
        }
        if let Some(owned_root) = self.owned_root.take() {
            let _ = fs::remove_dir(owned_root);
        }
    }
}

/// A successful native spawn acknowledgement containing no evidence values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LaunchReceipt {
    _private: (),
}

/// One process-wide Viewer slot reserved before expensive projection work.
///
/// Dropping an unconsumed reservation releases the slot. A successful launch
/// transfers it to the child reaper so the slot remains occupied until Viewer
/// exit.
pub struct LaunchReservation {
    _permit: LaunchPermit,
}

impl fmt::Debug for LaunchReservation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LaunchReservation(REDACTED)")
    }
}

/// Native process adapter pinned to Rerun 0.36.0 behavior.
pub struct NativeRerunAdapter {
    executable: PathBuf,
}

impl fmt::Debug for NativeRerunAdapter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NativeRerunAdapter(REDACTED)")
    }
}

impl NativeRerunAdapter {
    /// Configures one trusted, absolute native Rerun executable.
    ///
    /// # Errors
    ///
    /// Returns [`LaunchError::ExecutableRejected`] for relative, symlinked,
    /// non-regular, or non-executable paths.
    pub fn new(executable: impl AsRef<OsStr>) -> Result<Self, LaunchError> {
        let executable = PathBuf::from(executable.as_ref());
        validate_executable(&executable)?;
        Ok(Self { executable })
    }

    /// Reserves one process-wide Viewer slot before projection/materialization.
    ///
    /// # Errors
    ///
    /// Returns [`LaunchError::CapacityExhausted`] when four launches are
    /// already reserved or active.
    pub fn reserve(&self) -> Result<LaunchReservation, LaunchError> {
        LaunchPermit::acquire().map(|permit| LaunchReservation { _permit: permit })
    }

    /// Launches one exact artifact and promptly returns a value-free receipt.
    ///
    /// The adapter first verifies the executable's reported version, disables
    /// analytics in isolated private state, and then launches only with a
    /// loopback bind, automatic port, and the opaque derived path. Rerun 0.36.0
    /// persistence is disabled by omitting its `--persist-state` presence flag.
    /// A bounded reaper owns the child and deletes the artifact after exit.
    ///
    /// # Errors
    ///
    /// Returns a value-free [`LaunchError`] and cleans the consumed artifact if
    /// any preflight, capacity, spawn, or reaper step fails.
    pub fn launch(&self, artifact: ExactEvidenceArtifact) -> Result<LaunchReceipt, LaunchError> {
        let reservation = self.reserve()?;
        self.launch_reserved(artifact, reservation)
    }

    /// Launches with a slot acquired before projection or materialization.
    ///
    /// # Errors
    ///
    /// Returns a value-free [`LaunchError`] and cleans the consumed artifact if
    /// any preflight, spawn, or reaper step fails.
    pub fn launch_reserved(
        &self,
        artifact: ExactEvidenceArtifact,
        reservation: LaunchReservation,
    ) -> Result<LaunchReceipt, LaunchError> {
        artifact.revalidate()?;
        let state = PrivateRerunState::create(&artifact.path)?;
        self.verify_version(&state)?;
        self.disable_analytics(&state)?;
        artifact.revalidate()?;

        let mut command = self.command(&state);
        command
            .arg("--bind")
            .arg("127.0.0.1")
            .arg("--port")
            .arg("auto")
            .arg(&artifact.path);
        let child = command.spawn().map_err(|_| LaunchError::LaunchFailed)?;

        spawn_reaper(child, artifact, state, reservation)?;
        Ok(LaunchReceipt { _private: () })
    }

    fn verify_version(&self, state: &PrivateRerunState) -> Result<(), LaunchError> {
        let output = self
            .command(state)
            .arg("--version")
            .stdout(Stdio::piped())
            .output()
            .map_err(|_| LaunchError::VersionProbeFailed)?;
        if !output.status.success() {
            return Err(LaunchError::VersionProbeFailed);
        }
        let Some(version) = parse_version(&output.stdout) else {
            return Err(LaunchError::VersionMismatch);
        };
        if version != PINNED_RERUN_VERSION {
            return Err(LaunchError::VersionMismatch);
        }
        Ok(())
    }

    fn disable_analytics(&self, state: &PrivateRerunState) -> Result<(), LaunchError> {
        let status = self
            .command(state)
            .arg("analytics")
            .arg("disable")
            .status()
            .map_err(|_| LaunchError::AnalyticsDisableFailed)?;
        if status.success() {
            Ok(())
        } else {
            Err(LaunchError::AnalyticsDisableFailed)
        }
    }

    fn command(&self, state: &PrivateRerunState) -> Command {
        let mut command = Command::new(&self.executable);
        command
            .env_clear()
            .env("HOME", &state.root)
            .env("XDG_CONFIG_HOME", state.root.join("config"))
            .env("XDG_DATA_HOME", state.root.join("data"))
            .env("XDG_CACHE_HOME", state.root.join("cache"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        for key in DISPLAY_ENV_ALLOWLIST {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        command
    }
}

const DISPLAY_ENV_ALLOWLIST: [&str; 4] = [
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XDG_RUNTIME_DIR",
    "XAUTHORITY",
];

fn parse_version(stdout: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(stdout).ok()?;
    let mut fields = text.split_ascii_whitespace();
    let product = fields.next()?;
    let version = fields.next()?;
    if !matches!(product, "rerun" | "rerun-cli") {
        return None;
    }
    Some(version)
}

struct PrivateRerunState {
    root: PathBuf,
}

impl PrivateRerunState {
    fn create(artifact: &Path) -> Result<Self, LaunchError> {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;

        let parent = artifact.parent().ok_or(LaunchError::StateUnavailable)?;
        let stem = artifact
            .file_stem()
            .and_then(OsStr::to_str)
            .ok_or(LaunchError::StateUnavailable)?;
        let root = parent.join(format!(".{stem}.rerun-state"));
        fs::create_dir(&root).map_err(|_| LaunchError::StateUnavailable)?;
        #[cfg(unix)]
        if fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).is_err() {
            let _ = fs::remove_dir(&root);
            return Err(LaunchError::StateUnavailable);
        }
        Ok(Self { root })
    }
}

impl Drop for PrivateRerunState {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct LaunchPermit;

impl LaunchPermit {
    fn acquire() -> Result<Self, LaunchError> {
        ACTIVE_LAUNCHES
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |active| {
                (active < MAX_CONCURRENT_LAUNCHES).then_some(active + 1)
            })
            .map_err(|_| LaunchError::CapacityExhausted)?;
        Ok(Self)
    }
}

impl Drop for LaunchPermit {
    fn drop(&mut self) {
        ACTIVE_LAUNCHES.fetch_sub(1, Ordering::AcqRel);
    }
}

struct ReaperPayload {
    child: Child,
    _reservation: LaunchReservation,
    _state: PrivateRerunState,
    _artifact: ExactEvidenceArtifact,
}

fn spawn_reaper(
    child: Child,
    artifact: ExactEvidenceArtifact,
    state: PrivateRerunState,
    reservation: LaunchReservation,
) -> Result<(), LaunchError> {
    let payload = Arc::new(Mutex::new(Some(ReaperPayload {
        child,
        _reservation: reservation,
        _state: state,
        _artifact: artifact,
    })));
    let worker_payload = Arc::clone(&payload);
    let spawned = thread::Builder::new()
        .name("engram-rerun-reaper".to_owned())
        .spawn(move || {
            let mut payload = take_payload(&worker_payload);
            let _ = payload.child.wait();
            drop(payload);
        });
    if spawned.is_ok() {
        return Ok(());
    }

    let mut payload = take_payload(&payload);
    let _ = payload.child.kill();
    let _ = payload.child.wait();
    drop(payload);
    Err(LaunchError::ReaperUnavailable)
}

fn take_payload(payload: &Mutex<Option<ReaperPayload>>) -> ReaperPayload {
    payload
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .expect("reaper payload has one owner")
}

#[cfg(unix)]
fn admit_artifact(
    path: &Path,
    expected_sha256: ExactArtifactSha256,
    limits: ExactArtifactLimits,
) -> Result<ExactEvidenceArtifact, LaunchError> {
    use rustix::fs::{openat, Mode, OFlags};
    use std::os::unix::fs::MetadataExt;

    if !path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::CurDir | Component::ParentDir))
    {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::InvalidPath,
        ));
    }
    if !opaque_mcap_name(path.file_name()) {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::NonOpaqueName,
        ));
    }
    let parent = path.parent().ok_or(LaunchError::ArtifactRejected(
        ArtifactRejection::PrivateRootRequired,
    ))?;
    let directory_file = open_private_root(parent)?;

    let before = fs::symlink_metadata(path).map_err(|error| {
        LaunchError::ArtifactRejected(if error.kind() == std::io::ErrorKind::NotFound {
            ArtifactRejection::Missing
        } else {
            ArtifactRejection::InvalidPath
        })
    })?;
    if before.file_type().is_symlink() {
        return Err(LaunchError::ArtifactRejected(ArtifactRejection::Symlink));
    }
    validate_artifact_metadata(&before)?;

    let descriptor = openat(
        &directory_file,
        path.file_name().ok_or(LaunchError::ArtifactRejected(
            ArtifactRejection::NonOpaqueName,
        ))?,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|_| LaunchError::ArtifactRejected(ArtifactRejection::Changed))?;
    let open_file = File::from(descriptor);
    let opened = open_file
        .metadata()
        .map_err(|_| LaunchError::ArtifactRejected(ArtifactRejection::Changed))?;
    validate_artifact_metadata(&opened)?;
    if opened.len() > limits.max_bytes {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::LimitExceeded,
        ));
    }
    if before.dev() != opened.dev() || before.ino() != opened.ino() || before.len() != opened.len()
    {
        return Err(LaunchError::ArtifactRejected(ArtifactRejection::Changed));
    }
    if hash_file(&open_file) != Some(expected_sha256) {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::DigestMismatch,
        ));
    }
    Ok(ExactEvidenceArtifact {
        expected_sha256,
        open_file: Some(open_file),
        owned_root: None,
        path: path.to_owned(),
        snapshot: ArtifactSnapshot::from_metadata(&opened),
    })
}

#[cfg(not(unix))]
fn admit_artifact(
    _: &Path,
    _: ExactArtifactSha256,
    _: ExactArtifactLimits,
) -> Result<ExactEvidenceArtifact, LaunchError> {
    Err(LaunchError::ArtifactRejected(
        ArtifactRejection::UnsupportedPlatform,
    ))
}

#[cfg(unix)]
fn create_artifact(
    parent_root: &Path,
    opaque_name: &OsStr,
    bytes: &[u8],
    expected_sha256: ExactArtifactSha256,
    limits: ExactArtifactLimits,
) -> Result<ExactEvidenceArtifact, LaunchError> {
    use rustix::fs::{mkdirat, openat, Mode, OFlags};

    if bytes.is_empty() {
        return Err(LaunchError::ArtifactRejected(ArtifactRejection::Empty));
    }
    if u64::try_from(bytes.len()).map_or(true, |size| size > limits.max_bytes) {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::LimitExceeded,
        ));
    }
    if ExactArtifactSha256(Sha256::digest(bytes).into()) != expected_sha256 {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::DigestMismatch,
        ));
    }
    if !parent_root.is_absolute()
        || parent_root
            .components()
            .any(|component| matches!(component, Component::CurDir | Component::ParentDir))
    {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::InvalidPath,
        ));
    }
    if !opaque_mcap_name(Some(opaque_name)) {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::NonOpaqueName,
        ));
    }
    let parent_directory = open_private_root(parent_root)?;
    let directory_name = opaque_name
        .to_str()
        .and_then(|name| name.strip_suffix(".mcap"))
        .ok_or(LaunchError::ArtifactRejected(
            ArtifactRejection::NonOpaqueName,
        ))?;
    mkdirat(
        &parent_directory,
        directory_name,
        Mode::RUSR | Mode::WUSR | Mode::XUSR,
    )
    .map_err(|_| LaunchError::CreationFailed)?;
    let owned_root = parent_root.join(directory_name);
    let mut created_directory = CreatedDirectory::new(owned_root.clone());
    let directory_file = open_private_root(&owned_root)?;

    let descriptor = openat(
        &directory_file,
        opaque_name,
        OFlags::WRONLY | OFlags::CLOEXEC | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW,
        Mode::RUSR | Mode::WUSR,
    )
    .map_err(|_| LaunchError::CreationFailed)?;
    let path = owned_root.join(opaque_name);
    let mut created = CreatedArtifact::new(File::from(descriptor), path.clone());
    let persisted = created
        .file
        .as_mut()
        .ok_or(LaunchError::CreationFailed)?
        .write_all(bytes)
        .and_then(|()| {
            created
                .file
                .as_ref()
                .expect("created file exists")
                .sync_all()
        })
        .and_then(|()| directory_file.sync_all());
    if persisted.is_err() {
        return Err(LaunchError::CreationFailed);
    }
    let mut artifact = admit_artifact(&path, expected_sha256, limits)?;
    artifact.owned_root = Some(owned_root);
    created.disarm();
    created_directory.disarm();
    Ok(artifact)
}

#[cfg(unix)]
fn open_private_root(root: &Path) -> Result<File, LaunchError> {
    use rustix::fs::{open, Mode, OFlags};
    use std::os::unix::fs::MetadataExt;

    let before = fs::symlink_metadata(root)
        .map_err(|_| LaunchError::ArtifactRejected(ArtifactRejection::PrivateRootRequired))?;
    if before.file_type().is_symlink() || !before.is_dir() || before.mode() & 0o7777 != 0o700 {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::PrivateRootRequired,
        ));
    }
    let descriptor = open(
        root,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW,
        Mode::empty(),
    )
    .map_err(|_| LaunchError::ArtifactRejected(ArtifactRejection::PrivateRootRequired))?;
    let directory = File::from(descriptor);
    let opened = directory
        .metadata()
        .map_err(|_| LaunchError::ArtifactRejected(ArtifactRejection::PrivateRootRequired))?;
    if before.dev() != opened.dev()
        || before.ino() != opened.ino()
        || opened.mode() & 0o7777 != 0o700
    {
        return Err(LaunchError::ArtifactRejected(
            ArtifactRejection::PrivateRootRequired,
        ));
    }
    Ok(directory)
}

#[cfg(not(unix))]
fn create_artifact(
    _: &Path,
    _: &OsStr,
    _: &[u8],
    _: ExactArtifactSha256,
    _: ExactArtifactLimits,
) -> Result<ExactEvidenceArtifact, LaunchError> {
    Err(LaunchError::ArtifactRejected(
        ArtifactRejection::UnsupportedPlatform,
    ))
}

struct CreatedDirectory {
    armed: bool,
    path: PathBuf,
}

impl CreatedDirectory {
    fn new(path: PathBuf) -> Self {
        Self { armed: true, path }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for CreatedDirectory {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_dir(&self.path);
        }
    }
}

struct CreatedArtifact {
    file: Option<File>,
    path: PathBuf,
}

impl CreatedArtifact {
    fn new(file: File, path: PathBuf) -> Self {
        Self {
            file: Some(file),
            path,
        }
    }

    fn disarm(&mut self) {
        self.file.take();
    }
}

impl Drop for CreatedArtifact {
    fn drop(&mut self) {
        let Some(file) = self.file.take() else {
            return;
        };
        let remove_same_file = same_file(&file, &self.path);
        drop(file);
        if remove_same_file {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(unix)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ArtifactSnapshot {
    size: u64,
    modified_seconds: i64,
    modified_nanoseconds: i64,
    changed_seconds: i64,
    changed_nanoseconds: i64,
}

#[cfg(unix)]
impl ArtifactSnapshot {
    fn from_metadata(metadata: &fs::Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;

        Self {
            size: metadata.len(),
            modified_seconds: metadata.mtime(),
            modified_nanoseconds: metadata.mtime_nsec(),
            changed_seconds: metadata.ctime(),
            changed_nanoseconds: metadata.ctime_nsec(),
        }
    }
}

#[cfg(not(unix))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ArtifactSnapshot;

fn hash_file(file: &File) -> Option<ExactArtifactSha256> {
    let mut file = file.try_clone().ok()?;
    file.seek(SeekFrom::Start(0)).ok()?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Some(ExactArtifactSha256(digest.finalize().into()))
}

#[cfg(unix)]
fn validate_artifact_metadata(metadata: &fs::Metadata) -> Result<(), LaunchError> {
    use std::os::unix::fs::MetadataExt;

    let rejection = if !metadata.is_file() {
        Some(ArtifactRejection::NotRegular)
    } else if metadata.mode() & 0o7777 != 0o600 {
        Some(ArtifactRejection::PrivateModeRequired)
    } else if metadata.nlink() != 1 {
        Some(ArtifactRejection::MultipleLinks)
    } else if metadata.len() == 0 {
        Some(ArtifactRejection::Empty)
    } else {
        None
    };
    rejection.map_or(Ok(()), |reason| Err(LaunchError::ArtifactRejected(reason)))
}

fn opaque_mcap_name(name: Option<&OsStr>) -> bool {
    let Some(name) = name.and_then(OsStr::to_str) else {
        return false;
    };
    let Some(stem) = name.strip_suffix(".mcap") else {
        return false;
    };
    stem.len() == 32
        && stem
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn validate_executable(path: &Path) -> Result<(), LaunchError> {
    if !path.is_absolute() {
        return Err(LaunchError::ExecutableRejected);
    }
    let metadata = fs::symlink_metadata(path).map_err(|_| LaunchError::ExecutableRejected)?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || !executable(&metadata) {
        return Err(LaunchError::ExecutableRejected);
    }
    Ok(())
}

#[cfg(unix)]
fn executable(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;

    metadata.mode() & 0o111 != 0
}

#[cfg(not(unix))]
const fn executable(_: &fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn same_file(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;

    file.metadata()
        .ok()
        .zip(fs::symlink_metadata(path).ok())
        .is_some_and(|(opened, current)| {
            !current.file_type().is_symlink()
                && current.is_file()
                && opened.dev() == current.dev()
                && opened.ino() == current.ino()
        })
}

#[cfg(not(unix))]
fn same_file(_: &File, _: &Path) -> bool {
    false
}
