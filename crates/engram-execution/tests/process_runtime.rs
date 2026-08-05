use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use engram_decision::{
    commit, evaluate, ActionProposal, AuthorityState, CommitRequest, DecisionRequest, EffectRisk,
    ExecutionTargetReceipt, Id, MemoryInput, MemoryStatus, PlannerPreference, PolicyInput,
    PolicyVerdict, RepairAvailability, SafetyVerdict, UnixMillis, VersionStamp,
};
use engram_execution::{
    ExecuteAuthorized, ExecutionError, ProcedureRunEvent, ProcedureRunStatus, ProcessRobot,
};
use engram_skill::{
    bind, BoundProcedure, Checkpoint, Constraint, EmbodimentRequirements, ExecutionTarget,
    Procedure, RobotManifest, SafetyClass, SemanticPredicate, SkillContract, SkillSlot,
};
use rusqlite::{params, Connection};

const ADAPTER_ID: &str = "engram-sim/process-fixture";
const ADAPTER_VERSION: &str = "v0";

fn set(values: &[&str]) -> BTreeSet<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn skill(id: &str, effect: &str, sensor: &str) -> SkillContract {
    SkillContract {
        skill_id: id.to_owned(),
        version: "1".to_owned(),
        effects: set(&[effect]),
        required_sensors: if sensor.is_empty() {
            BTreeSet::new()
        } else {
            set(&[sensor])
        },
        safety_class: SafetyClass::Protected,
        cancellation: "bounded_stop".to_owned(),
        embodiment_payload: BTreeMap::from([(
            "joint_trajectory".to_owned(),
            "robot-local".to_owned(),
        )]),
    }
}

fn procedure() -> Procedure {
    Procedure {
        procedure_id: "put_away_personal_item".to_owned(),
        version: "7".to_owned(),
        name: "Put away a personal item".to_owned(),
        goal: SemanticPredicate::new("located_in", &["$item", "$destination"]),
        parameters: BTreeMap::from([
            ("destination".to_owned(), "Container".to_owned()),
            ("item".to_owned(), "Object".to_owned()),
        ]),
        preconditions: vec![SemanticPredicate::new(
            "access_authorized",
            &["$destination"],
        )],
        constraints: vec![Constraint {
            id: "private_space".to_owned(),
            expression: "do_not_enter_without_current_authority".to_owned(),
        }],
        skill_slots: vec![
            SkillSlot::required(
                "inspect_item",
                "identity_verified($item)",
                SafetyClass::Protected,
            ),
            SkillSlot::required("grasp", "held($item)", SafetyClass::Protected),
            SkillSlot::required("navigate", "robot_at($destination)", SafetyClass::Protected),
            SkillSlot::required(
                "place",
                "located_in($item,$destination)",
                SafetyClass::Protected,
            ),
        ],
        checkpoints: vec![
            Checkpoint::new("grasp", "held($item)"),
            Checkpoint::new("place", "located_in($item,$destination)"),
        ],
        failure_recovery: BTreeMap::from([(
            "grasp_failed".to_owned(),
            vec!["reobserve".to_owned(), "alternative_grasp".to_owned()],
        )]),
        embodiment_requirements: EmbodimentRequirements {
            mobility: true,
            manipulation: true,
            minimum_payload_grams: 1_000,
            required_sensors: set(&["rgb"]),
        },
        demonstration_refs: vec!["episode_711".to_owned()],
        validity_conditions: vec!["object_class != hazardous".to_owned()],
    }
}

fn robot_b() -> RobotManifest {
    RobotManifest {
        robot_id: "robot_b".to_owned(),
        version: "manifest-b9".to_owned(),
        mobility: true,
        manipulation: true,
        maximum_payload_grams: 1_500,
        sensors: set(&["depth", "rgb"]),
        skills: vec![
            skill("depth_inspect", "identity_verified($item)", "depth"),
            skill("vacuum_pick", "held($item)", ""),
            skill("omni_nav", "robot_at($destination)", ""),
            skill("vacuum_release", "located_in($item,$destination)", ""),
        ],
    }
}

fn id(value: &str) -> Id {
    Id::new(value).expect("fixture ID is valid")
}

fn version(name: &str, value: &str, hash_byte: char) -> VersionStamp {
    VersionStamp::new(name, value, hash_byte.to_string().repeat(64))
        .expect("fixture version is valid")
}

