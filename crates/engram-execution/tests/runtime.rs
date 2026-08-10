use std::collections::{BTreeMap, BTreeSet};

use engram_decision::{
    commit, evaluate, ActionProposal, AuthorityState, CommitRequest, DecisionRequest, EffectRisk,
    ExecutionTargetReceipt, Id, MemoryInput, MemoryStatus, PlannerPreference, PolicyInput,
    PolicyVerdict, RepairAvailability, SafetyVerdict, UnixMillis, VersionStamp,
};
use engram_execution::{
    ExecuteAuthorized, ExecutionError, ProcedureRunEvent, ProcedureRunStatus, SimRobot,
};
use engram_skill::{
    bind, BoundProcedure, Checkpoint, Constraint, EmbodimentRequirements, ExecutionTarget,
    Procedure, RobotManifest, SafetyClass, SemanticPredicate, SkillContract, SkillSlot,
};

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

fn robot_a() -> RobotManifest {
    RobotManifest {
        robot_id: "robot_a".to_owned(),
        version: "manifest-a3".to_owned(),
        mobility: true,
        manipulation: true,
        maximum_payload_grams: 2_000,
        sensors: set(&["rgb"]),
        skills: vec![
            skill("parallel_jaw_grasp", "held($item)", ""),
            skill("differential_drive_nav", "robot_at($destination)", ""),
            skill("parallel_jaw_place", "located_in($item,$destination)", ""),
            skill("rgb_inspect", "identity_verified($item)", "rgb"),
        ],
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

fn execution(execution_id: &str, procedure: &BoundProcedure) -> engram_decision::ExecutionReceipt {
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
                    engram_execution::ADAPTER_ID,
                    engram_execution::ADAPTER_VERSION,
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

#[test]
fn one_semantic_procedure_executes_through_two_robot_local_bindings() {
    let procedure = procedure();
    let bound_a =
        bind(&procedure, &robot_a(), ExecutionTarget::BehaviorTreeCpp).expect("Robot A binds");
    let bound_b =
        bind(&procedure, &robot_b(), ExecutionTarget::BehaviorTreeCpp).expect("Robot B binds");
    let execution_a = execution("01989abc-0000-7000-8000-000000000601", &bound_a);
    let execution_b = execution("01989abc-0000-7000-8000-000000000602", &bound_b);
    let mut simulator_a = SimRobot::new("robot_a", "manifest-a3").expect("valid adapter");
    let mut simulator_b = SimRobot::new("robot_b", "manifest-b9").expect("valid adapter");

    let receipt_a = simulator_a
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "run-a-001",
            execution: &execution_a,
            procedure: &bound_a,
        })
        .expect("Robot A executes");
    let receipt_b = simulator_b
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "run-b-001",
            execution: &execution_b,
            procedure: &bound_b,
        })
        .expect("Robot B executes");

    assert_eq!(receipt_a.status(), ProcedureRunStatus::Succeeded);
    assert_eq!(receipt_b.status(), ProcedureRunStatus::Succeeded);
    assert_eq!(receipt_a.procedure_id(), "put_away_personal_item");
    assert_eq!(receipt_a.procedure_version(), "7");
    assert_eq!(
        receipt_a.source_procedure_hash(),
        receipt_b.source_procedure_hash()
    );
    assert_ne!(
        receipt_a.target_binding_hash(),
        receipt_b.target_binding_hash()
    );
    assert_eq!(receipt_a.adapter_id(), "engram-sim/in-process");
    assert_eq!(receipt_a.adapter_version(), "v0");
    assert!(!receipt_a.runtime_replayed());
    assert_eq!(receipt_a.runtime_started_at_unix_millis(), None);
    assert_eq!(receipt_a.runtime_ended_at_unix_millis(), None);
    assert_eq!(receipt_a.robot_id(), "robot_a");
    assert_eq!(receipt_b.robot_id(), "robot_b");
    assert_eq!(receipt_a.observed_effects(), receipt_b.observed_effects());
    assert!(matches!(
        receipt_a.trace().last(),
        Some(ProcedureRunEvent::Postcondition { passed: true, .. })
    ));
    assert_eq!(
        receipt_a
            .trace()
            .iter()
            .filter_map(|event| match event {
                ProcedureRunEvent::Checkpoint {
                    after_slot,
                    expected_effect,
                    passed,
                    ..
                } => Some((after_slot.as_str(), expected_effect.as_str(), *passed)),
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![
            ("grasp", "held($item)", true),
            ("place", "located_in($item,$destination)", true),
        ]
    );

    let encoded = serde_json::to_value(&receipt_b).expect("receipt serializes");
    assert_eq!(
        encoded["decision_execution_id"],
        execution_b.execution_id().as_str()
    );
    assert_eq!(encoded["adapter_id"], "engram-sim/in-process");
    assert_eq!(encoded["runtime_replayed"], false);
    assert!(encoded["runtime_started_at_unix_millis"].is_null());
    assert!(encoded["runtime_ended_at_unix_millis"].is_null());
    assert_eq!(encoded["status"], "SUCCEEDED");
    assert_eq!(
        encoded["trace"][0]["skill_id"],
        serde_json::Value::String("depth_inspect".to_owned())
    );
}

#[test]
fn local_skill_observation_mismatch_fails_instead_of_echoing_required_effect() {
    let declared_effect = "declared_location($item,$destination)";
    let mut mismatched_procedure = procedure();
    mismatched_procedure.goal =
        SemanticPredicate::new("declared_location", &["$item", "$destination"]);
    mismatched_procedure
        .skill_slots
        .iter_mut()
        .find(|slot| slot.slot == "place")
        .expect("fixture has place slot")
        .required_effect = declared_effect.to_owned();
    mismatched_procedure
        .checkpoints
        .iter_mut()
        .find(|checkpoint| checkpoint.after_slot == "place")
        .expect("fixture has place checkpoint")
        .verify = declared_effect.to_owned();

    let mut mismatched_manifest = robot_a();
    mismatched_manifest
        .skills
        .iter_mut()
        .find(|skill| skill.skill_id == "parallel_jaw_place")
        .expect("fixture has place skill")
        .effects = set(&[declared_effect]);
    let bound = bind(
        &mismatched_procedure,
        &mismatched_manifest,
        ExecutionTarget::BehaviorTreeCpp,
    )
    .expect("declared manifest binds");
    let execution = execution("01989abc-0000-7000-8000-000000000603", &bound);
    let mut simulator = SimRobot::new("robot_a", "manifest-a3").expect("valid adapter");

    let receipt = simulator
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "mismatched-local-observation",
            execution: &execution,
            procedure: &bound,
        })
        .expect("physical execution yields a receipt");

    assert_eq!(receipt.status(), ProcedureRunStatus::Failed);
    assert!(receipt
        .observed_effects()
        .iter()
        .any(|effect| effect == "located_in($item,$destination)"));
    assert!(!receipt
        .observed_effects()
        .iter()
        .any(|effect| effect == declared_effect));
    assert!(matches!(
        receipt.trace().last(),
        Some(ProcedureRunEvent::Postcondition { passed: false, .. })
    ));
}

