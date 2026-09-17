use engram_mission::stages::{StageDefinition, StageState, StageStatus};
use uuid::Uuid;

fn stage(name: &str, predecessors: &[&str], terminal: bool) -> StageDefinition {
    StageDefinition {
        task_name: "install-mast".into(),
        stage_name: name.into(),
        required_predecessors: predecessors.iter().map(|s| (*s).into()).collect(),
        expected_predicate: if terminal {
            "simulation.part-supported-released"
        } else {
            "simulation.part-held-stopped"
        }
        .into(),
        completes_task: terminal,
    }
}
fn definitions() -> Vec<StageDefinition> {
    vec![
        stage("pickup", &[], false),
        stage("place", &["pickup"], true),
    ]
}
fn create(defs: Vec<StageDefinition>) -> Result<StageState, engram_mission::MissionError> {
    StageState::create(&["install-mast".into()], defs)
}

#[test]
fn pickup_is_progress_and_only_frozen_final_predicate_completes_parent() {
    let mut state = create(definitions()).unwrap();
    let pickup = Uuid::now_v7();
    let place = Uuid::now_v7();
    let before = state.clone();
    assert!(state.begin("install-mast", "place", place).is_err());
    assert_eq!(state, before);
    state.begin("install-mast", "pickup", pickup).unwrap();
    assert!(!state
        .conclude(
            "install-mast",
            "pickup",
            pickup,
            true,
            "simulation.part-held-stopped"
        )
        .unwrap());
    assert!(!state.parent_complete("install-mast").unwrap());
    state.begin("install-mast", "place", place).unwrap();
    let before = state.clone();
    assert!(state
        .conclude(
            "install-mast",
            "place",
            place,
            true,
            "simulation.part-held-stopped"
        )
        .is_err());
    assert_eq!(state, before);
    assert!(state
        .conclude(
            "install-mast",
            "place",
            place,
            true,
            "simulation.part-supported-released"
        )
        .unwrap());
    assert!(state.parent_complete("install-mast").unwrap());
}

#[test]
fn unknown_retains_identity_blocks_successors_and_allows_same_execution_reconciliation() {
    let mut state = create(definitions()).unwrap();
    let id = Uuid::now_v7();
    state.begin("install-mast", "pickup", id).unwrap();
    state
        .conclude(
            "install-mast",
            "pickup",
            id,
            false,
            "simulation.part-held-stopped",
        )
        .unwrap();
    let retained = state.clone();
    assert_eq!(
        state.progress("install-mast", "pickup").unwrap().status,
        StageStatus::Unknown
    );
    assert!(state
        .begin("install-mast", "place", Uuid::now_v7())
        .is_err());
    assert!(state
        .begin("install-mast", "pickup", Uuid::now_v7())
        .is_err());
    assert!(state
        .conclude(
            "install-mast",
            "pickup",
            Uuid::now_v7(),
            true,
            "simulation.part-held-stopped"
        )
        .is_err());
    assert_eq!(state, retained);
    state
        .conclude(
            "install-mast",
            "pickup",
            id,
            true,
            "simulation.part-held-stopped",
        )
        .unwrap();
    state
        .begin("install-mast", "place", Uuid::now_v7())
        .unwrap();
}

#[test]
fn original_retries_and_history_replay_are_deterministic_without_revision_inflation() {
    let mut state = create(definitions()).unwrap();
    let id = Uuid::now_v7();
    state.begin("install-mast", "pickup", id).unwrap();
    let running = state.clone();
    state.begin("install-mast", "pickup", id).unwrap();
    assert_eq!(state, running);
    state
        .conclude(
            "install-mast",
            "pickup",
            id,
            false,
            "simulation.part-held-stopped",
        )
        .unwrap();
    let unknown = state.clone();
    state
        .conclude(
            "install-mast",
            "pickup",
            id,
            false,
            "simulation.part-held-stopped",
        )
        .unwrap();
    state.begin("install-mast", "pickup", id).unwrap();
    assert_eq!(state, unknown);
    state
        .conclude(
            "install-mast",
            "pickup",
            id,
            true,
            "simulation.part-held-stopped",
        )
        .unwrap();
    let verified = state.clone();
    state.begin("install-mast", "pickup", id).unwrap();
    state
        .conclude(
            "install-mast",
            "pickup",
            id,
            true,
            "simulation.part-held-stopped",
        )
        .unwrap();
    assert_eq!(state, verified);
    assert!(state
        .conclude(
            "install-mast",
            "pickup",
            id,
            false,
            "simulation.part-held-stopped"
        )
        .is_err());
    let mut replay = create(definitions()).unwrap();
    replay.begin("install-mast", "pickup", id).unwrap();
    replay
        .conclude(
            "install-mast",
            "pickup",
            id,
            false,
            "simulation.part-held-stopped",
        )
        .unwrap();
    replay
        .conclude(
            "install-mast",
            "pickup",
            id,
            true,
            "simulation.part-held-stopped",
        )
        .unwrap();
    assert_eq!(replay, verified);
}

