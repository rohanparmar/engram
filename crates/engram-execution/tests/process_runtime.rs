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
    ExecuteAuthorized, ExecutionError, ProcedureEffectVerdict, ProcedureRunEvent,
    ProcedureRunStatus, ProcedureRunTermination, ProcessLifecycleEvent, ProcessRobot,
    ProcessRunCommand, ProcessRunPhase, ProcessRunSnapshot, PROCESS_PROTOCOL_VERSION,
};
use engram_skill::{
    bind, BoundProcedure, Checkpoint, Constraint, EmbodimentRequirements, ExecutionTarget,
    Procedure, RobotManifest, SafetyClass, SemanticPredicate, SkillContract, SkillSlot,
};
use rusqlite::{params, Connection};

const ADAPTER_ID: &str = "engram-sim/process-fixture";
const ADAPTER_VERSION: &str = "v4";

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

fn lifecycle_counts(journal: &TempJournal, idempotency_key: &str) -> (i64, i64, i64) {
    Connection::open(journal.path())
        .expect("journal opens")
        .query_row(
            "SELECT
                 (SELECT count(*) FROM process_run_lifecycle_events
                  WHERE idempotency_key = ?1),
                 (SELECT count(*) FROM process_run_cancellations
                  WHERE idempotency_key = ?1),
                 (SELECT count(*) FROM process_run_reports
                  WHERE idempotency_key = ?1)",
            [idempotency_key],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .expect("lifecycle counts are readable")
}

fn lifecycle_kinds(journal: &TempJournal, idempotency_key: &str) -> Vec<String> {
    let connection = Connection::open(journal.path()).expect("journal opens");
    let mut statement = connection
        .prepare(
            "SELECT kind FROM process_run_lifecycle_events
             WHERE idempotency_key = ?1 ORDER BY sequence",
        )
        .expect("lifecycle query prepares");
    statement
        .query_map([idempotency_key], |row| row.get(0))
        .expect("lifecycle query runs")
        .collect::<Result<Vec<_>, _>>()
        .expect("lifecycle kinds are readable")
}

fn progress_rows(journal: &TempJournal, idempotency_key: &str) -> Vec<(i64, Vec<u8>)> {
    let connection = Connection::open(journal.path()).expect("journal opens");
    let mut statement = connection
        .prepare(
            "SELECT event_sequence, event_json
             FROM process_run_progress_events
             WHERE idempotency_key = ?1
             ORDER BY event_sequence",
        )
        .expect("progress query prepares");
    statement
        .query_map([idempotency_key], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?))
        })
        .expect("progress query runs")
        .collect::<Result<Vec<_>, _>>()
        .expect("progress rows are readable")
}

fn stored_report(journal: &TempJournal, idempotency_key: &str) -> serde_json::Value {
    let report_json = Connection::open(journal.path())
        .expect("journal opens")
        .query_row(
            "SELECT report_json FROM process_run_reports WHERE idempotency_key = ?1",
            [idempotency_key],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .expect("terminal report is durable");
    serde_json::from_slice(&report_json).expect("terminal report is valid JSON")
}

fn assert_mixed_observation_prefix_is_durable(journal: &TempJournal, idempotency_key: &str) {
    let report = stored_report(journal, idempotency_key);
    let observations = report
        .pointer("/events/0/observations")
        .and_then(serde_json::Value::as_array)
        .expect("stored prefix retains its observations");
    assert_eq!(observations.len(), 2);
    assert_eq!(
        observations[0].get("evidence_ref"),
        observations[1].get("evidence_ref")
    );
    assert_eq!(
        observations
            .iter()
            .filter_map(|observation| observation.get("schema"))
            .collect::<Vec<_>>(),
        ["engram.sim.identity.v0", "engram.sim.unmapped.v0"]
    );
}

fn progress_values(rows: &[(i64, Vec<u8>)]) -> Vec<serde_json::Value> {
    rows.iter()
        .map(|(_, event_json)| {
            serde_json::from_slice(event_json).expect("progress event is valid JSON")
        })
        .collect()
}

fn assert_report_events_match_progress(
    journal: &TempJournal,
    idempotency_key: &str,
    expected_event_count: usize,
) {
    let progress = progress_rows(journal, idempotency_key);
    assert_eq!(progress.len(), expected_event_count);
    assert_eq!(
        stored_report(journal, idempotency_key).get("events"),
        Some(&serde_json::Value::Array(progress_values(&progress)))
    );
}

fn assert_progress_rows_are_immutable_and_contiguous(
    journal: &TempJournal,
    idempotency_key: &str,
    rows: &[(i64, Vec<u8>)],
) {
    let connection = Connection::open(journal.path()).expect("journal opens");
    assert_immutable(
        connection.execute(
            "UPDATE process_run_progress_events SET event_json = ?1
             WHERE idempotency_key = ?2 AND event_sequence = 1",
            params![&rows[0].1, idempotency_key],
        ),
        "process run progress events are immutable",
        "progress UPDATE",
    );
    assert_immutable(
        connection.execute(
            "DELETE FROM process_run_progress_events
             WHERE idempotency_key = ?1 AND event_sequence = 1",
            [idempotency_key],
        ),
        "process run progress events are immutable",
        "progress DELETE",
    );
    assert_immutable(
        connection.execute(
            "INSERT INTO process_run_progress_events (
                 idempotency_key, event_sequence, event_json
             ) VALUES (?1, ?2, ?3)",
            params![
                idempotency_key,
                rows.last().expect("progress exists").0 + 2,
                &rows[0].1
            ],
        ),
        "process run progress events must be contiguous",
        "noncontiguous progress INSERT",
    );
}

