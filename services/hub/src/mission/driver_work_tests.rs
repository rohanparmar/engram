use super::*;
use engram_mission::stages::{StageDefinition, StageState};

const FULL: &str = "engram.swarm-demo/execution-profile.v6";

fn stages() -> StageState {
    StageState::create(
        &["install".into()],
        vec![
            StageDefinition {
                task_name: "install".into(),
                stage_name: "pickup".into(),
                required_predecessors: vec![],
                expected_predicate: "simulation.part-held-stopped".into(),
                completes_task: false,
            },
            StageDefinition {
                task_name: "install".into(),
                stage_name: "place".into(),
                required_predecessors: vec!["pickup".into()],
                expected_predicate: "simulation.part-supported-released".into(),
                completes_task: true,
            },
        ],
    )
    .unwrap()
}

#[test]
fn only_original_verified_v6_stage_can_skip_redundant_evidence() {
    let execution = Uuid::now_v7();
    let mut stages = stages();
    stages.begin("install", "pickup", execution).unwrap();
    assert!(!verified_stage(FULL, Some(&stages), "install", "pickup", execution).unwrap());
    stages
        .conclude(
            "install",
            "pickup",
            execution,
            false,
            "simulation.part-held-stopped",
        )
        .unwrap();
    assert!(!verified_stage(FULL, Some(&stages), "install", "pickup", execution).unwrap());
    stages
        .conclude(
            "install",
            "pickup",
            execution,
            true,
            "simulation.part-held-stopped",
        )
        .unwrap();
    assert!(!stages.parent_complete("install").unwrap());
    assert!(verified_stage(FULL, Some(&stages), "install", "pickup", execution).unwrap());
    assert!(!verified_stage(
        "engram.swarm-demo/execution-profile.v5",
        Some(&stages),
        "install",
        "pickup",
        execution
    )
    .unwrap());
    assert!(!verified_stage(FULL, None, "service", "", execution).unwrap());
    assert_eq!(
        verified_stage(FULL, Some(&stages), "install", "pickup", Uuid::now_v7()),
        Err(MissionError::InvalidStoredState)
    );
    assert_eq!(
        verified_stage(FULL, None, "install", "pickup", execution),
        Err(MissionError::InvalidStoredState)
    );
    assert!(verified_stage(FULL, Some(&stages), "install", "missing", execution).is_err());
}