#[test]
fn non_goal_observation_mismatch_halts_before_later_mutation() {
    let declared_effect = "declared_identity($item)";
    let mut mismatched_procedure = procedure();
    mismatched_procedure
        .skill_slots
        .iter_mut()
        .find(|slot| slot.slot == "inspect_item")
        .expect("fixture has inspect slot")
        .required_effect = declared_effect.to_owned();
    let mut mismatched_manifest = robot_a();
    mismatched_manifest
        .skills
        .iter_mut()
        .find(|skill| skill.skill_id == "rgb_inspect")
        .expect("fixture has inspect skill")
        .effects = set(&[declared_effect]);
    let bound = bind(
        &mismatched_procedure,
        &mismatched_manifest,
        ExecutionTarget::BehaviorTreeCpp,
    )
    .expect("declared manifest binds");
    let execution = execution("01989abc-0000-7000-8000-000000000604", &bound);
    let mut simulator = SimRobot::new("robot_a", "manifest-a3").expect("valid adapter");

    let receipt = simulator
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "mismatched-non-goal-observation",
            execution: &execution,
            procedure: &bound,
        })
        .expect("physical execution yields a receipt");

    assert_eq!(receipt.status(), ProcedureRunStatus::Failed);
    assert_eq!(receipt.observed_effects(), ["identity_verified($item)"]);
    assert_eq!(simulator.world_effects(), receipt.observed_effects());
    assert!(matches!(
        receipt.trace().first(),
        Some(ProcedureRunEvent::Step {
            slot,
            succeeded: false,
            failure_code: Some(code),
            ..
        }) if slot == "inspect_item" && code == "expected_effect_not_observed"
    ));
}