fn assert_terminal_progress_is_frozen(
    journal: &TempJournal,
    idempotency_key: &str,
    rows: &[(i64, Vec<u8>)],
) {
    let connection = Connection::open(journal.path()).expect("journal opens");
    assert_immutable(
        connection.execute(
            "INSERT INTO process_run_progress_events (
                 idempotency_key, event_sequence, event_json
             ) VALUES (?1, ?2, ?3)",
            params![
                idempotency_key,
                rows.last().expect("progress exists").0 + 1,
                &rows[0].1
            ],
        ),
        "process run progress cannot follow a terminal report",
        "post-terminal progress INSERT",
    );
}

fn assert_immutable(result: rusqlite::Result<usize>, expected_trigger: &str, operation: &str) {
    let error = result.expect_err(operation);
    assert!(
        error.to_string().contains(expected_trigger),
        "{operation} must fail at its immutability trigger: {error}"
    );
}

fn assert_journal_rows_immutable(connection: &Connection) {
    assert_immutable(
        connection.execute(
            "UPDATE process_run_reservations SET request_digest = ?1
             WHERE idempotency_key = ?2",
            params!["0".repeat(64), "process-immutable-journal"],
        ),
        "process run reservations are immutable",
        "reservation UPDATE",
    );

    let pending_report_count = connection
        .query_row(
            "SELECT count(*) FROM process_run_reports WHERE idempotency_key = ?1",
            ["process-exit-after-reserve"],
            |row| row.get::<_, i64>(0),
        )
        .expect("pending reservation report count is readable");
    assert_eq!(pending_report_count, 0);
    assert_immutable(
        connection.execute(
            "DELETE FROM process_run_reservations WHERE idempotency_key = ?1",
            ["process-exit-after-reserve"],
        ),
        "process run reservations are immutable",
        "reservation DELETE without a report",
    );

    assert_immutable(
        connection.execute(
            "UPDATE process_run_reports SET ended_at_unix_millis = ended_at_unix_millis + 1
             WHERE idempotency_key = ?1",
            ["process-immutable-journal"],
        ),
        "process run reports are immutable",
        "report UPDATE",
    );
    assert_immutable(
        connection.execute(
            "DELETE FROM process_run_reports WHERE idempotency_key = ?1",
            ["process-immutable-journal"],
        ),
        "process run reports are immutable",
        "report DELETE",
    );

    assert_immutable(
        connection.execute(
            "UPDATE process_run_lifecycle_events
             SET occurred_at_unix_millis = occurred_at_unix_millis + 1
             WHERE idempotency_key = ?1 AND sequence = 1",
            ["process-immutable-journal"],
        ),
        "process run lifecycle events are immutable",
        "lifecycle UPDATE",
    );
    assert_immutable(
        connection.execute(
            "DELETE FROM process_run_lifecycle_events
             WHERE idempotency_key = ?1 AND sequence = 1",
            ["process-immutable-journal"],
        ),
        "process run lifecycle events are immutable",
        "lifecycle DELETE",
    );

    assert_immutable(
        connection.execute(
            "UPDATE process_run_cancellations SET reason = ?1 WHERE idempotency_key = ?2",
            params!["different_reason", "process-await-safe-stop"],
        ),
        "process run cancellations are immutable",
        "cancellation UPDATE",
    );
    assert_immutable(
        connection.execute(
            "DELETE FROM process_run_cancellations WHERE idempotency_key = ?1",
            ["process-await-safe-stop"],
        ),
        "process run cancellations are immutable",
        "cancellation DELETE",
    );
}

