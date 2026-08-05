use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use engram_execution::{
    ExecuteAuthorized, ExecutionError, ProcedureRunReceipt, ProcessRobot, ProcessRunCommand,
    ProcessRunSnapshot, SimRobot, ADAPTER_ID, ADAPTER_VERSION,
};

const PROGRAM_ENV: &str = "ENGRAM_PROCEDURE_ADAPTER_PROGRAM";
const ADAPTER_ID_ENV: &str = "ENGRAM_PROCEDURE_ADAPTER_ID";
const ADAPTER_VERSION_ENV: &str = "ENGRAM_PROCEDURE_ADAPTER_VERSION";
const TIMEOUT_ENV: &str = "ENGRAM_PROCEDURE_ADAPTER_TIMEOUT_MS";
const JOURNAL_PATH_ENV: &str = "ENGRAM_PROCEDURE_ADAPTER_JOURNAL_PATH";
const PROCESS_FIXTURE_ADAPTER_ID: &str = "engram-sim/process-fixture";
const PROCESS_FIXTURE_ADAPTER_VERSION: &str = "v1";
const PROCESS_FIXTURE_PROGRAM: &str = "engram-process-adapter-fixture";
const MAX_TIMEOUT_MILLIS: u64 = 300_000;
pub(crate) const SIMULATOR_CAPABILITY: &str = "DETERMINISTIC_SIMULATED_TWO_EMBODIMENT_PILOT";
pub(crate) const PROCESS_FIXTURE_CAPABILITY: &str = "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";

#[derive(Clone, Debug)]
pub(crate) enum ProcedureRuntime {
    Simulator,
    ProcessFixture {
        program: Arc<PathBuf>,
        timeout: Duration,
        journal_path: Arc<PathBuf>,
    },
}

impl ProcedureRuntime {
    pub(crate) fn from_environment() -> Result<Self, String> {
        let program = std::env::var(PROGRAM_ENV).ok();
        let adapter_id = std::env::var(ADAPTER_ID_ENV).ok();
        let adapter_version = std::env::var(ADAPTER_VERSION_ENV).ok();
        let timeout = std::env::var(TIMEOUT_ENV).ok();
        let journal_path = std::env::var(JOURNAL_PATH_ENV).ok();
        let configured = [
            (PROGRAM_ENV, program.is_some()),
            (ADAPTER_ID_ENV, adapter_id.is_some()),
            (ADAPTER_VERSION_ENV, adapter_version.is_some()),
            (TIMEOUT_ENV, timeout.is_some()),
            (JOURNAL_PATH_ENV, journal_path.is_some()),
        ];
        if configured.iter().all(|(_, present)| !present) {
            return Ok(Self::Simulator);
        }
        let missing = configured
            .iter()
            .filter_map(|(name, present)| (!present).then_some(*name))
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            return Err(format!(
                "incomplete procedure-adapter configuration; missing {}",
                missing.join(", ")
            ));
        }
        let (
            Some(program),
            Some(adapter_id),
            Some(adapter_version),
            Some(timeout),
            Some(journal_path),
        ) = (program, adapter_id, adapter_version, timeout, journal_path)
        else {
            unreachable!("presence checked above");
        };
        let current_executable = std::env::current_exe()
            .map_err(|_| "current engram-http executable path is unavailable".to_owned())?;
        configured_process_fixture(
            PathBuf::from(program),
            PathBuf::from(journal_path),
            adapter_id,
            adapter_version,
            timeout,
            &current_executable,
        )
    }

    pub(crate) fn adapter_id(&self) -> &str {
        match self {
            Self::Simulator => ADAPTER_ID,
            Self::ProcessFixture { .. } => PROCESS_FIXTURE_ADAPTER_ID,
        }
    }

    pub(crate) fn adapter_version(&self) -> &str {
        match self {
            Self::Simulator => ADAPTER_VERSION,
            Self::ProcessFixture { .. } => PROCESS_FIXTURE_ADAPTER_VERSION,
        }
    }

    pub(crate) fn capability(&self) -> &'static str {
        match self {
            Self::Simulator => SIMULATOR_CAPABILITY,
            Self::ProcessFixture { .. } => PROCESS_FIXTURE_CAPABILITY,
        }
    }

    pub(crate) const fn supports_durable_reconciliation(&self) -> bool {
        matches!(self, Self::ProcessFixture { .. })
    }

    pub(crate) async fn apply_authorized(
        &self,
        command: ProcessRunCommand<'_>,
    ) -> Result<ProcessRunSnapshot, ExecutionError> {
        let request = match command {
            ProcessRunCommand::Start { request, .. }
            | ProcessRunCommand::Observe { request, .. }
            | ProcessRunCommand::RequestCancel { request, .. } => request,
        };
        match self {
            Self::Simulator => Err(ExecutionError::ExecutionPending {
                execution_id: request.execution.execution_id().as_str().to_owned(),
            }),
            Self::ProcessFixture {
                program,
                timeout,
                journal_path,
            } => {
                let mut adapter = ProcessRobot::new(
                    request.procedure.robot_id(),
                    request.procedure.robot_manifest_version(),
                    PROCESS_FIXTURE_ADAPTER_ID,
                    PROCESS_FIXTURE_ADAPTER_VERSION,
                    program.as_path(),
                    *timeout,
                )?
                .with_journal_path(journal_path.as_path())?;
                adapter.apply_authorized(command).await
            }
        }
    }

    pub(crate) async fn execute_authorized(
        &self,
        request: ExecuteAuthorized<'_>,
    ) -> Result<ProcedureRunReceipt, ExecutionError> {
        match self {
            Self::Simulator => {
                let simulator = SimRobot::new(
                    request.procedure.robot_id(),
                    request.procedure.robot_manifest_version(),
                )?;
                let mut simulator = if request.procedure.robot_id() == "robot_b" {
                    simulator.with_fail_once("grasp", "grasp_failed")?
                } else {
                    simulator
                };
                simulator.execute_authorized(request)
            }
            Self::ProcessFixture {
                program,
                timeout,
                journal_path,
            } => {
                let mut adapter = ProcessRobot::new(
                    request.procedure.robot_id(),
                    request.procedure.robot_manifest_version(),
                    PROCESS_FIXTURE_ADAPTER_ID,
                    PROCESS_FIXTURE_ADAPTER_VERSION,
                    program.as_path(),
                    *timeout,
                )?
                .with_journal_path(journal_path.as_path())?;
                adapter.execute_authorized(request).await
            }
        }
    }
}