#[test]
fn idempotency_key_replays_identical_input_and_rejects_different_input() {
    let bound =
        bind(&procedure(), &robot_a(), ExecutionTarget::BehaviorTreeCpp).expect("Robot A binds");
    let first_execution = execution("01989abc-0000-7000-8000-000000000611", &bound);
    let different_execution = execution("01989abc-0000-7000-8000-000000000612", &bound);
    let mut simulator = SimRobot::new("robot_a", "manifest-a3").expect("valid adapter");

    let first = simulator
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "stable-run-key",
            execution: &first_execution,
            procedure: &bound,
        })
        .expect("first execution succeeds");
    let world_after_first = simulator.world_effects().to_vec();
    let replay = simulator
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "stable-run-key",
            execution: &first_execution,
            procedure: &bound,
        })
        .expect("identical replay succeeds");

    assert_eq!(replay, first);
    assert_eq!(simulator.world_effects(), world_after_first);
    assert_eq!(
        simulator
            .execute_authorized(ExecuteAuthorized {
                idempotency_key: "stable-run-key",
                execution: &different_execution,
                procedure: &bound,
            })
            .expect_err("different input must fail"),
        ExecutionError::IdempotencyConflict {
            idempotency_key: "stable-run-key".to_owned(),
        }
    );
    assert_eq!(simulator.world_effects(), world_after_first);
}