async fn wait_for_lifecycle_cursor(
    journal: &TempJournal,
    idempotency_key: &str,
    expected_cursor: i64,
) {
    // The raced adapters allow ten seconds including child startup. A shorter
    // iteration budget fails before a valid delayed Start can publish its event.
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let cursor = Connection::open_with_flags(
                journal.path(),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .and_then(|connection| {
                connection.query_row(
                    "SELECT COALESCE(max(sequence), 0)
                     FROM process_run_lifecycle_events WHERE idempotency_key = ?1",
                    [idempotency_key],
                    |row| row.get::<_, i64>(0),
                )
            })
            .unwrap_or(0);
            if cursor == expected_cursor {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("journal did not reach lifecycle cursor {expected_cursor}"));
}

fn assert_cancelled_snapshot(
    snapshot: &ProcessRunSnapshot,
    expected_cursor: u64,
    runtime_replayed: bool,
) {
    assert_eq!(
        snapshot.phase(),
        ProcessRunPhase::Terminal(ProcedureRunStatus::Cancelled)
    );
    assert_eq!(snapshot.cursor(), expected_cursor);
    let receipt = snapshot.receipt().expect("terminal receipt is retained");
    assert_eq!(receipt.status(), ProcedureRunStatus::Cancelled);
    assert_eq!(receipt.runtime_cursor(), expected_cursor);
    assert_eq!(receipt.runtime_replayed(), runtime_replayed);
    assert_eq!(
        serde_json::to_value(receipt).expect("runtime receipt serializes")["runtime_cursor"]
            .as_u64(),
        Some(expected_cursor)
    );
}

fn assert_stop_requested_history(snapshot: &ProcessRunSnapshot, cancellation_id: &str) {
    assert!(matches!(
        snapshot.lifecycle_history(),
        [
            ProcessLifecycleEvent::Started { sequence: 1, .. },
            ProcessLifecycleEvent::StopRequested {
                sequence: 2,
                cancellation_id: observed_id,
                reason,
                ..
            }
        ] if observed_id == cancellation_id && reason == "operator_requested"
    ));
}

fn assert_safe_stopped_history(snapshot: &ProcessRunSnapshot, cancellation_id: &str) {
    assert!(matches!(
        snapshot.lifecycle_history(),
        [
            ProcessLifecycleEvent::Started { sequence: 1, .. },
            ProcessLifecycleEvent::StopRequested {
                sequence: 2,
                cancellation_id: observed_id,
                reason,
                ..
            },
            ProcessLifecycleEvent::SafeStopped {
                sequence: 3,
                cancellation_id: safe_stop_id,
                ..
            }
        ] if observed_id == cancellation_id
            && reason == "operator_requested"
            && safe_stop_id == cancellation_id
    ));
}

fn assert_recovered_grasp_progress(snapshot: &ProcessRunSnapshot, execution_id: &str) {
    let progress = snapshot
        .progress()
        .expect("active process snapshot exposes validated progress");
    assert_eq!(progress.version(), 4);
    assert_eq!(
        progress.trace(),
        [
            ProcedureRunEvent::Step {
                sequence: 1,
                slot: "inspect_item".to_owned(),
                skill_id: "depth_inspect".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 1,
                succeeded: true,
                observed_effects: vec!["identity_verified($item)".to_owned()],
                evidence_refs: vec![format!("fixture://{execution_id}/robot_b/inspect_item/1")],
                failure_code: None,
            },
            ProcedureRunEvent::Step {
                sequence: 2,
                slot: "grasp".to_owned(),
                skill_id: "vacuum_pick".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 1,
                succeeded: false,
                observed_effects: Vec::new(),
                evidence_refs: Vec::new(),
                failure_code: Some("grasp_failed".to_owned()),
            },
            ProcedureRunEvent::Recovery {
                sequence: 3,
                failure_code: "grasp_failed".to_owned(),
                actions: vec!["reobserve".to_owned(), "alternative_grasp".to_owned()],
            },
            ProcedureRunEvent::Step {
                sequence: 4,
                slot: "grasp".to_owned(),
                skill_id: "vacuum_pick".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 2,
                succeeded: true,
                observed_effects: vec!["held($item)".to_owned()],
                evidence_refs: vec![format!("fixture://{execution_id}/robot_b/grasp/2")],
                failure_code: None,
            },
            ProcedureRunEvent::Checkpoint {
                sequence: 5,
                after_slot: "grasp".to_owned(),
                expected_effect: "held($item)".to_owned(),
                passed: true,
            },
        ]
    );
}

#[test]
fn private_process_epoch_is_v4() {
    assert_eq!(PROCESS_PROTOCOL_VERSION, "engram.execution.process.v4");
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
async fn reconnect_with_a_replaced_journal_and_cursor_is_start_unconfirmed() {
    let original_journal = TempJournal::new();
    let replacement_journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000641",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-await-safe-stop",
        execution: &execution,
        procedure: &bound,
    };

    let started = durable_adapter(Duration::from_secs(10), &original_journal)
        .apply_authorized(ProcessRunCommand::Start {
            request,
            after_sequence: 0,
        })
        .await
        .expect("the original journal records the accepted start");
    assert_eq!(started.cursor(), 1);

    let missing = durable_adapter(Duration::from_secs(10), &replacement_journal)
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: started.cursor(),
        })
        .await
        .expect("a replaced journal is retryable absence, not an identity conflict");

    assert_eq!(missing.phase(), ProcessRunPhase::StartUnconfirmed);
    assert_eq!(missing.cursor(), 0);
    assert!(missing.events().is_empty());
    assert!(missing.receipt().is_none());
    assert_eq!(
        lifecycle_counts(&replacement_journal, "process-await-safe-stop"),
        (0, 0, 0)
    );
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
async fn journal_rows_reject_update_and_delete() {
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

    let cancelling_execution = execution(
        "01989abc-0000-7000-8000-000000000652",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let cancelling_request = ExecuteAuthorized {
        idempotency_key: "process-await-safe-stop",
        execution: &cancelling_execution,
        procedure: &bound,
    };
    let started = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Start {
            request: cancelling_request,
            after_sequence: 0,
        })
        .await
        .expect("cancellable run starts");
    durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::RequestCancel {
            request: cancelling_request,
            cancellation_id: "01989abc-0000-7000-8000-000000000653",
            reason: "operator_requested",
            after_sequence: started.cursor(),
        })
        .await
        .expect("cancellation row is recorded");

    let connection = Connection::open(journal.path()).expect("journal opens");
    assert_journal_rows_immutable(&connection);
}

