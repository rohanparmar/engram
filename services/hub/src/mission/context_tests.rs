use super::*;
use engram_mission::stages::{StageDefinition, StageState};

fn long_parent() -> PublicScope {
    let robot = Uuid::now_v7();
    let task = "rack-01.side-left";
    let state = MissionSnapshot::create(engram_mission::MissionDefinition {
        scope: engram_mission::Scope {
            tenant_id: Uuid::now_v7(),
            site_id: Uuid::now_v7(),
            mission_id: Uuid::now_v7(),
            run_id: Uuid::now_v7(),
            purpose: "construction-test".into(),
        },
        goal_sha256: [1; 32],
        design_sha256: [2; 32],
        scene_sha256: [3; 32],
        profile_sha256: [4; 32],
        operator_actor_id: Uuid::now_v7(),
        supervisor_actor_id: Uuid::now_v7(),
        tasks: vec![engram_mission::TaskDefinition {
            task_name: task.into(),
            resources: (0..26).map(|i| format!("zone.route-{i:02}")).collect(),
        }],
        robot_ids: vec![robot],
    })
    .unwrap();
    let definitions = (0..24)
        .map(|i| StageDefinition {
            task_name: task.into(),
            stage_name: format!("stage-{i:02}"),
            required_predecessors: if i == 0 {
                vec![]
            } else {
                vec![format!("stage-{:02}", i - 1)]
            },
            expected_predicate: if i == 23 {
                "simulation.part-supported-released"
            } else {
                "simulation.at-zone-stopped"
            }
            .into(),
            completes_task: i == 23,
        })
        .collect::<Vec<_>>();
    let profile = demo::SimulationExecutionProfile {
        schema_version: "engram.swarm-demo/execution-profile.v6".into(),
        skills: definitions
            .iter()
            .map(|s| demo::SimulationSkillBinding {
                task_name: task.into(),
                robot_id: robot.as_bytes().to_vec(),
                stage: Some(demo::SimulationTaskStage {
                    stage_name: s.stage_name.clone(),
                    required_predecessors: s.required_predecessors.clone(),
                    expected_predicate: s.expected_predicate.clone(),
                    completes_task: s.completes_task,
                }),
                request: Some(demo::SkillRequest {
                    operation: Some(demo::skill_request::Operation::Navigate(demo::Navigate {
                        destination_zone: "work-c1".into(),
                    })),
                }),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let mut execution = super::super::execution_wire::ExecutionReplay::default();
    execution.stages = Some(StageState::create(&[task.into()], definitions).unwrap());
    PublicScope {
        state,
        profile: Some(profile),
        worker_robot: None,
        execution: Box::new(execution),
    }
}

#[test]
fn full_context_projects_current_stage_and_verified_predecessor_without_losing_unknown() {
    let mut view = long_parent();
    let name = "rack-01.side-left";
    let context = task_context(&view, name, &view.state.tasks[name]).unwrap();
    assert_eq!(context.skills.len(), 1);
    assert_eq!(context.stages.len(), 1);
    assert_eq!(context.resources.len(), 27);
    for i in 0..6 {
        let stage = format!("stage-{i:02}");
        let execution = Uuid::now_v7();
        let stages = view.execution.stages.as_mut().unwrap();
        stages.begin(name, &stage, execution).unwrap();
        stages
            .conclude(name, &stage, execution, true, "simulation.at-zone-stopped")
            .unwrap();
    }
    let context = task_context(&view, name, &view.state.tasks[name]).unwrap();
    assert_eq!(context.skills.len(), 1);
    assert_eq!(context.skills[0].stage_name, "stage-06");
    assert_eq!(
        context
            .stages
            .iter()
            .map(|s| (
                s.definition.as_ref().unwrap().stage_name.as_str(),
                s.status.as_str()
            ))
            .collect::<Vec<_>>(),
        vec![("stage-05", "VERIFIED"), ("stage-06", "READY")]
    );
    let execution = Uuid::now_v7();
    let stages = view.execution.stages.as_mut().unwrap();
    stages.begin(name, "stage-06", execution).unwrap();
    stages
        .conclude(
            name,
            "stage-06",
            execution,
            false,
            "simulation.at-zone-stopped",
        )
        .unwrap();
    let context = task_context(&view, name, &view.state.tasks[name]).unwrap();
    assert_eq!(context.skills[0].stage_name, "stage-06");
    assert_eq!(context.stages[1].status, "UNKNOWN");
    assert_eq!(context.stages[1].execution_id, execution.as_bytes());
    assert_eq!(context.stages.len(), 2);
    view.profile.as_mut().unwrap().schema_version = "engram.swarm-demo/execution-profile.v5".into();
    let legacy = task_context(&view, name, &view.state.tasks[name]).unwrap();
    assert_eq!(legacy.skills.len(), 24);
    assert_eq!(legacy.stages.len(), 24);
}

#[test]
fn full_partner_context_waits_for_current_joint_stage_and_keeps_its_primary_predecessor() {
    let mut view = long_parent();
    let name = "rack-01.side-left";
    let partner = Uuid::now_v7();
    let primary = view.state.definition.robot_ids[0];
    view.worker_robot = Some(partner);
    view.state.tasks.get_mut(name).unwrap().robot_id = Some(primary);
    view.state.robots.insert(partner, 1);
    view.profile.as_mut().unwrap().skills[6].cooperative =
        Some(demo::SimulationCooperativeQualification {
            partner_robot_id: partner.as_bytes().to_vec(),
            ..Default::default()
        });
    assert!(!worker_task_visible(&view, name, &view.state.tasks[name]).unwrap());
    for i in 0..6 {
        let stage = format!("stage-{i:02}");
        let execution = Uuid::now_v7();
        let stages = view.execution.stages.as_mut().unwrap();
        stages.begin(name, &stage, execution).unwrap();
        stages
            .conclude(name, &stage, execution, true, "simulation.at-zone-stopped")
            .unwrap();
    }
    assert!(worker_task_visible(&view, name, &view.state.tasks[name]).unwrap());
    let context = task_context(&view, name, &view.state.tasks[name]).unwrap();
    assert_eq!(context.skills.len(), 1);
    assert_eq!(context.skills[0].stage_name, "stage-06");
    assert_eq!(context.skills[0].partner_robot_id, partner.as_bytes());
    assert_eq!(context.stages.len(), 2);
    assert_eq!(context.stages[0].status, "VERIFIED");
    assert_eq!(context.stages[0].primary_robot_id, primary.as_bytes());
    assert!(context.stages[0].partner_robot_id.is_empty());
    assert_eq!(context.stages[1].partner_robot_id, partner.as_bytes());
}

#[test]
fn full_staged_context_keeps_execution_handles_without_repeating_large_evidence() {
    let mut view = long_parent();
    let name = "rack-01.side-left";
    let previous = Uuid::now_v7();
    let current = Uuid::now_v7();
    let stages = view.execution.stages.as_mut().unwrap();
    stages.begin(name, "stage-00", previous).unwrap();
    stages
        .conclude(
            name,
            "stage-00",
            previous,
            true,
            "simulation.at-zone-stopped",
        )
        .unwrap();
    stages.begin(name, "stage-01", current).unwrap();
    stages
        .conclude(
            name,
            "stage-01",
            current,
            false,
            "simulation.at-zone-stopped",
        )
        .unwrap();
    let summary = demo::MissionExecutionSummary {
        latest_outcome: Some(demo::MissionOutcomeContext {
            observation_ids: (0..512)
                .map(|_| Uuid::now_v7().as_bytes().to_vec())
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let retained = summary.encode_to_vec();
    let mut context = task_context(&view, name, &view.state.tasks[name]).unwrap();
    attach_execution_summary(&view, name, &mut context, summary.clone());
    assert!(context.latest_execution.is_none());
    assert!(context.encoded_len() < 7168);
    assert_eq!(context.stages[0].execution_id, previous.as_bytes());
    assert_eq!(context.stages[0].status, "VERIFIED");
    assert_eq!(context.stages[1].execution_id, current.as_bytes());
    assert_eq!(context.stages[1].status, "UNKNOWN");
    assert_eq!(context.stages[1].revision, 3);
    assert_eq!(context.skills[0].stage_name, "stage-01");
    assert_eq!(summary.encode_to_vec(), retained);
    view.profile.as_mut().unwrap().schema_version = "engram.swarm-demo/execution-profile.v5".into();
    attach_execution_summary(&view, name, &mut context, summary.clone());
    assert_eq!(context.latest_execution, Some(summary.clone()));
    view.profile.as_mut().unwrap().schema_version = "engram.swarm-demo/execution-profile.v6".into();
    for binding in &mut view.profile.as_mut().unwrap().skills {
        binding.stage = None;
    }
    attach_execution_summary(&view, name, &mut context, summary.clone());
    assert_eq!(context.latest_execution, Some(summary));
}

#[test]
fn carrier_stage_and_skill_expose_the_same_current_consent_worker() {
    let mut view = long_parent();
    let name = "rack-01.side-left";
    let partner = Uuid::now_v7();
    let primary = view.state.definition.robot_ids[0];
    view.worker_robot = Some(partner);
    view.state.tasks.get_mut(name).unwrap().robot_id = Some(primary);
    view.state.robots.insert(partner, 1);
    let profile = view.profile.as_mut().unwrap();
    profile.schema_version = "engram.swarm-demo/execution-profile.v7".into();
    profile.skills[0].carrier = Some(demo::SimulationCarrierQualification {
        carrier_robot_id: partner.as_bytes().to_vec(),
        ..Default::default()
    });
    assert!(worker_task_visible(&view, name, &view.state.tasks[name]).unwrap());
    let context = task_context(&view, name, &view.state.tasks[name]).unwrap();
    assert_eq!(context.skills.len(), 1);
    assert_eq!(context.stages.len(), 1);
    assert_eq!(context.skills[0].partner_robot_id, partner.as_bytes());
    assert_eq!(context.stages[0].partner_robot_id, partner.as_bytes());
    assert_eq!(context.stages[0].primary_robot_id, primary.as_bytes());
    assert_eq!(context.stages[0].partner_robot_revision, 1);
    assert!(!context.skills[0].partner_consent_current);
    assert!(!context.stages[0].partner_consent_current);
}