fn configured_process_fixture(
    program: PathBuf,
    journal_path: PathBuf,
    adapter_id: String,
    adapter_version: String,
    timeout: String,
    current_executable: &Path,
) -> Result<ProcedureRuntime, String> {
    if adapter_id != PROCESS_FIXTURE_ADAPTER_ID {
        return Err(format!(
            "{ADAPTER_ID_ENV} must equal {PROCESS_FIXTURE_ADAPTER_ID}"
        ));
    }
    if adapter_version != PROCESS_FIXTURE_ADAPTER_VERSION {
        return Err(format!(
            "{ADAPTER_VERSION_ENV} must equal {PROCESS_FIXTURE_ADAPTER_VERSION}"
        ));
    }
    let timeout_millis = timeout
        .parse::<u64>()
        .map_err(|_| format!("{TIMEOUT_ENV} must be an integer from 1 to 300000"))?;
    if !(1..=MAX_TIMEOUT_MILLIS).contains(&timeout_millis) {
        return Err(format!("{TIMEOUT_ENV} must be an integer from 1 to 300000"));
    }
    if !journal_path.is_absolute() {
        return Err(format!("{JOURNAL_PATH_ENV} must be an absolute path"));
    }
    if !journal_path.parent().is_some_and(Path::is_dir) {
        return Err(format!(
            "{JOURNAL_PATH_ENV} parent must be an existing directory"
        ));
    }
    if journal_path.exists() && !journal_path.is_file() {
        return Err(format!("{JOURNAL_PATH_ENV} must name a file path"));
    }
    if !program.is_absolute() {
        return Err(format!("{PROGRAM_ENV} must be an absolute path"));
    }
    let program = program
        .canonicalize()
        .map_err(|_| format!("{PROGRAM_ENV} must name an existing file"))?;
    if !program.is_file() {
        return Err(format!("{PROGRAM_ENV} must name an existing file"));
    }
    if program.file_name() != Some(OsStr::new(PROCESS_FIXTURE_PROGRAM)) {
        return Err(format!(
            "{PROGRAM_ENV} filename must be {PROCESS_FIXTURE_PROGRAM}"
        ));
    }
    let current_executable = current_executable
        .canonicalize()
        .map_err(|_| "current engram-http executable path is unavailable".to_owned())?;
    if program.parent() != current_executable.parent() {
        return Err(format!(
            "{PROGRAM_ENV} must be in the same directory as the current engram-http executable"
        ));
    }

    let timeout = Duration::from_millis(timeout_millis);
    ProcessRobot::new(
        "configuration_probe",
        "configuration_probe",
        PROCESS_FIXTURE_ADAPTER_ID,
        PROCESS_FIXTURE_ADAPTER_VERSION,
        &program,
        timeout,
    )
    .and_then(|adapter| adapter.with_journal_path(&journal_path))
    .map_err(|_| "procedure-adapter fixture configuration is invalid".to_owned())?;
    Ok(ProcedureRuntime::ProcessFixture {
        program: Arc::new(program),
        timeout,
        journal_path: Arc::new(journal_path),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{configured_process_fixture, ProcedureRuntime};

    const FIXTURE_ADAPTER_ID: &str = "engram-sim/process-fixture";
    const FIXTURE_ADAPTER_VERSION: &str = "v1";
    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let directory = std::env::temp_dir().join(format!(
                "engram-inspector-procedure-runtime-{}-{sequence}",
                std::process::id()
            ));
            fs::create_dir(&directory).expect("unique test directory is created");
            Self(directory)
        }

        fn file(&self, relative: impl AsRef<Path>) -> PathBuf {
            let path = self.0.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("test file parent is created");
            }
            fs::write(&path, []).expect("test file is created");
            path
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).expect("test directory is removed");
        }
    }

    fn configure(
        program: &Path,
        journal_path: &Path,
        adapter_id: &str,
        adapter_version: &str,
        current_executable: &Path,
    ) -> Result<ProcedureRuntime, String> {
        configured_process_fixture(
            program.to_path_buf(),
            journal_path.to_path_buf(),
            adapter_id.to_owned(),
            adapter_version.to_owned(),
            "10000".to_owned(),
            current_executable,
        )
    }

    #[test]
    fn exact_sibling_fixture_is_the_only_accepted_process_runtime() {
        let directory = TestDirectory::new();
        let current_executable = directory.file("engram-http");
        let program = directory.file("engram-process-adapter-fixture");
        let journal_path = directory.0.join("dispatch.sqlite");

        let runtime = configure(
            &program,
            &journal_path,
            FIXTURE_ADAPTER_ID,
            FIXTURE_ADAPTER_VERSION,
            &current_executable,
        )
        .expect("exact bundled fixture is accepted");

        assert_eq!(runtime.adapter_id(), FIXTURE_ADAPTER_ID);
        assert_eq!(runtime.adapter_version(), FIXTURE_ADAPTER_VERSION);
        assert_eq!(
            runtime.capability(),
            "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT"
        );
        assert!(runtime.supports_durable_reconciliation());
    }

    #[test]
    fn simulator_does_not_claim_durable_reconciliation() {
        assert!(!ProcedureRuntime::Simulator.supports_durable_reconciliation());
    }

    #[test]
    fn process_runtime_rejects_non_fixture_identity() {
        let directory = TestDirectory::new();
        let current_executable = directory.file("engram-http");
        let program = directory.file("engram-process-adapter-fixture");
        let journal_path = directory.0.join("dispatch.sqlite");

        assert!(configure(
            &program,
            &journal_path,
            "engram-vendor/real-robot",
            FIXTURE_ADAPTER_VERSION,
            &current_executable,
        )
        .expect_err("arbitrary adapter ID is rejected")
        .contains("ENGRAM_PROCEDURE_ADAPTER_ID"));
        assert!(configure(
            &program,
            &journal_path,
            FIXTURE_ADAPTER_ID,
            "v2",
            &current_executable,
        )
        .expect_err("arbitrary adapter version is rejected")
        .contains("ENGRAM_PROCEDURE_ADAPTER_VERSION"));
    }

    #[test]
    fn process_runtime_rejects_wrong_filename_or_directory() {
        let directory = TestDirectory::new();
        let current_executable = directory.file("bin/engram-http");
        let wrong_name = directory.file("bin/vendor-adapter");
        let wrong_directory = directory.file("other/engram-process-adapter-fixture");
        let journal_path = directory.0.join("dispatch.sqlite");

        assert!(configure(
            &wrong_name,
            &journal_path,
            FIXTURE_ADAPTER_ID,
            FIXTURE_ADAPTER_VERSION,
            &current_executable,
        )
        .expect_err("wrong executable filename is rejected")
        .contains("engram-process-adapter-fixture"));
        assert!(configure(
            &wrong_directory,
            &journal_path,
            FIXTURE_ADAPTER_ID,
            FIXTURE_ADAPTER_VERSION,
            &current_executable,
        )
        .expect_err("fixture outside the HTTP executable directory is rejected")
        .contains("same directory"));
    }

    #[cfg(unix)]
    #[test]
    fn process_runtime_rejects_sibling_symlink_to_an_external_fixture() {
        use std::os::unix::fs::symlink;

        let directory = TestDirectory::new();
        let current_executable = directory.file("bin/engram-http");
        let external_fixture = directory.file("other/engram-process-adapter-fixture");
        let sibling_link = directory.0.join("bin/engram-process-adapter-fixture");
        let journal_path = directory.0.join("dispatch.sqlite");
        symlink(external_fixture, &sibling_link).expect("fixture symlink is created");

        assert!(configure(
            &sibling_link,
            &journal_path,
            FIXTURE_ADAPTER_ID,
            FIXTURE_ADAPTER_VERSION,
            &current_executable,
        )
        .expect_err("canonical external fixture is rejected")
        .contains("same directory"));
    }

    #[test]
    fn process_runtime_requires_an_absolute_journal_with_an_existing_parent() {
        let directory = TestDirectory::new();
        let current_executable = directory.file("engram-http");
        let program = directory.file("engram-process-adapter-fixture");

        assert!(configure(
            &program,
            Path::new("dispatch.sqlite"),
            FIXTURE_ADAPTER_ID,
            FIXTURE_ADAPTER_VERSION,
            &current_executable,
        )
        .expect_err("relative journal path is rejected")
        .contains("ENGRAM_PROCEDURE_ADAPTER_JOURNAL_PATH"));

        assert!(configure(
            &program,
            &directory.0.join("missing/dispatch.sqlite"),
            FIXTURE_ADAPTER_ID,
            FIXTURE_ADAPTER_VERSION,
            &current_executable,
        )
        .expect_err("missing journal parent is rejected")
        .contains("parent"));
    }
}