#[tokio::test]
async fn cancellation_is_nonterminal_until_safe_stop_and_reconnect_resumes_by_cursor() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000639",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-await-safe-stop",
        execution: &execution,
        procedure: &bound,
    };

    let started = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Start {
            request,
            after_sequence: 0,
        })
        .await
        .expect("newly accepted run starts once and remains active");
    assert_eq!(started.phase(), ProcessRunPhase::Running);
    assert_eq!(started.cursor(), 1);
    assert!(started.receipt().is_none());
    let started_progress = started
        .progress()
        .expect("running snapshot exposes even an empty durable prefix");
    assert_eq!(started_progress.version(), 0);
    assert!(started_progress.trace().is_empty());
    assert!(matches!(
        started.events(),
        [ProcessLifecycleEvent::Started { sequence: 1, .. }]
    ));

    let cancellation_id = "01989abc-0000-7000-8000-000000000640";
    let stop_requested = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::RequestCancel {
            request,
            cancellation_id,
            reason: "operator_requested",
            after_sequence: started.cursor(),
        })
        .await
        .expect("cancellation intent is durably accepted without claiming stop");
    assert_eq!(stop_requested.phase(), ProcessRunPhase::StopRequested);
    assert_eq!(stop_requested.cursor(), 2);
    assert!(stop_requested.receipt().is_none());
    let stop_progress = stop_requested
        .progress()
        .expect("cancel-requested snapshot keeps active progress explicit");
    assert_eq!(stop_progress.version(), 0);
    assert!(stop_progress.trace().is_empty());
    assert!(matches!(
        stop_requested.events(),
        [ProcessLifecycleEvent::StopRequested {
            sequence: 2,
            cancellation_id: observed_id,
            reason,
            ..
        }] if observed_id == cancellation_id && reason == "operator_requested"
    ));
    assert_stop_requested_history(&stop_requested, cancellation_id);

    let safely_stopped = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: stop_requested.cursor(),
        })
        .await
        .expect("fresh adapter resumes and verifies the separately recorded safe stop");
    assert_cancelled_snapshot(&safely_stopped, 3, false);
    assert!(safely_stopped.progress().is_none());
    assert!(matches!(
        safely_stopped.events(),
        [ProcessLifecycleEvent::SafeStopped {
            sequence: 3,
            cancellation_id: observed_id,
            evidence_ref,
            ..
        }] if observed_id == cancellation_id
            && evidence_ref == &format!(
                "fixture://{}/robot_b/safe-stop/{cancellation_id}",
                execution.execution_id().as_str()
            )
    ));
    assert_safe_stopped_history(&safely_stopped, cancellation_id);
    let receipt = safely_stopped
        .receipt()
        .expect("verified safe stop creates a terminal receipt");
    assert_eq!(receipt.evidence_refs().len(), 1);

    let replay = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: stop_requested.cursor(),
        })
        .await
        .expect("another reconnect replays the same terminal suffix");
    assert_eq!(replay.events(), safely_stopped.events());
    assert_cancelled_snapshot(&replay, safely_stopped.cursor(), true);

    let (events, cancellations, reports) = lifecycle_counts(&journal, "process-await-safe-stop");
    assert_eq!((events, cancellations, reports), (3, 1, 1));
}

#[tokio::test]
async fn process_exit_happens_immediately_after_first_durable_event() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000658",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-exit-after-first-durable-event",
        execution: &execution,
        procedure: &bound,
    };

    let error = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Start {
            request,
            after_sequence: 0,
        })
        .await
        .expect_err("fixture exits immediately after its first durable event");
    assert_eq!(error, ExecutionError::AdapterExited);

    let rows = progress_rows(&journal, request.idempotency_key);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, 1);
    let event: serde_json::Value =
        serde_json::from_slice(&rows[0].1).expect("progress event is valid JSON");
    assert_eq!(event.get("kind"), Some(&serde_json::json!("STEP")));
    assert_eq!(event.get("slot"), Some(&serde_json::json!("inspect_item")));
    let connection = Connection::open(journal.path()).expect("journal opens");
    assert_eq!(
        connection
            .query_row(
                "SELECT count(*) FROM process_run_reports WHERE idempotency_key = ?1",
                [request.idempotency_key],
                |row| row.get::<_, i64>(0),
            )
            .expect("report count is readable"),
        0
    );
    assert_eq!(
        lifecycle_kinds(&journal, request.idempotency_key),
        ["STARTED"]
    );
}