fn execution(
    execution_id: &str,
    procedure: &BoundProcedure,
    adapter_id: &str,
    adapter_version: &str,
) -> engram_decision::ExecutionReceipt {
    let now = UnixMillis::new(1_700_000_000_000);
    let policy = PolicyInput {
        verdict: PolicyVerdict::Allow,
        version: version("policy", "v0", 'a'),
    };
    let memory = MemoryInput {
        snapshot_id: id("01989abc-0000-7000-8000-000000000401"),
        belief_id: id("01989abc-0000-7000-8000-000000000402"),
        belief_history_id: id("01989abc-0000-7000-8000-000000000403"),
        subject_entity_id: id("01989abc-0000-7000-8000-000000000404"),
        selected_owner_id: Some(id("01989abc-0000-7000-8000-0000000000b0")),
        status: MemoryStatus::Provisional,
        projection_version: version("projection", "v0", 'b'),
        adjudicator_version: version("adjudicator", "v0", 'c'),
    };
    let trace = evaluate(DecisionRequest {
        decision_id: id("01989abc-0000-7000-8000-000000000301"),
        now,
        requested_expires_at: UnixMillis::new(1_700_000_100_000),
        safety: SafetyVerdict::Clear,
        proposal: ActionProposal {
            proposal_id: id("01989abc-0000-7000-8000-000000000201"),
            robot_id: id("01989abc-0000-7000-8000-000000000005"),
            task_id: id("01989abc-0000-7000-8000-000000000101"),
            action: "put_away_personal_item".to_owned(),
            intended_recipient_id: id("01989abc-0000-7000-8000-0000000000b0"),
            effect_risk: EffectRisk::LowRisk,
            execution_target: Some(
                ExecutionTargetReceipt::new(
                    procedure.procedure_id(),
                    procedure.procedure_version(),
                    procedure.source_procedure_hash(),
                    procedure.binding_hash(),
                    procedure.robot_id(),
                    procedure.robot_manifest_version(),
                    adapter_id,
                    adapter_version,
                )
                .expect("bound target is exact"),
            ),
        },
        policy: policy.clone(),
        authority: AuthorityState::NotRequired,
        memory: memory.clone(),
        repairs: RepairAvailability {
            inspect: true,
            ask_authorized_person: true,
        },
        planner_preference: PlannerPreference::Accept,
        planner_version: version("planner", "v0", 'd'),
        risk_profile_version: version("risk", "v0", 'e'),
    })
    .expect("fixture decision evaluates");
    commit(CommitRequest {
        execution_id: id(execution_id),
        now: UnixMillis::new(now.value() + 1),
        decision: &trace,
        safety: SafetyVerdict::Clear,
        policy,
        authority: AuthorityState::NotRequired,
        memory,
    })
    .expect("fixture decision commits")
}

fn fixture_program() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_engram-process-adapter-fixture"))
}

fn bound() -> BoundProcedure {
    bind(&procedure(), &robot_b(), ExecutionTarget::BehaviorTreeCpp).expect("Robot B binds")
}

fn adapter(timeout: Duration) -> ProcessRobot {
    ProcessRobot::new(
        "robot_b",
        "manifest-b9",
        ADAPTER_ID,
        ADAPTER_VERSION,
        fixture_program(),
        timeout,
    )
    .expect("fixture adapter configuration is valid")
}

static NEXT_JOURNAL: AtomicU64 = AtomicU64::new(0);

struct TempJournal(PathBuf);

impl TempJournal {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!(
            "engram-process-runtime-{}-{}.sqlite3",
            std::process::id(),
            NEXT_JOURNAL.fetch_add(1, Ordering::Relaxed)
        )))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempJournal {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(self.0.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(self.0.with_extension("sqlite3-shm"));
    }
}

fn durable_adapter(timeout: Duration, journal: &TempJournal) -> ProcessRobot {
    adapter(timeout)
        .with_journal_path(journal.path())
        .expect("absolute journal path is valid")
}

