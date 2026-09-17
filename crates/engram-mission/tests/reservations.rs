use engram_mission::{
    AssignmentRequest, MissionDefinition, MissionError, MissionSnapshot, Scope, TaskDefinition,
};
use uuid::Uuid;

fn definition() -> MissionDefinition {
    MissionDefinition {
        scope: Scope {
            tenant_id: Uuid::now_v7(),
            site_id: Uuid::now_v7(),
            mission_id: Uuid::now_v7(),
            run_id: Uuid::now_v7(),
            purpose: "swarm-demo".into(),
        },
        goal_sha256: [1; 32],
        design_sha256: [2; 32],
        scene_sha256: [3; 32],
        profile_sha256: [4; 32],
        operator_actor_id: Uuid::now_v7(),
        supervisor_actor_id: Uuid::now_v7(),
        tasks: vec![TaskDefinition {
            task_name: "move-first".into(),
            resources: vec!["pad.alpha".into(), "corridor.beta".into()],
        }],
        robot_ids: vec![Uuid::now_v7(), Uuid::now_v7()],
    }
}

#[test]
fn assignment_reserves_complete_sorted_set_and_advances_only_affected_aggregates() {
    let definition = definition();
    let robot = definition.robot_ids[0];
    let other = definition.robot_ids[1];
    let mut state = MissionSnapshot::create(definition).unwrap();
    let receipt = state
        .assign(&AssignmentRequest {
            task_name: "move-first".into(),
            robot_id: robot,
            expected_task_revision: 1,
            expected_robot_revision: 1,
        })
        .unwrap();
    assert_eq!(receipt.task_revision, 2);
    assert_eq!(receipt.robot_revision, 2);
    assert_eq!(receipt.assignment_fence, 1);
    assert_eq!(
        receipt.resources,
        vec![
            "corridor.beta".to_string(),
            "pad.alpha".into(),
            format!("robot.{robot}"),
            "task.move-first".into()
        ]
    );
    assert_eq!(state.robots[&other], 1);
    assert!(receipt
        .resources
        .iter()
        .all(|resource| state.resources[resource].owner.as_deref() == Some("move-first")));
    let before = state.clone();
    assert_eq!(
        state.assign(&AssignmentRequest {
            task_name: "move-first".into(),
            robot_id: other,
            expected_task_revision: 1,
            expected_robot_revision: 1
        }),
        Err(MissionError::StaleRevision)
    );
    assert_eq!(state, before);
}

#[test]
fn busy_resource_does_not_acquire_another_resource_or_advance_history() {
    let mut definition = definition();
    definition.tasks.push(TaskDefinition {
        task_name: "move-second".into(),
        resources: vec!["fresh.pad".into(), "pad.alpha".into()],
    });
    let robot = definition.robot_ids[0];
    let other = definition.robot_ids[1];
    let mut state = MissionSnapshot::create(definition).unwrap();
    assert_eq!(state.mission_sequence, 1);
    state
        .assign(&AssignmentRequest {
            task_name: "move-first".into(),
            robot_id: robot,
            expected_task_revision: 1,
            expected_robot_revision: 1,
        })
        .unwrap();
    let before = state.clone();
    assert_eq!(
        state.assign(&AssignmentRequest {
            task_name: "move-second".into(),
            robot_id: other,
            expected_task_revision: 1,
            expected_robot_revision: 1
        }),
        Err(MissionError::ResourceBusy)
    );
    assert_eq!(state, before);
    assert_eq!(state.mission_sequence, 2);
    assert_eq!(state.resources["fresh.pad"].owner, None);
}

#[test]
fn supervisor_replacement_fences_the_session_without_changing_reserved_effects() {
    let mut state = MissionSnapshot::create(definition()).unwrap();
    let replacement = Uuid::now_v7();
    state.replace_supervisor(1, replacement).unwrap();
    assert_eq!(state.coordinator_generation, 2);
    assert_eq!(state.mission_sequence, 2);
    assert_eq!(state.supervisor_actor_id, replacement);
    let before = state.clone();
    assert_eq!(
        state.replace_supervisor(1, Uuid::now_v7()),
        Err(MissionError::StaleGeneration)
    );
    assert_eq!(state, before);
}