#[tokio::test]
async fn process_exit_preserves_durable_prefix_for_later_safe_stop() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution_id = "01989abc-0000-7000-8000-000000000654";
    let execution = execution(execution_id, &bound, ADAPTER_ID, ADAPTER_VERSION);
    let request = ExecuteAuthorized {
        idempotency_key: "process-exit-after-durable-prefix",
        execution: &execution,
        procedure: &bound,
    };
    let start_error = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Start {
            request,
            after_sequence: 0,
        })
        .await
        .expect_err("fixture exits only after its partial progress is durable");
    assert_eq!(start_error, ExecutionError::AdapterExited);

    let durable_events = progress_rows(&journal, request.idempotency_key);
    assert_eq!(
        durable_events
            .iter()
            .map(|(sequence, _)| *sequence)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    assert_progress_rows_are_immutable_and_contiguous(
        &journal,
        request.idempotency_key,
        &durable_events,
    );

    let mut reconnecting_adapter = durable_adapter(Duration::from_secs(10), &journal);
    let started = reconnecting_adapter
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: 0,
        })
        .await
        .expect("fresh process observes the durable running reservation");
    assert_eq!(started.phase(), ProcessRunPhase::Running);
    assert_eq!(started.cursor(), 1);
    assert!(started.receipt().is_none());
    assert_recovered_grasp_progress(&started, execution_id);

    let stopped = reconnecting_adapter
        .apply_authorized(ProcessRunCommand::RequestCancel {
            request,
            cancellation_id: "01989abc-0000-7000-8000-000000000655",
            reason: "operator_requested",
            after_sequence: started.cursor(),
        })
        .await
        .expect("partial run records cancellation intent first");
    assert_eq!(stopped.phase(), ProcessRunPhase::StopRequested);
    assert!(stopped.receipt().is_none());
    assert_recovered_grasp_progress(&stopped, execution_id);
    let terminal = reconnecting_adapter
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: stopped.cursor(),
        })
        .await
        .expect("reconnect persists and validates the partial terminal");

    assert_cancelled_snapshot(&terminal, 3, false);
    assert!(terminal.progress().is_none());
    let receipt = terminal.receipt().expect("partial terminal has a receipt");
    assert_eq!(
        receipt.observed_effects(),
        ["identity_verified($item)", "held($item)"]
    );
    assert_eq!(receipt.evidence_refs().len(), 3);
    assert!(receipt
        .trace()
        .iter()
        .any(|event| matches!(event, ProcedureRunEvent::Recovery { .. })));
    assert!(!receipt
        .trace()
        .iter()
        .any(|event| matches!(event, ProcedureRunEvent::Postcondition { .. })));
    let report = stored_report(&journal, request.idempotency_key);
    assert_eq!(
        report.get("events"),
        Some(&serde_json::Value::Array(progress_values(&durable_events)))
    );
    assert_terminal_progress_is_frozen(&journal, request.idempotency_key, &durable_events);
    assert_eq!(
        lifecycle_counts(&journal, request.idempotency_key),
        (3, 1, 1)
    );
}

#[tokio::test]
async fn invalid_active_progress_count_or_raw_prefix_fails_closed() {
    let bound = bound();
    for (execution_id, idempotency_key) in [
        (
            "01989abc-0000-7000-8000-000000000659",
            "process-invalid-progress-count",
        ),
        (
            "01989abc-0000-7000-8000-000000000660",
            "process-invalid-progress-prefix",
        ),
    ] {
        let journal = TempJournal::new();
        let execution = execution(execution_id, &bound, ADAPTER_ID, ADAPTER_VERSION);
        let error = durable_adapter(Duration::from_secs(10), &journal)
            .apply_authorized(ProcessRunCommand::Start {
                request: ExecuteAuthorized {
                    idempotency_key,
                    execution: &execution,
                    procedure: &bound,
                },
                after_sequence: 0,
            })
            .await
            .expect_err("invalid untrusted active progress must fail closed");
        assert_eq!(error, ExecutionError::InvalidAdapterTrace);
    }
}

#[tokio::test]
async fn cancellation_waits_for_delayed_start_within_the_adapter_deadline() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000646",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-delayed-start-cancellation-race",
        execution: &execution,
        procedure: &bound,
    };
    let mut starting_adapter = durable_adapter(Duration::from_secs(10), &journal);
    let mut cancelling_adapter = durable_adapter(Duration::from_secs(10), &journal);
    let start = starting_adapter.apply_authorized(ProcessRunCommand::Start {
        request,
        after_sequence: 0,
    });
    let cancel = async {
        wait_for_lifecycle_cursor(&journal, request.idempotency_key, 1).await;
        cancelling_adapter
            .apply_authorized(ProcessRunCommand::RequestCancel {
                request,
                cancellation_id: "01989abc-0000-7000-8000-000000000647",
                reason: "operator_requested",
                after_sequence: 1,
            })
            .await
    };
    let (completed, stop_requested) = tokio::join!(start, cancel);
    let stop_requested = stop_requested.expect("cancellation follows the delayed start");
    assert_eq!(stop_requested.phase(), ProcessRunPhase::StopRequested);
    assert_eq!(stop_requested.cursor(), 2);
    assert_cancelled_snapshot(&completed.expect("safe stop completes"), 3, false);
    let replay = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: 2,
        })
        .await
        .expect("delayed start retains exact terminal history");
    assert_cancelled_snapshot(&replay, 3, true);
    assert_eq!(
        lifecycle_counts(&journal, request.idempotency_key),
        (3, 1, 1)
    );
    assert_eq!(
        lifecycle_kinds(&journal, request.idempotency_key),
        ["STARTED", "STOP_REQUESTED", "SAFE_STOPPED"]
    );
}

