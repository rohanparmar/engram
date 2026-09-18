//! Captured semantic-replay benchmark. Source admission remains in `PostgreSQL`;
//! this fixture does not claim a fresh signed/native/DB acceptance run.
use super::*;
use engram_core::proto::EventEnvelope;
use std::time::Instant;

#[derive(Clone)]
enum History {
    Mission(Box<demo::MissionHistoryEvent>),
    Plan(Box<demo::MissionPlanHistoryEvent>),
    Execution(Box<demo::MissionExecutionEvent>, uuid::Uuid),
}

fn captured_with_originals() -> (Vec<Vec<u8>>, Vec<History>) {
    let directory =
        std::env::var("ENGRAM_SWARM_REPLAY_EVENTS").expect("captured public Event path");
    let mut events = Vec::new();
    let mut originals = Vec::new();
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "pb") {
            continue;
        }
        let bytes = std::fs::read(path).unwrap();
        let envelope = EventEnvelope::decode(bytes.as_slice()).unwrap();
        originals.push(bytes);
        let value = envelope.payload.unwrap().value;
        let (sequence, history) = match envelope.event_type.as_str() {
            wire::EVENT_TYPE => {
                let event = demo::MissionHistoryEvent::decode(value.as_slice()).unwrap();
                (event.mission_sequence, History::Mission(Box::new(event)))
            }
            super::super::plan_wire::EVENT_TYPE => {
                let event = demo::MissionPlanHistoryEvent::decode(value.as_slice()).unwrap();
                (event.mission_sequence, History::Plan(Box::new(event)))
            }
            EVENT_TYPE => {
                let event = demo::MissionExecutionEvent::decode(value.as_slice()).unwrap();
                (
                    event.mission_sequence,
                    History::Execution(Box::new(event), wire::id(&envelope.event_id).unwrap()),
                )
            }
            _ => continue,
        };
        events.push((sequence, history));
    }
    events.sort_by_key(|(sequence, _)| *sequence);
    (
        originals,
        events.into_iter().map(|(_, event)| event).collect(),
    )
}

fn captured() -> Vec<History> {
    let (originals, history) = captured_with_originals();
    assert_eq!(originals.len(), 1042);
    assert_eq!(history.len(), 116);
    history
}

fn replay_capture(events: &[History]) -> Result<MissionSnapshot, MissionError> {
    let mut state = None;
    let mut execution = ExecutionReplay::default();
    let mut plans = super::super::plans::PlanReplay::default();
    for event in events {
        match event {
            History::Mission(event) => wire::replay_event(&mut state, event)?,
            History::Plan(event) => plans.replay(&mut state, event)?,
            History::Execution(event, id) => replay(&mut state, &mut execution, event, *id)?,
        }
    }
    assert_eq!(execution.profile.as_ref().unwrap().skills.len(), 743);
    Ok(state.unwrap())
}

#[test]
#[ignore = "explicit original 1042-Event public capture; benchmark is not source admission"]
fn captured_full_profile_replay_and_changed_context() {
    let events = captured();
    let expected = replay_capture(&events).unwrap();
    assert_ne!(
        expected.tasks["rack-01.base"].status,
        engram_mission::TaskStatus::Verified
    );
    let mut times = Vec::new();
    for _ in 0..9 {
        let started = Instant::now();
        let state = replay_capture(std::hint::black_box(&events)).unwrap();
        times.push(started.elapsed().as_micros());
        assert_eq!(state, expected);
    }
    times.sort_unstable();
    eprintln!("captured_semantic_replay public_events=1042 history_events=116 bindings=743 requests=22 repetitions=9 min_us={} median_us={} max_us={}", times[0], times[4], times[8]);
    for change in 0..5 {
        let mut changed = events.clone();
        for event in &mut changed {
            let History::Execution(event, _) = event else {
                continue;
            };
            match event.operation.as_mut().unwrap() {
                // This field does not affect replay's historical effect shape;
                // only the exact profile digest binds this changed qualifier.
                Operation::Configured(profile) if change == 0 => {
                    profile.verification.as_mut().unwrap().position_tolerance_m *= 0.5;
                }
                Operation::Requested(request) if change == 1 => {
                    request.input.as_mut().unwrap().task_revision += 1;
                }
                Operation::Requested(request) if change == 2 => {
                    request.input.as_mut().unwrap().execution_profile_sha256[0] ^= 1;
                }
                Operation::Requested(request) if change == 3 => {
                    request
                        .input
                        .as_mut()
                        .unwrap()
                        .policy_evaluation
                        .as_mut()
                        .unwrap()
                        .result = engram_core::proto::EvaluationResult::Deny as i32;
                }
                Operation::Configured(profile) if change == 4 => profile.scene_sha256[0] ^= 1,
                _ => continue,
            }
            break;
        }
        assert_eq!(
            replay_capture(&changed),
            Err(MissionError::InvalidStoredState),
            "change {change}"
        );
        assert_eq!(replay_capture(&events).unwrap(), expected);
    }
}

