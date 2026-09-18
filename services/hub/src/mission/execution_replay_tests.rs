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

fn captured() -> Vec<History> {
    let directory =
        std::env::var("ENGRAM_SWARM_REPLAY_EVENTS").expect("captured public Event path");
    let mut events = Vec::new();
    let mut count = 0;
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "pb") {
            continue;
        }
        count += 1;
        let envelope = EventEnvelope::decode(std::fs::read(path).unwrap().as_slice()).unwrap();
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
    assert_eq!(count, 1042);
    assert_eq!(events.len(), 116);
    events.sort_by_key(|(sequence, _)| *sequence);
    events.into_iter().map(|(_, event)| event).collect()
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