#[tokio::test]
async fn cancellation_wins_a_delayed_completion_without_a_second_terminal_path() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000642",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-delayed-completion-race",
        execution: &execution,
        procedure: &bound,
    };
    let mut starting_adapter = durable_adapter(Duration::from_secs(10), &journal);
    let mut cancelling_adapter = durable_adapter(Duration::from_secs(10), &journal);

    let start = starting_adapter.apply_authorized(ProcessRunCommand::Start {
        request,
        after_sequence: 0,
    });
    let cancel = async {
        wait_for_lifecycle_cursor(&journal, request.idempotency_key, 1).await;
        cancelling_adapter
            .apply_authorized(ProcessRunCommand::RequestCancel {
                request,
                cancellation_id: "01989abc-0000-7000-8000-000000000643",
                reason: "operator_requested",
                after_sequence: 1,
            })
            .await
    };
    let (completed, stop_requested) = tokio::join!(start, cancel);

    let stop_requested = stop_requested.expect("cancellation wins before delayed completion");
    assert_eq!(stop_requested.phase(), ProcessRunPhase::StopRequested);
    assert_eq!(stop_requested.cursor(), 2);
    let completed = completed.expect("losing completion advances the cancellation path");
    assert_cancelled_snapshot(&completed, 3, false);

    let replay = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: stop_requested.cursor(),
        })
        .await
        .expect("the raced journal remains reconcilable");
    assert_cancelled_snapshot(&replay, 3, true);
    assert_eq!(
        lifecycle_kinds(&journal, request.idempotency_key),
        ["STARTED", "STOP_REQUESTED", "SAFE_STOPPED"]
    );
    assert_eq!(
        lifecycle_counts(&journal, request.idempotency_key),
        (3, 1, 1)
    );
}

#[tokio::test]
async fn completion_wins_before_late_cancellation_without_creating_a_cancel_path() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000650",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-completion-wins-race",
        execution: &execution,
        procedure: &bound,
    };

    let completed = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Start {
            request,
            after_sequence: 0,
        })
        .await
        .expect("completion wins before cancellation is requested");
    assert_eq!(
        completed.phase(),
        ProcessRunPhase::Terminal(ProcedureRunStatus::Succeeded)
    );
    assert_eq!(completed.cursor(), 2);
    assert!(!completed
        .receipt()
        .expect("completed receipt is retained")
        .runtime_replayed());

    let late_cancel = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::RequestCancel {
            request,
            cancellation_id: "01989abc-0000-7000-8000-000000000651",
            reason: "operator_requested",
            after_sequence: completed.cursor(),
        })
        .await
        .expect("late cancellation replays the completed terminal path");
    assert_eq!(
        late_cancel.phase(),
        ProcessRunPhase::Terminal(ProcedureRunStatus::Succeeded)
    );
    assert_eq!(late_cancel.cursor(), 2);
    assert!(late_cancel.events().is_empty());
    assert!(late_cancel
        .receipt()
        .expect("replayed completed receipt is retained")
        .runtime_replayed());
    assert_eq!(
        lifecycle_kinds(&journal, request.idempotency_key),
        ["STARTED", "COMPLETED"]
    );
    assert_eq!(
        lifecycle_counts(&journal, request.idempotency_key),
        (2, 0, 1)
    );
}

#[tokio::test]
async fn cancellation_winning_a_nonempty_report_preserves_partial_evidence_across_restart() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000650",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-delayed-nonempty-completion-race",
        execution: &execution,
        procedure: &bound,
    };
    let mut starting_adapter = durable_adapter(Duration::from_secs(10), &journal);
    let mut cancelling_adapter = durable_adapter(Duration::from_secs(10), &journal);

    let start = starting_adapter.apply_authorized(ProcessRunCommand::Start {
        request,
        after_sequence: 0,
    });
    let cancel = async {
        wait_for_lifecycle_cursor(&journal, request.idempotency_key, 1).await;
        cancelling_adapter
            .apply_authorized(ProcessRunCommand::RequestCancel {
                request,
                cancellation_id: "01989abc-0000-7000-8000-000000000651",
                reason: "operator_requested",
                after_sequence: 1,
            })
            .await
    };
    let (completion, stop_requested) = tokio::join!(start, cancel);

    let stop_requested = stop_requested.expect("cancellation wins before the delayed completion");
    assert_eq!(stop_requested.phase(), ProcessRunPhase::StopRequested);
    let completion = completion.expect("the raced report terminates through verified safe stop");
    assert_cancelled_snapshot(&completion, 3, false);
    let receipt = completion
        .receipt()
        .expect("the cancelled terminal retains its partial receipt");
    assert_eq!(
        receipt.observed_effects(),
        ["identity_verified($item)", "held($item)"]
    );
    let cancellation_id = "01989abc-0000-7000-8000-000000000651";
    let evidence_prefix = format!("fixture://{}/robot_b", execution.execution_id().as_str());
    assert_eq!(
        receipt.evidence_refs(),
        [
            format!("{evidence_prefix}/inspect_item/1"),
            format!("{evidence_prefix}/grasp/2"),
            format!("{evidence_prefix}/safe-stop/{cancellation_id}"),
        ]
    );
    assert_eq!(receipt.trace().len(), 6);
    assert!(matches!(
        receipt.trace().last(),
        Some(ProcedureRunEvent::SafeStop {
            sequence: 6,
            cancellation_id: observed_id,
            ..
        }) if observed_id == cancellation_id
    ));
    assert!(!receipt
        .trace()
        .iter()
        .any(|event| matches!(event, ProcedureRunEvent::Postcondition { .. })));
    assert_eq!(
        receipt.conclusion().effect_verdict_at_termination(),
        ProcedureEffectVerdict::Unknown,
        "safe stop without positive or negative postcondition proof stays unknown",
    );

    assert_report_events_match_progress(&journal, request.idempotency_key, 4);

    let replay = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: stop_requested.cursor(),
        })
        .await
        .expect("a fresh fixture process replays the durable partial terminal");
    assert_cancelled_snapshot(&replay, 3, true);
    let replayed_receipt = replay
        .receipt()
        .expect("restart replay retains its receipt");
    assert_eq!(replayed_receipt.trace(), receipt.trace());
    assert_eq!(
        replayed_receipt.observed_effects(),
        receipt.observed_effects()
    );
    assert_eq!(replayed_receipt.evidence_refs(), receipt.evidence_refs());
    assert_eq!(
        lifecycle_kinds(&journal, request.idempotency_key),
        ["STARTED", "STOP_REQUESTED", "SAFE_STOPPED"]
    );
    assert_eq!(
        lifecycle_counts(&journal, request.idempotency_key),
        (3, 1, 1)
    );
}