#[test]
#[ignore = "explicit original public capture; schema validation and replay exclude signature/current-source/DB admission"]
fn captured_all_event_schema_validation_and_replay() {
    use engram_core::event::{action_outcome_schema_registration, SchemaAdmission};
    let mut registry = vec![
        wire::mission_schema_registration(),
        action_outcome_schema_registration(),
        super::super::plan_schema_registration(),
        super::super::ancillary_plan_schema_registration(),
    ];
    registry.extend(execution_schema_registrations());
    registry.extend(lift_execution_schema_registrations());
    registry.extend(manipulation_execution_schema_registrations());
    registry.extend(mixed_execution_schema_registrations());
    registry.extend(construction_execution_schema_registrations());
    registry.extend(service_execution_schema_registrations());
    registry.extend(super::super::inspection_execution_schema_registrations());
    let admission = SchemaAdmission::new(&registry).unwrap();
    let (originals, history) = captured_with_originals();
    assert!(!originals.is_empty());
    let expected = replay_capture(&history).unwrap();
    let mut times = Vec::new();
    for _ in 0..9 {
        let started = Instant::now();
        for bytes in &originals {
            admission.decode(std::hint::black_box(bytes)).unwrap();
        }
        assert_eq!(replay_capture(&history).unwrap(), expected);
        times.push(started.elapsed().as_micros());
    }
    times.sort_unstable();
    eprintln!("captured_all_schema_and_semantic_replay public_events={} history_events={} repetitions=9 min_us={} median_us={} max_us={}", originals.len(), history.len(), times[0], times[4], times[8]);
    for change in 0..4 {
        let mut altered = history.clone();
        for event in &mut altered {
            let History::Execution(event, _) = event else {
                continue;
            };
            let Some(Operation::Requested(request)) = event.operation.as_mut() else {
                continue;
            };
            let receipt = request
                .input
                .as_mut()
                .unwrap()
                .policy_evaluation
                .as_mut()
                .unwrap();
            match change {
                0 => receipt.request_sha256[0] ^= 1,
                1 => {
                    let mut value: serde_json::Value =
                        serde_json::from_slice(&receipt.request_json).unwrap();
                    value["context"]["task_revision"] = serde_json::json!("altered");
                    receipt.request_json =
                        super::super::execution_policy::canonical_json(&value).unwrap();
                    receipt.request_sha256 = Sha256::digest(&receipt.request_json).to_vec();
                }
                2 => receipt.result = engram_core::proto::EvaluationResult::Deny as i32,
                3 => receipt.policy_epoch += 1,
                _ => unreachable!(),
            }
            break;
        }
        assert!(
            matches!(
                replay_capture(&altered),
                Err(MissionError::InvalidStoredState)
            ),
            "change {change}"
        );
        assert_eq!(replay_capture(&history).unwrap(), expected);
    }
}