#[test]
fn only_verified_stopped_execution_releases_resources_and_completed_tasks_stay_closed() {
    use engram_mission::{TaskConclusion, TaskStatus};
    let mut state = MissionSnapshot::create(definition()).unwrap();
    let robot = state.definition.robot_ids[0];
    let request = AssignmentRequest {
        task_name: "move-first".into(),
        robot_id: robot,
        expected_task_revision: 1,
        expected_robot_revision: 1,
    };
    state.assign(&request).unwrap();
    state.begin_execution("move-first", robot, 2).unwrap();
    assert_eq!(state.tasks["move-first"].status, TaskStatus::Running);
    state
        .conclude_execution("move-first", robot, 3, TaskConclusion::Unknown)
        .unwrap();
    assert_eq!(state.tasks["move-first"].status, TaskStatus::OutcomeUnknown);
    assert_eq!(
        state.resources["pad.alpha"].owner.as_deref(),
        Some("move-first")
    );
    state
        .conclude_execution("move-first", robot, 4, TaskConclusion::VerifiedStopped)
        .unwrap();
    assert_eq!(state.tasks["move-first"].status, TaskStatus::Verified);
    assert_eq!(state.resources["pad.alpha"].owner, None);
    assert_eq!(state.resources["pad.alpha"].fence, 1);
    assert_eq!(state.tasks["move-first"].assignment_fence, 1);
    let before = state.clone();
    assert_eq!(
        state.assign(&AssignmentRequest {
            expected_task_revision: 5,
            expected_robot_revision: 5,
            ..request
        }),
        Err(MissionError::ResourceBusy)
    );
    assert_eq!(state, before);
}

#[test]
fn cooperative_participant_is_atomic_and_retained_until_final_stage_verifies() {
    use engram_mission::TaskStatus;
    let mut state = MissionSnapshot::create(definition()).unwrap();
    let primary = state.definition.robot_ids[0];
    let partner = state.definition.robot_ids[1];
    state
        .assign(&AssignmentRequest {
            task_name: "move-first".into(),
            robot_id: primary,
            expected_task_revision: 1,
            expected_robot_revision: 1,
        })
        .unwrap();
    let before = state.clone();
    assert_eq!(
        state.reserve_participant("move-first", primary, partner, 1, 1),
        Err(MissionError::StaleRevision)
    );
    assert_eq!(state, before);
    state
        .reserve_participant("move-first", primary, partner, 2, 1)
        .unwrap();
    assert_eq!(
        state.resources[&format!("robot.{partner}")]
            .owner
            .as_deref(),
        Some("move-first")
    );
    state
        .begin_stage_execution("move-first", primary, 3)
        .unwrap();
    assert_eq!(state.robots[&primary], 3);
    assert_eq!(state.robots[&partner], 3);
    state
        .conclude_stage_execution("move-first", primary, 4, false, false)
        .unwrap();
    let held = state.clone();
    assert_eq!(
        state.reserve_participant("move-first", primary, partner, 5, 4),
        Err(MissionError::ResourceBusy)
    );
    assert_eq!(state, held);
    state
        .conclude_stage_execution("move-first", primary, 5, true, false)
        .unwrap();
    assert_eq!(state.tasks["move-first"].status, TaskStatus::Running);
    assert_eq!(
        state.resources[&format!("robot.{partner}")]
            .owner
            .as_deref(),
        Some("move-first")
    );
    state
        .reserve_participant("move-first", primary, partner, 6, 5)
        .unwrap();
    state
        .begin_stage_execution("move-first", primary, 7)
        .unwrap();
    state
        .conclude_stage_execution("move-first", primary, 8, true, true)
        .unwrap();
    assert!(state.resources.values().all(|r| r.owner.is_none()));
    assert_eq!(state.tasks["move-first"].status, TaskStatus::Verified);
}