#[tokio::test]
async fn safe_stopped_mixed_observation_prefix_is_cancelled_with_unknown_effect_quality() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000656",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-delayed-mixed-prefix-cancellation",
        execution: &execution,
        procedure: &bound,
    };
    let mut starting_adapter = durable_adapter(Duration::from_secs(10), &journal);
    let mut cancelling_adapter = durable_adapter(Duration::from_secs(10), &journal);

    let start = starting_adapter.apply_authorized(ProcessRunCommand::Start {
        request,
        after_sequence: 0,
    });
    let cancel = async {
        wait_for_lifecycle_cursor(&journal, request.idempotency_key, 1).await;
        cancelling_adapter
            .apply_authorized(ProcessRunCommand::RequestCancel {
                request,
                cancellation_id: "01989abc-0000-7000-8000-000000000657",
                reason: "operator_requested",
                after_sequence: 1,
            })
            .await
    };
    let (completion, stop_requested) = tokio::join!(start, cancel);

    let stop_requested = stop_requested.expect("cancellation wins before the mixed prefix");
    assert_eq!(stop_requested.phase(), ProcessRunPhase::StopRequested);
    let completion = completion.expect("safe stop and effect uncertainty are independent facts");
    assert_cancelled_snapshot(&completion, 3, false);
    let receipt = completion
        .receipt()
        .expect("the uncertain safe-stopped terminal retains its receipt");
    let cancellation_id = "01989abc-0000-7000-8000-000000000657";
    let safe_stop_evidence_ref = format!(
        "fixture://{}/robot_b/safe-stop/{cancellation_id}",
        execution.execution_id().as_str()
    );
    assert_eq!(
        receipt.conclusion().termination(),
        &ProcedureRunTermination::SafeStopped {
            cancellation_id: cancellation_id.to_owned(),
            evidence_ref: safe_stop_evidence_ref.clone(),
        }
    );
    assert_eq!(
        receipt.conclusion().effect_verdict_at_termination(),
        ProcedureEffectVerdict::Unknown
    );
    let encoded = serde_json::to_value(receipt).expect("runtime receipt serializes");
    assert_eq!(encoded["status"], "CANCELLED");
    assert_eq!(encoded["conclusion"]["termination"]["kind"], "SAFE_STOPPED");
    assert_eq!(
        encoded["conclusion"]["effect_verdict_at_termination"],
        "UNKNOWN"
    );
    assert_eq!(receipt.observed_effects(), ["identity_verified($item)"]);
    assert_eq!(
        receipt.evidence_refs(),
        [
            format!(
                "fixture://{}/robot_b/inspect_item/1",
                execution.execution_id().as_str()
            ),
            safe_stop_evidence_ref,
        ]
    );

    let replay = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: stop_requested.cursor(),
        })
        .await
        .expect("restart replays the same uncertain safe-stopped terminal");
    assert_cancelled_snapshot(&replay, 3, true);
    let replayed_receipt = replay.receipt().expect("replay retains its receipt");
    assert_eq!(replayed_receipt.conclusion(), receipt.conclusion());
    assert_eq!(replayed_receipt.trace(), receipt.trace());
    assert_eq!(
        replayed_receipt.observed_effects(),
        receipt.observed_effects()
    );
    assert_eq!(replayed_receipt.evidence_refs(), receipt.evidence_refs());
    assert_eq!(
        lifecycle_kinds(&journal, request.idempotency_key),
        ["STARTED", "STOP_REQUESTED", "SAFE_STOPPED"]
    );
    assert_eq!(
        lifecycle_counts(&journal, request.idempotency_key),
        (3, 1, 1)
    );
    assert_mixed_observation_prefix_is_durable(&journal, request.idempotency_key);
}