#[test]
#[ignore = "explicit original carrier Event capture; semantic replay is not fresh source admission"]
fn captured_carrier_resources_keep_reservations_but_scope_native_command() {
    let (originals, history) = captured_with_originals();
    assert_eq!(originals.len(), 1677);
    let config = demo::GatewayInitialize::decode(
        std::fs::read(std::env::var("ENGRAM_SWARM_REPLAY_INITIALIZE").unwrap())
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    let mut state = None;
    let mut execution = ExecutionReplay::default();
    let mut plans = super::super::plans::PlanReplay::default();
    let mut checked = 0;
    let originals_history = history.clone();
    let mut final_prepared = None;
    for history in history {
        match history {
            History::Mission(event) => wire::replay_event(&mut state, &event).unwrap(),
            History::Plan(event) => plans.replay(&mut state, &event).unwrap(),
            History::Execution(event, id) => {
                if let Some(Operation::Requested(original)) = &event.operation {
                    let current = state.as_ref().unwrap();
                    let before = current.clone();
                    let record = carrier_prepared(current, &execution, &event, original);
                    let command = record.command.as_ref().unwrap();
                    let rule = config
                        .skills
                        .iter()
                        .find(|r| {
                            r.binding.as_ref().unwrap().binding_sha256 == command.binding_sha256
                        })
                        .unwrap();
                    assert_eq!(
                        command.lease.as_ref().unwrap().resources,
                        rule.resources,
                        "new command must match unchanged native resource rule for {}",
                        command.stage_name
                    );
                    assert_eq!(
                        record.input.as_ref().unwrap().resource_fences,
                        original.input.as_ref().unwrap().resource_fences,
                        "complete held-resource fences stay in the decision snapshot"
                    );
                    assert_eq!(
                        current, &before,
                        "projection cannot release parent reservations"
                    );
                    let mut event = (*event).clone();
                    event.operation = Some(Operation::Requested(record));
                    validate_history(
                        &event.encode_to_vec(),
                        engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS,
                        &event.schema_version,
                    )
                    .unwrap();
                    carrier_resource_tampering(&event);
                    if event.mission_sequence == 47 {
                        final_prepared = Some(event);
                    }
                    checked += 1;
                }
                // Original full-reservation commands remain readable unchanged,
                // including the refused arm-follow request. No key is redispatched.
                validate_history(
                    &event.encode_to_vec(),
                    engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS,
                    &event.schema_version,
                )
                .unwrap();
                replay(&mut state, &mut execution, &event, id).unwrap();
            }
        }
    }
    assert_eq!(checked, 7);
    let prepared = final_prepared.unwrap();
    replay_carrier_last(&originals_history, &prepared, 0).unwrap();
    for changed_reservation in 1..=3 {
        assert!(
            replay_carrier_last(&originals_history, &prepared, changed_reservation).is_err(),
            "omitted C2 still requires the original current owner and fence"
        );
    }
    let state = state.unwrap();
    let profile = execution.profile.as_ref().unwrap();
    let carrier = profile
        .skills
        .iter()
        .find_map(|b| b.carrier.as_ref())
        .unwrap();
    let resource = format!("robot.{}", wire::id(&carrier.carrier_robot_id).unwrap());
    assert_eq!(
        state.resources[&resource].owner.as_deref(),
        Some("solar-04.base")
    );
    assert_eq!(state.resources[&resource].fence, 3);
    assert_eq!(
        state.tasks["solar-04.base"].status,
        engram_mission::TaskStatus::Running
    );
}

fn carrier_prepared(
    current: &MissionSnapshot,
    execution: &ExecutionReplay,
    event: &demo::MissionExecutionEvent,
    original: &demo::SimulationExecutionRequested,
) -> demo::SimulationExecutionRequested {
    use super::super::{
        execution, execution_construction, execution_decision, execution_policy, AuthenticatedActor,
    };
    let profile = execution.profile.as_ref().unwrap();
    let intent = original.intent.as_ref().unwrap();
    let (skill, _) = execution_decision::request(intent).unwrap();
    let binding = execution_construction::binding(profile, skill).unwrap();
    let input = original.input.as_ref().unwrap();
    let gateway = execution::GatewaySession::from_authenticated_driver(
        wire::id(&profile.gateway_boot_id).unwrap(),
        profile.run_epoch,
        input.gateway_monotonic_ns,
        input.run_tick,
        false,
    )
    .unwrap();
    let actor = AuthenticatedActor::from_authenticated_session(
        current.definition.scope.tenant_id,
        current.definition.scope.site_id,
        current.definition.scope.purpose.clone(),
        wire::id(&event.actor_id).unwrap(),
        demo::ProcessRole::Worker,
        event.coordinator_generation,
    )
    .unwrap();
    let bundle = execution.policy.as_ref().unwrap();
    let evaluated = execution_policy::evaluate(
        bundle,
        &execution_policy::request(
            current,
            profile,
            binding,
            wire::id(&event.actor_id).unwrap(),
            &gateway,
        )
        .unwrap(),
    )
    .unwrap();
    execution_decision::prepare(
        current,
        &actor,
        profile,
        &profile.gateway_boot_id,
        binding,
        intent,
        &gateway,
        wire::request_hash("skill", &[&intent.encode_to_vec()]),
        &evaluated,
        execution_construction::participants(
            current,
            profile,
            binding,
            &execution.consents,
            bundle.policy_epoch,
        )
        .unwrap(),
    )
    .unwrap()
    .record
}

fn replay_carrier_last(
    history: &[History],
    replacement: &demo::MissionExecutionEvent,
    changed_reservation: u8,
) -> Result<MissionSnapshot, MissionError> {
    let mut state = None;
    let mut execution = ExecutionReplay::default();
    let mut plans = super::super::plans::PlanReplay::default();
    for item in history {
        match item {
            History::Mission(event) => wire::replay_event(&mut state, event)?,
            History::Plan(event) => plans.replay(&mut state, event)?,
            History::Execution(event, id) => {
                let event = if event.mission_sequence == replacement.mission_sequence {
                    let profile = execution.profile.as_ref().unwrap();
                    let carrier = profile
                        .skills
                        .iter()
                        .find_map(|b| b.carrier.as_ref())
                        .unwrap();
                    let robot = if changed_reservation == 3 {
                        let Some(Operation::Requested(record)) = &replacement.operation else {
                            unreachable!()
                        };
                        &record.command.as_ref().unwrap().robot_id
                    } else {
                        &carrier.carrier_robot_id
                    };
                    let resource = format!("robot.{}", wire::id(robot)?);
                    let held = state
                        .as_mut()
                        .unwrap()
                        .resources
                        .get_mut(&resource)
                        .unwrap();
                    if changed_reservation == 1 || changed_reservation == 3 {
                        held.fence += 1;
                    }
                    if changed_reservation == 2 {
                        held.owner = None;
                    }
                    replacement
                } else {
                    event
                };
                replay(&mut state, &mut execution, event, *id)?;
            }
        }
    }
    Ok(state.unwrap())
}

fn carrier_resource_tampering(event: &demo::MissionExecutionEvent) {
    for change in 0..4 {
        let mut bad = event.clone();
        let Some(Operation::Requested(r)) = &mut bad.operation else {
            unreachable!()
        };
        let primary = format!(
            "robot.{}",
            wire::id(&r.command.as_ref().unwrap().robot_id).unwrap()
        );
        let resources = &mut r
            .command
            .as_mut()
            .unwrap()
            .lease
            .as_mut()
            .unwrap()
            .resources;
        match change {
            0 => {
                resources.remove(0);
            }
            1 => resources.retain(|name| name != &primary),
            2 => resources.push("zone.unauthorized".into()),
            _ => resources.push(format!("robot.{}", uuid::Uuid::now_v7())),
        }
        resources.sort();
        assert!(validate_history(
            &bad.encode_to_vec(),
            engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS,
            super::super::execution_carrier::VERSION
        )
        .is_err());
    }
}