#[test]
fn malformed_or_nonterminal_graphs_never_create() {
    let mut duplicate = definitions();
    duplicate.push(duplicate[0].clone());
    let mut wrong_parent = definitions();
    wrong_parent[0].task_name = "other".into();
    let mut duplicate_edge = definitions();
    duplicate_edge[1]
        .required_predecessors
        .push("pickup".into());
    let mut cycle = definitions();
    cycle[0].required_predecessors.push("place".into());
    let mut missing = definitions();
    missing[1].required_predecessors = vec!["absent".into()];
    let mut orphan = definitions();
    orphan.push(stage("orphan", &[], false));
    let mut pickup_terminal = definitions();
    pickup_terminal[1].expected_predicate = "simulation.part-held-stopped".into();
    for bad in [
        vec![],
        duplicate,
        wrong_parent,
        duplicate_edge,
        cycle,
        missing,
        orphan,
        pickup_terminal,
        vec![stage("pickup", &[], false)],
        vec![stage("one", &[], true), stage("two", &["one"], true)],
    ] {
        assert!(create(bad).is_err());
    }
}

#[test]
fn all_join_predecessors_must_verify_and_execution_ids_cannot_cross_stages() {
    let mut defs = definitions();
    defs.insert(1, stage("inspect", &[], false));
    defs[2].required_predecessors.push("inspect".into());
    let mut state = create(defs).unwrap();
    let id = Uuid::now_v7();
    state.begin("install-mast", "pickup", id).unwrap();
    assert!(state.begin("install-mast", "inspect", id).is_err());
    state
        .conclude(
            "install-mast",
            "pickup",
            id,
            true,
            "simulation.part-held-stopped",
        )
        .unwrap();
    assert!(state
        .begin("install-mast", "place", Uuid::now_v7())
        .is_err());
    let inspect = Uuid::now_v7();
    state.begin("install-mast", "inspect", inspect).unwrap();
    state
        .conclude(
            "install-mast",
            "inspect",
            inspect,
            true,
            "simulation.part-held-stopped",
        )
        .unwrap();
    state
        .begin("install-mast", "place", Uuid::now_v7())
        .unwrap();
}

#[test]
fn unknown_names_invalid_ids_and_unbegun_results_do_not_mutate() {
    let mut state = create(definitions()).unwrap();
    let original = state.clone();
    assert!(state.begin("other", "pickup", Uuid::now_v7()).is_err());
    assert!(state
        .begin("install-mast", "absent", Uuid::now_v7())
        .is_err());
    assert!(state.begin("install-mast", "pickup", Uuid::nil()).is_err());
    assert!(state
        .conclude(
            "install-mast",
            "pickup",
            Uuid::now_v7(),
            true,
            "simulation.part-held-stopped"
        )
        .is_err());
    assert!(state.parent_complete("other").is_err());
    assert_eq!(state, original);
}

#[test]
fn loaded_transport_is_supported_progress_but_never_parent_completion() {
    for predicate in [
        "simulation.part-carried-stopped",
        "simulation.part-cooperatively-carried-stopped",
    ] {
        let mut defs = definitions();
        defs[0].expected_predicate = predicate.into();
        let mut state = create(defs.clone()).unwrap();
        let id = Uuid::now_v7();
        state.begin("install-mast", "pickup", id).unwrap();
        assert!(!state
            .conclude("install-mast", "pickup", id, true, predicate)
            .unwrap());
        defs[1].expected_predicate = predicate.into();
        assert!(create(defs).is_err());
    }
}