#[tokio::test]
async fn reconnect_rejects_malicious_stop_request_history_hidden_before_cursor() {
    let bound = bound();
    for (execution_id, cancellation_id, reason, requested_at) in [
        (
            "01989abc-0000-7000-8000-000000000644",
            "01989abc-0000-7000-8000-000000000645",
            "x".repeat(4_097),
            None,
        ),
        (
            "01989abc-0000-7000-8000-000000000646",
            "01989abc-0000-7000-8000-000000000647",
            "operator_requested".to_owned(),
            Some(0_i64),
        ),
    ] {
        let journal = TempJournal::new();
        let execution = execution(execution_id, &bound, ADAPTER_ID, ADAPTER_VERSION);
        let request = ExecuteAuthorized {
            idempotency_key: "process-await-safe-stop",
            execution: &execution,
            procedure: &bound,
        };
        let started = durable_adapter(Duration::from_secs(10), &journal)
            .apply_authorized(ProcessRunCommand::Start {
                request,
                after_sequence: 0,
            })
            .await
            .expect("fixture records a running lifecycle");
        let connection = Connection::open(journal.path()).expect("journal opens");
        let started_at = connection
            .query_row(
                "SELECT occurred_at_unix_millis FROM process_run_lifecycle_events
                 WHERE idempotency_key = ?1 AND sequence = 1",
                [request.idempotency_key],
                |row| row.get::<_, i64>(0),
            )
            .expect("started event is readable");
        let requested_at = requested_at.unwrap_or(started_at);
        connection
            .execute(
                "INSERT INTO process_run_cancellations (
                     idempotency_key, cancellation_id, reason, requested_at_unix_millis
                 ) VALUES (?1, ?2, ?3, ?4)",
                params![
                    request.idempotency_key,
                    cancellation_id,
                    reason,
                    requested_at
                ],
            )
            .expect("malicious fixture cancellation is seeded");
        connection
            .execute(
                "INSERT INTO process_run_lifecycle_events (
                     idempotency_key, sequence, kind, occurred_at_unix_millis,
                     cancellation_id, reason, evidence_ref
                 ) VALUES (?1, 2, 'STOP_REQUESTED', ?2, ?3, ?4, NULL)",
                params![
                    request.idempotency_key,
                    requested_at,
                    cancellation_id,
                    reason
                ],
            )
            .expect("malicious hidden lifecycle prefix is seeded");
        drop(connection);

        let error = durable_adapter(Duration::from_secs(10), &journal)
            .apply_authorized(ProcessRunCommand::Observe {
                request,
                after_sequence: started.cursor() + 1,
            })
            .await
            .expect_err("a malicious prefix hidden by the cursor must fail closed");
        assert_eq!(error, ExecutionError::InvalidAdapterTrace);
    }
}

#[tokio::test]
async fn reconnect_rejects_a_suffix_that_drifts_from_durable_lifecycle_history() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000648",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-drifted-safe-stop-suffix",
        execution: &execution,
        procedure: &bound,
    };
    let started = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Start {
            request,
            after_sequence: 0,
        })
        .await
        .expect("fixture records the running prefix");
    let stop_requested = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::RequestCancel {
            request,
            cancellation_id: "01989abc-0000-7000-8000-000000000649",
            reason: "operator_requested",
            after_sequence: started.cursor(),
        })
        .await
        .expect("fixture records cancellation intent");

    let error = durable_adapter(Duration::from_secs(10), &journal)
        .apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: stop_requested.cursor(),
        })
        .await
        .expect_err("a forged suffix timestamp must not become a terminal receipt");
    assert_eq!(error, ExecutionError::InvalidAdapterTrace);
}

#[tokio::test]
async fn start_without_a_robot_local_journal_never_returns_a_terminal_receipt() {
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000642",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let request = ExecuteAuthorized {
        idempotency_key: "process-start-without-journal",
        execution: &execution,
        procedure: &bound,
    };

    let error = adapter(Duration::from_secs(10))
        .apply_authorized(ProcessRunCommand::Start {
            request,
            after_sequence: 0,
        })
        .await
        .expect_err("a v4 start without durable progress storage must fail closed");

    assert_eq!(error, ExecutionError::AdapterExited);
}

#[tokio::test]
async fn external_process_observations_become_an_engram_owned_receipt() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000621",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let mut adapter = durable_adapter(Duration::from_secs(10), &journal);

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
        receipt.conclusion().termination(),
        &ProcedureRunTermination::Completed
    );
    assert_eq!(
        receipt.conclusion().effect_verdict_at_termination(),
        ProcedureEffectVerdict::Achieved
    );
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
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000627",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let receipt = durable_adapter(Duration::from_secs(10), &journal)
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
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000628",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let receipt = durable_adapter(Duration::from_secs(10), &journal)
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
async fn conflicting_well_formed_evidence_is_outcome_unknown_not_an_invalid_trace() {
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000658",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let receipt = durable_adapter(Duration::from_secs(10), &journal)
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "process-conflicting-observation",
            execution: &execution,
            procedure: &bound,
        })
        .await
        .expect("well-formed conflicting evidence still yields a conservative receipt");

    assert_eq!(receipt.status(), ProcedureRunStatus::OutcomeUnknown);
    assert_eq!(
        receipt.conclusion().termination(),
        &ProcedureRunTermination::Completed
    );
    assert_eq!(
        receipt.conclusion().effect_verdict_at_termination(),
        ProcedureEffectVerdict::Unknown
    );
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
        let journal = TempJournal::new();
        let error = durable_adapter(Duration::from_secs(10), &journal)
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
    let journal = TempJournal::new();
    let bound = bound();
    let execution = execution(
        "01989abc-0000-7000-8000-000000000624",
        &bound,
        ADAPTER_ID,
        ADAPTER_VERSION,
    );
    let error = durable_adapter(Duration::from_millis(25), &journal)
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
    let journal = TempJournal::new();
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
    let mut adapter = durable_adapter(Duration::from_secs(10), &journal);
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

    assert!(!first.runtime_replayed());
    assert!(replay.runtime_replayed());
    assert_eq!(replay.status(), first.status());
    assert_eq!(replay.trace(), first.trace());
    assert_eq!(replay.evidence_refs(), first.evidence_refs());
    assert_eq!(
        replay.runtime_started_at_unix_millis(),
        first.runtime_started_at_unix_millis()
    );
    assert_eq!(
        replay.runtime_ended_at_unix_millis(),
        first.runtime_ended_at_unix_millis()
    );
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