#[test]
fn configured_grasp_failure_runs_declared_recovery_once_then_succeeds() {
    let bound =
        bind(&procedure(), &robot_b(), ExecutionTarget::BehaviorTreeCpp).expect("Robot B binds");
    let execution = execution("01989abc-0000-7000-8000-000000000621", &bound);
    let mut simulator = SimRobot::new("robot_b", "manifest-b9")
        .expect("valid adapter")
        .with_fail_once("grasp", "grasp_failed")
        .expect("valid failure plan");

    let receipt = simulator
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "recover-grasp-once",
            execution: &execution,
            procedure: &bound,
        })
        .expect("declared recovery succeeds");

    assert_eq!(receipt.status(), ProcedureRunStatus::Succeeded);
    let grasp_steps = receipt
        .trace()
        .iter()
        .filter_map(|event| match event {
            ProcedureRunEvent::Step {
                slot,
                attempt,
                succeeded,
                failure_code,
                ..
            } if slot == "grasp" => Some((*attempt, *succeeded, failure_code.as_deref())),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        grasp_steps,
        vec![(1, false, Some("grasp_failed")), (2, true, None)]
    );
    let recoveries = receipt
        .trace()
        .iter()
        .filter_map(|event| match event {
            ProcedureRunEvent::Recovery {
                failure_code,
                actions,
                ..
            } => Some((failure_code.clone(), actions.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        recoveries,
        vec![(
            "grasp_failed".to_owned(),
            vec!["reobserve".to_owned(), "alternative_grasp".to_owned()],
        )]
    );
    assert_eq!(
        receipt
            .trace()
            .iter()
            .filter(|event| matches!(event, ProcedureRunEvent::Recovery { .. }))
            .count(),
        1
    );
}

#[test]
fn authority_recovery_asks_and_abstains_without_retry_or_later_mutation() {
    let mut terminal_procedure = procedure();
    terminal_procedure.failure_recovery.insert(
        "authority_missing".to_owned(),
        vec!["ask_authorized_person".to_owned(), "abstain".to_owned()],
    );
    let bound = bind(
        &terminal_procedure,
        &robot_a(),
        ExecutionTarget::BehaviorTreeCpp,
    )
    .expect("Robot A binds");
    let execution = execution("01989abc-0000-7000-8000-000000000622", &bound);
    let mut simulator = SimRobot::new("robot_a", "manifest-a3")
        .expect("valid adapter")
        .with_fail_once("navigate", "authority_missing")
        .expect("valid failure plan");

    let receipt = simulator
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "authority-missing-stops",
            execution: &execution,
            procedure: &bound,
        })
        .expect("terminal recovery yields a receipt");

    assert_eq!(receipt.status(), ProcedureRunStatus::Failed);
    assert_eq!(
        receipt.observed_effects(),
        ["identity_verified($item)", "held($item)"]
    );
    assert_eq!(simulator.world_effects(), receipt.observed_effects());
    assert_eq!(
        receipt
            .trace()
            .iter()
            .filter_map(|event| match event {
                ProcedureRunEvent::Step {
                    slot,
                    attempt,
                    succeeded,
                    failure_code,
                    ..
                } if slot == "navigate" => {
                    Some((*attempt, *succeeded, failure_code.as_deref()))
                }
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![(1, false, Some("authority_missing"))]
    );
    assert!(receipt.trace().iter().any(|event| matches!(
        event,
        ProcedureRunEvent::Recovery {
            failure_code,
            actions,
            ..
        } if failure_code == "authority_missing"
            && actions == &["ask_authorized_person", "abstain"]
    )));
    assert!(!receipt.trace().iter().any(|event| matches!(
        event,
        ProcedureRunEvent::Step { slot, .. } if slot == "place"
    )));
}

#[test]
fn stale_world_effect_cannot_replace_this_runs_verified_postcondition() {
    let mut seed_procedure = procedure();
    seed_procedure
        .skill_slots
        .iter_mut()
        .find(|slot| slot.slot == "place")
        .expect("fixture has place slot")
        .slot = "seed_place".to_owned();
    seed_procedure
        .checkpoints
        .iter_mut()
        .find(|checkpoint| checkpoint.after_slot == "place")
        .expect("fixture has place checkpoint")
        .after_slot = "seed_place".to_owned();
    let seed_bound = bind(
        &seed_procedure,
        &robot_a(),
        ExecutionTarget::BehaviorTreeCpp,
    )
    .expect("seed procedure binds");
    let failing_bound = bind(&procedure(), &robot_a(), ExecutionTarget::BehaviorTreeCpp)
        .expect("failing procedure binds");
    let seed_execution = execution("01989abc-0000-7000-8000-000000000631", &seed_bound);
    let failing_execution = execution("01989abc-0000-7000-8000-000000000632", &failing_bound);
    let mut simulator = SimRobot::new("robot_a", "manifest-a3")
        .expect("valid adapter")
        .with_fail_once("place", "place_failed")
        .expect("valid failure plan");

    assert_eq!(
        simulator
            .execute_authorized(ExecuteAuthorized {
                idempotency_key: "seed-world",
                execution: &seed_execution,
                procedure: &seed_bound,
            })
            .expect("seed run succeeds")
            .status(),
        ProcedureRunStatus::Succeeded
    );
    let failed = simulator
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "missing-current-postcondition",
            execution: &failing_execution,
            procedure: &failing_bound,
        })
        .expect("physical failure is a run receipt, not an adapter error");

    assert_eq!(failed.status(), ProcedureRunStatus::Failed);
    assert!(matches!(
        failed.trace().last(),
        Some(ProcedureRunEvent::Postcondition { passed: false, .. })
    ));
    assert!(!failed
        .observed_effects()
        .iter()
        .any(|effect| effect == "located_in($item,$destination)"));
}

#[test]
fn robot_manifest_mismatch_is_rejected_before_dispatch_or_world_mutation() {
    let bound =
        bind(&procedure(), &robot_b(), ExecutionTarget::BehaviorTreeCpp).expect("Robot B binds");
    let execution = execution("01989abc-0000-7000-8000-000000000641", &bound);
    let mut simulator = SimRobot::new("robot_a", "manifest-a3").expect("valid adapter");
    let world_before = simulator.world_effects().to_vec();

    assert_eq!(
        simulator
            .execute_authorized(ExecuteAuthorized {
                idempotency_key: "wrong-manifest",
                execution: &execution,
                procedure: &bound,
            })
            .expect_err("Robot B binding cannot dispatch through Robot A adapter"),
        ExecutionError::RobotBindingMismatch {
            adapter_robot_id: "robot_a".to_owned(),
            adapter_manifest_version: "manifest-a3".to_owned(),
            bound_robot_id: "robot_b".to_owned(),
            bound_manifest_version: "manifest-b9".to_owned(),
        }
    );
    assert_eq!(simulator.world_effects(), world_before);
}

#[test]
fn decision_target_mismatch_is_rejected_before_dispatch_or_world_mutation() {
    let bound_a =
        bind(&procedure(), &robot_a(), ExecutionTarget::BehaviorTreeCpp).expect("Robot A binds");
    let bound_b =
        bind(&procedure(), &robot_b(), ExecutionTarget::BehaviorTreeCpp).expect("Robot B binds");
    let robot_a_execution = execution("01989abc-0000-7000-8000-000000000642", &bound_a);
    let mut simulator_b = SimRobot::new("robot_b", "manifest-b9").expect("valid adapter");

    assert_eq!(
        simulator_b
            .execute_authorized(ExecuteAuthorized {
                idempotency_key: "wrong-authorized-target",
                execution: &robot_a_execution,
                procedure: &bound_b,
            })
            .expect_err("Robot A Decision cannot dispatch a Robot B binding"),
        ExecutionError::ExecutionTargetMismatch
    );
    assert!(simulator_b.world_effects().is_empty());
}

#[test]
fn failed_checkpoint_prevents_success_even_when_final_postcondition_passes() {
    let mut early_goal_checkpoint = procedure();
    early_goal_checkpoint
        .checkpoints
        .iter_mut()
        .find(|checkpoint| checkpoint.after_slot == "grasp")
        .expect("fixture has grasp checkpoint")
        .verify = "located_in($item,$destination)".to_owned();
    let bound = bind(
        &early_goal_checkpoint,
        &robot_a(),
        ExecutionTarget::BehaviorTreeCpp,
    )
    .expect("procedure binds");
    let execution = execution("01989abc-0000-7000-8000-000000000651", &bound);
    let mut simulator = SimRobot::new("robot_a", "manifest-a3").expect("valid adapter");

    let receipt = simulator
        .execute_authorized(ExecuteAuthorized {
            idempotency_key: "failed-early-checkpoint",
            execution: &execution,
            procedure: &bound,
        })
        .expect("physical execution yields a receipt");

    assert_eq!(receipt.status(), ProcedureRunStatus::Failed);
    assert!(receipt.trace().iter().any(|event| matches!(
        event,
        ProcedureRunEvent::Checkpoint {
            after_slot,
            expected_effect,
            passed: false,
            ..
        } if after_slot == "grasp" && expected_effect == "located_in($item,$destination)"
    )));
    assert!(matches!(
        receipt.trace().last(),
        Some(ProcedureRunEvent::Postcondition { passed: true, .. })
    ));
}
