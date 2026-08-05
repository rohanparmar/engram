use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use engram_execution::{
    ExecuteAuthorized, ExecutionError, ProcedureRunReceipt, ProcessRobot, SimRobot, ADAPTER_ID,
    ADAPTER_VERSION,
};

const PROGRAM_ENV: &str = "ENGRAM_PROCEDURE_ADAPTER_PROGRAM";
const ADAPTER_ID_ENV: &str = "ENGRAM_PROCEDURE_ADAPTER_ID";
const ADAPTER_VERSION_ENV: &str = "ENGRAM_PROCEDURE_ADAPTER_VERSION";
const TIMEOUT_ENV: &str = "ENGRAM_PROCEDURE_ADAPTER_TIMEOUT_MS";
const MAX_TIMEOUT_MILLIS: u64 = 300_000;

#[derive(Clone, Debug)]
pub(crate) enum ProcedureRuntime {
    Simulator,
    Process {
        program: Arc<PathBuf>,
        adapter_id: Arc<str>,
        adapter_version: Arc<str>,
        timeout: Duration,
    },
}

impl ProcedureRuntime {
    pub(crate) fn from_environment() -> Result<Self, String> {
        let program = std::env::var(PROGRAM_ENV).ok();
        let adapter_id = std::env::var(ADAPTER_ID_ENV).ok();
        let adapter_version = std::env::var(ADAPTER_VERSION_ENV).ok();
        let timeout = std::env::var(TIMEOUT_ENV).ok();
        let configured = [
            (PROGRAM_ENV, program.is_some()),
            (ADAPTER_ID_ENV, adapter_id.is_some()),
            (ADAPTER_VERSION_ENV, adapter_version.is_some()),
            (TIMEOUT_ENV, timeout.is_some()),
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
        let (Some(program), Some(adapter_id), Some(adapter_version), Some(timeout)) =
            (program, adapter_id, adapter_version, timeout)
        else {
            unreachable!("presence checked above");
        };
        let program = PathBuf::from(program);
        let timeout_millis = timeout
            .parse::<u64>()
            .map_err(|_| format!("{TIMEOUT_ENV} must be an integer from 1 to 300000"))?;
        if !program.is_absolute() {
            return Err(format!("{PROGRAM_ENV} must be an absolute path"));
        }
        if !program.is_file() {
            return Err(format!("{PROGRAM_ENV} must name an existing file"));
        }
        if !exact_text(&adapter_id) {
            return Err(format!("{ADAPTER_ID_ENV} must be exact non-empty text"));
        }
        if !exact_text(&adapter_version) {
            return Err(format!(
                "{ADAPTER_VERSION_ENV} must be exact non-empty text"
            ));
        }
        if !(1..=MAX_TIMEOUT_MILLIS).contains(&timeout_millis) {
            return Err(format!("{TIMEOUT_ENV} must be an integer from 1 to 300000"));
        }
        let timeout = Duration::from_millis(timeout_millis);
        ProcessRobot::new(
            "configuration_probe",
            "configuration_probe",
            &adapter_id,
            &adapter_version,
            &program,
            timeout,
        )
        .map_err(|_| "procedure-adapter configuration is invalid".to_owned())?;
        Ok(Self::Process {
            program: Arc::new(program),
            adapter_id: Arc::from(adapter_id),
            adapter_version: Arc::from(adapter_version),
            timeout,
        })
    }

    pub(crate) fn adapter_id(&self) -> &str {
        match self {
            Self::Simulator => ADAPTER_ID,
            Self::Process { adapter_id, .. } => adapter_id,
        }
    }

    pub(crate) fn adapter_version(&self) -> &str {
        match self {
            Self::Simulator => ADAPTER_VERSION,
            Self::Process {
                adapter_version, ..
            } => adapter_version,
        }
    }

    pub(crate) fn capability(&self) -> &'static str {
        match self {
            Self::Simulator => "DETERMINISTIC_SIMULATED_TWO_EMBODIMENT_PILOT",
            Self::Process { .. } => "EXTERNAL_ROBOT_LOCAL_PROCESS_PILOT",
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
            Self::Process {
                program,
                adapter_id,
                adapter_version,
                timeout,
            } => {
                let mut adapter = ProcessRobot::new(
                    request.procedure.robot_id(),
                    request.procedure.robot_manifest_version(),
                    adapter_id.as_ref(),
                    adapter_version.as_ref(),
                    program.as_path(),
                    *timeout,
                )?;
                adapter.execute_authorized(request).await
            }
        }
    }
}

fn exact_text(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.contains('\0') && value.len() <= 4_096
}