#[tokio::test]
async fn completed_runtime_reopens_as_a_replay_with_original_timestamps() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000629",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let first = durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-durable-replay",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect("first dispatch completes");
    let replay = durable_adapter(Duration::from_secs(10), &journal)
        .reconcile_authorized(ExecuteAuthorized {
            idempotency_key: "process-durable-replay",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect("new process instance replays terminal report");

    assert!(!first.runtime_replayed());
    assert!(replay.runtime_replayed());
    assert_eq!(
        replay.runtime_started_at_unix_millis(),
        first.runtime_started_at_unix_millis()
    );
    assert_eq!(
        replay.runtime_ended_at_unix_millis(),
        first.runtime_ended_at_unix_millis()
    );
    assert!(
        first.runtime_started_at_unix_millis().unwrap()
            <= first.runtime_ended_at_unix_millis().unwrap()
    );
    assert_eq!(replay.trace(), first.trace());
    assert_eq!(replay.evidence_refs(), first.evidence_refs());
}

#[tokio::test]
async fn reconciliation_without_a_robot_local_reservation_never_starts_work() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000634",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let pending = durable_adapter(Duration::from_secs(10), &journal)
        .reconcile_authorized(ExecuteAuthorized {
            idempotency_key: "process-reconcile-missing",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect_err("reconciliation cannot create a missing robot-local reservation");
    assert_eq!(
        pending,
        ExecutionError::ExecutionPending {
            execution_id: execution.execution_id().as_str().to_owned(),
        }
    );

    let first_start = durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-reconcile-missing",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect("a later explicitly authorized start still creates the first local run");
    assert!(!first_start.runtime_replayed());
}

#[tokio::test]
async fn terminal_commit_survives_a_lost_process_reply() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000630",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let first_error = durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-exit-after-complete",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect_err("first child exits after committing its terminal report");
    let recovered = durable_adapter(Duration::from_secs(10), &journal)
        .reconcile_authorized(ExecuteAuthorized {
            idempotency_key: "process-exit-after-complete",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect("retry reconciles the committed terminal report");

    assert_eq!(first_error, ExecutionError::AdapterExited);
    assert!(recovered.runtime_replayed());
    assert_eq!(recovered.status(), ProcedureRunStatus::Succeeded);
    assert!(recovered.runtime_started_at_unix_millis().is_some());
    assert!(recovered.runtime_ended_at_unix_millis().is_some());
}

#[tokio::test]
async fn reserved_runtime_stays_pending_without_redispatch() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000631",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let first_error = durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-exit-after-reserve",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect_err("first child exits after committing its reservation");
    assert_eq!(first_error, ExecutionError::AdapterExited);

    for _ in 0..2 {
        let retry_error = durable_adapter(Duration::from_secs(10), &journal)
            .reconcile_authorized(ExecuteAuthorized {
                idempotency_key: "process-exit-after-reserve",
                execution: &execution,
                procedure: &bound,
            })
            .await
            .expect_err("reserved execution remains pending");
        assert_eq!(
            retry_error,
            ExecutionError::ExecutionPending {
                execution_id: execution.execution_id().as_str().to_owned(),
            }
        );
    }
}

#[tokio::test]
async fn journal_conflicts_across_process_instances_on_key_or_execution_identity() {
    let journal = TempJournal::new();
    let bound = bound();
    let first_execution = execution(
        "01989abc-0000-7000-8000-000000000632",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let different_execution = execution(
        "01989abc-0000-7000-8000-000000000633",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-durable-conflict",
            execution: &first_execution,
            procedure: &bound,
        })
        .await
        .expect("first identity completes");

    let same_key = durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-durable-conflict",
            execution: &different_execution,
            procedure: &bound,
        })
        .await
        .expect_err("same key cannot identify a different request");
    assert_eq!(
        same_key,
        ExecutionError::IdempotencyConflict {
            idempotency_key: "process-durable-conflict".to_owned(),
        }
    );

    let alternate_key = durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-alternate-key",
            execution: &first_execution,
            procedure: &bound,
        })
        .await
        .expect_err("one execution cannot acquire an alternate key");
    assert_eq!(
        alternate_key,
        ExecutionError::IdempotencyConflict {
            idempotency_key: "process-alternate-key".to_owned(),
        }
    );
}

#[tokio::test]
async fn journal_conflicts_when_only_the_stored_request_digest_drifts() {
    let source_journal = TempJournal::new();
    let target_journal = TempJournal::new();
    let bound = bound();
    let target_execution = execution(
        "01989abc-0000-7000-8000-000000000635",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    durable_adapter(Duration::from_secs(10), &source_journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-digest-only-conflict",
            execution: &target_execution,
            procedure: &bound,
        })
        .await
        .expect("source journal captures the canonical request bytes");
    let (request_json, started_at) = Connection::open(source_journal.path())
        .expect("source journal opens")
        .query_row(
            "SELECT request_json, started_at_unix_millis
             FROM process_run_reservations
             WHERE idempotency_key = ?1",
            ["process-digest-only-conflict"],
            |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, i64>(1)?)),
        )
        .expect("canonical reservation exists");

    let seed_execution = execution(
        "01989abc-0000-7000-8000-000000000636",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    durable_adapter(Duration::from_secs(10), &target_journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-digest-schema-seed",
            execution: &seed_execution,
            procedure: &bound,
        })
        .await
        .expect("target journal schema is initialized");
    Connection::open(target_journal.path())
        .expect("target journal opens")
        .execute(
            "INSERT INTO process_run_reservations (
                 idempotency_key, execution_id, request_digest, request_json,
                 started_at_unix_millis
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                "process-digest-only-conflict",
                target_execution.execution_id().as_str(),
                "0".repeat(64),
                request_json,
                started_at,
            ],
        )
        .expect("fixture inserts one row with only the digest column drifted");

    let conflict = durable_adapter(Duration::from_secs(10), &target_journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-digest-only-conflict",
            execution: &target_execution,
            procedure: &bound,
        })
        .await
        .expect_err("digest-only drift conflicts before simulated work");
    assert_eq!(
        conflict,
        ExecutionError::IdempotencyConflict {
            idempotency_key: "process-digest-only-conflict".to_owned(),
        }
    );
}

#[tokio::test]
async fn journal_reservations_and_reports_reject_update_and_delete() {
    let journal = TempJournal::new();
    let bound = bound();
    let completed_execution = execution(
        "01989abc-0000-7000-8000-000000000637",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-immutable-journal",
            execution: &completed_execution,
            procedure: &bound,
        })
        .await
        .expect("journaled run completes");
    let pending_execution = execution(
        "01989abc-0000-7000-8000-000000000638",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let pending_error = durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-exit-after-reserve",
            execution: &pending_execution,
            procedure: &bound,
        })
        .await
        .expect_err("fixture exits after preserving a reservation without a report");
    assert_eq!(pending_error, ExecutionError::AdapterExited);

    let connection = Connection::open(journal.path()).expect("journal opens");

    let reservation_update = connection.execute(
        "UPDATE process_run_reservations SET request_digest = ?1
         WHERE idempotency_key = ?2",
        params!["0".repeat(64), "process-immutable-journal"],
    );
    let reservation_update_error = reservation_update.expect_err("reservation update is rejected");
    assert!(
        reservation_update_error
            .to_string()
            .contains("process run reservations are immutable"),
        "reservation UPDATE must fail at its immutability trigger: {reservation_update_error}"
    );

    let pending_report_count = connection
        .query_row(
            "SELECT count(*) FROM process_run_reports WHERE idempotency_key = ?1",
            ["process-exit-after-reserve"],
            |row| row.get::<_, i64>(0),
        )
        .expect("pending reservation report count is readable");
    assert_eq!(pending_report_count, 0);
    let reservation_delete = connection.execute(
        "DELETE FROM process_run_reservations WHERE idempotency_key = ?1",
        ["process-exit-after-reserve"],
    );
    let reservation_delete_error = reservation_delete.expect_err("reservation delete is rejected");
    assert!(
        reservation_delete_error
            .to_string()
            .contains("process run reservations are immutable"),
        "reservation DELETE without a report must fail at its immutability trigger: {reservation_delete_error}"
    );

    let report_update = connection.execute(
        "UPDATE process_run_reports SET ended_at_unix_millis = ended_at_unix_millis + 1
         WHERE idempotency_key = ?1",
        ["process-immutable-journal"],
    );
    let report_update_error = report_update.expect_err("terminal report update is rejected");
    assert!(
        report_update_error
            .to_string()
            .contains("process run reports are immutable"),
        "report UPDATE must fail at its immutability trigger: {report_update_error}"
    );

    let report_delete = connection.execute(
        "DELETE FROM process_run_reports WHERE idempotency_key = ?1",
        ["process-immutable-journal"],
    );
    let report_delete_error = report_delete.expect_err("terminal report delete is rejected");
    assert!(
        report_delete_error
            .to_string()
            .contains("process run reports are immutable"),
        "report DELETE must fail at its immutability trigger: {report_delete_error}"
    );
}

#[tokio::test]
async fn external_process_observations_become_an_engram_owned_receipt() {
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000621",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let mut adapter = adapter(Duration::from_secs(10));

    let receipt = adapter
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-happy",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect("external fixture executes");

    assert_eq!(receipt.status(), ProcedureRunStatus::Succeeded);
    assert_eq!(
        receipt.decision_execution_id(),
        execution.execution_id().as_str()
    );
    assert_eq!(receipt.adapter_id(), ADAPTER_ID);
    assert_eq!(receipt.adapter_version(), ADAPTER_VERSION);
    assert!(!receipt.runtime_replayed());
    assert!(receipt.runtime_started_at_unix_millis().is_some());
    assert!(receipt.runtime_ended_at_unix_millis().is_some());
    assert_eq!(receipt.robot_id(), "robot_b");
    assert_eq!(receipt.evidence_refs().len(), 4);
    assert!(receipt
        .evidence_refs()
        .iter()
        .all(|reference| reference.starts_with("fixture://")));
    assert_eq!(
        receipt.observed_effects(),
        [
            "identity_verified($item)",
            "held($item)",
            "robot_at($destination)",
            "located_in($item,$destination)",
        ]
    );
    assert!(receipt
        .trace()
        .iter()
        .any(|event| matches!(event, ProcedureRunEvent::Recovery { failure_code, actions, .. }
            if failure_code == "grasp_failed" && actions.last().map(String::as_str) == Some("alternative_grasp"))));
    assert!(matches!(
        receipt.trace().last(),
        Some(ProcedureRunEvent::Postcondition { passed: true, .. })
    ));
}

#[tokio::test]
async fn unverified_raw_observation_is_outcome_unknown_not_success() {
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000627",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let receipt = adapter(Duration::from_secs(10))
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-unverified-observation",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect("a well-formed but unverifiable report still yields a receipt");

    assert_eq!(receipt.status(), ProcedureRunStatus::OutcomeUnknown);
    assert!(!receipt
        .observed_effects()
        .iter()
        .any(|effect| effect == "located_in($item,$destination)"));
}

#[tokio::test]
async fn one_unmapped_observation_keeps_a_mixed_report_outcome_unknown() {
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000628",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let receipt = adapter(Duration::from_secs(10))
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-mixed-observation",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect("a well-formed mixed report still yields a conservative receipt");

    assert_eq!(receipt.status(), ProcedureRunStatus::OutcomeUnknown);
    assert!(receipt
        .observed_effects()
        .iter()
        .any(|effect| effect == "located_in($item,$destination)"));
}

#[tokio::test]
async fn target_mismatch_stops_before_attempting_to_launch_the_program() {
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000622",
        &bound,
        "wrong-adapter",
        ADAPTER_VERSION,
    );
    let mut adapter = ProcessRobot::new(
        "robot_b",
        "manifest-b9",
        ADAPTER_ID,
        ADAPTER_VERSION,
        Path::new("/definitely/not/a/real/engram-adapter"),
        Duration::from_millis(100),
    )
    .expect("an absolute trusted program path is valid configuration");

    assert_eq!(
        adapter
            .execute_authorized(ExecuteAuthorized {
                idempotency_key: "process-target-mismatch",
                execution: &execution,
                procedure: &bound,
            })
            .await
            .expect_err("target mismatch must fail before launch"),
        ExecutionError::ExecutionTargetMismatch
    );
}

#[tokio::test]
async fn malformed_or_identity_mismatched_reports_never_become_receipts() {
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000623",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );

    for (key, expected) in [
        ("process-malformed", ExecutionError::MalformedAdapterReport),
        (
            "process-wrong-identity",
            ExecutionError::AdapterReportMismatch,
        ),
        (
            "process-wrong-evidence",
            ExecutionError::InvalidAdapterTrace,
        ),
    ] {
        let error = adapter(Duration::from_secs(10))
            .execute_authorized(ExecuteAuthorized {
                idempotency_key: key,
                execution: &execution,
                procedure: &bound,
            })
            .await
            .expect_err("untrusted report must fail closed");
        assert_eq!(error, expected);
    }
}

#[tokio::test]
async fn process_deadline_is_bounded() {
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000624",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let error = adapter(Duration::from_millis(25))
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-timeout",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect_err("slow adapter must time out");

    assert_eq!(
        error,
        ExecutionError::AdapterTimedOut { timeout_millis: 25 }
    );
}

#[tokio::test]
async fn identical_key_replays_and_different_execution_conflicts() {
    let bound = bound();
    let first_execution = execution(
        "01989abc-0000-7000-8000-000000000625",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let different_execution = execution(
        "01989abc-0000-7000-8000-000000000626",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let mut adapter = adapter(Duration::from_secs(10));
    let first = adapter
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-stable-key",
            execution: &first_execution,
            procedure: &bound,
        })
        .await
        .expect("first execution succeeds");
    let replay = adapter
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-stable-key",
            execution: &first_execution,
            procedure: &bound,
        })
        .await
        .expect("same input replays");

    assert_eq!(replay, first);
    assert_eq!(
        adapter
            .execute_authorized(ExecuteAuthorized {
                idempotency_key: "process-stable-key",
                execution: &different_execution,
                procedure: &bound,
            })
            .await
            .expect_err("same key with different input conflicts"),
        ExecutionError::IdempotencyConflict {
            idempotency_key: "process-stable-key".to_owned()
        }
    );
}
