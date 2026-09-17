//! Synthetic installed declarations exercise startup binding, not LIVE effects.
use crate::bootstrap::{BootstrapSourceInput, G1BootstrapCandidate, InstalledMissionInput};
use engram_core::{demo, proto, robot_manifest::ValidatedRobotManifest};
use engram_mission::TaskDefinition;
use prost::Message;
use sha2::{Digest, Sha256};

fn input() -> InstalledMissionInput {
    let original = crate::candidate::input();
    let mut source = BootstrapSourceInput::from(&original);
    source.native.execution_profile_version = "engram.swarm-demo/execution-profile.v4".into();
    source.native.max_lease_duration_ns = 60_000_000_000;
    let mut second = original.skill.clone();
    second.task_name = "move-c2".into();
    second
        .robot_id
        .clone_from(&source.robots[1].worker.robot_id);
    let mut manifest = source.robots[1].manifest.as_proto().clone();
    manifest
        .skills
        .clone_from(&source.robots[0].manifest.as_proto().skills);
    source.robots[1].manifest = ValidatedRobotManifest::try_from_proto(manifest).unwrap();
    source.robots[1].artifact.content_hash = source.robots[1]
        .manifest
        .identity()
        .storage_digest()
        .to_vec();
    InstalledMissionInput {
        source,
        tasks: vec![
            original.task,
            TaskDefinition {
                task_name: "move-c2".into(),
                resources: vec!["zone.work-c1".into()],
            },
        ],
        skills: vec![original.skill, second],
        verification: original.verification,
    }
}

#[test]
fn staged_native_preparation_preserves_parent_catalogue_and_unique_stages() {
    let mut input = input();
    input.source.native.execution_profile_version = "engram.swarm-demo/execution-profile.v5".into();
    input.tasks.truncate(1);
    input.skills[1] = input.skills[0].clone();
    for (index, skill) in input.skills.iter_mut().enumerate() {
        skill.stage = Some(engram_core::demo::SimulationTaskStage {
            stage_name: format!("approach-{index}"),
            required_predecessors: if index == 0 {
                vec![]
            } else {
                vec!["approach-0".into()]
            },
            expected_predicate: "simulation.at-zone-stopped".into(),
            completes_task: false,
        });
    }
    let prepare = |input: &InstalledMissionInput| {
        crate::bootstrap::prepare_installed_native_initialize(
            &input.source.native,
            &input.tasks,
            &input.skills,
            &input.source.robots,
        )
    };
    let prepared = prepare(&input).unwrap();
    assert_eq!(prepared.skills.len(), 2);
    assert!(prepared
        .skills
        .iter()
        .all(|r| r.binding.as_ref().unwrap().task_name == input.tasks[0].task_name));
    // A preparation is not a candidate: navigation-only progress cannot finish construction.
    assert!(G1BootstrapCandidate::build_installed(&input).is_err());
    input.skills[1].stage = input.skills[0].stage.clone();
    assert!(prepare(&input).is_err());
    input.source.native.execution_profile_version = "engram.swarm-demo/execution-profile.v4".into();
    assert!(prepare(&input).is_err());
}

#[test]
fn full_profile_candidate_uses_exact_service_policy_mapping() {
    let mut input = input();
    input.source.native.execution_profile_version = "engram.swarm-demo/execution-profile.v6".into();
    let candidate = G1BootstrapCandidate::build_installed(&input).unwrap();
    assert_eq!(
        candidate.policy_candidate().context_mapping_version,
        "engram-simulation-cedar-context-v6"
    );
    let schema: serde_json::Value =
        serde_json::from_slice(&candidate.policy_candidate().cedar_schema_json).unwrap();
    assert_eq!(
        schema,
        serde_json::from_str::<serde_json::Value>(
            engram_hub::mission::SIMULATION_CEDAR_SERVICE_SCHEMA
        )
        .unwrap()
    );
    assert!(candidate
        .with_installed_plan(
            demo::ConstructionPlanCatalogue::default(),
            demo::ConstructionPlanNominalInputs::default(),
        )
        .is_err());
}

#[test]
fn installed_fleet_binds_every_task_and_manifest_without_activating_policy() {
    let input = input();
    let prepared = crate::bootstrap::prepare_installed_native_initialize(
        &input.source.native,
        &input.tasks,
        &input.skills,
        &input.source.robots,
    )
    .unwrap();
    let candidate = G1BootstrapCandidate::build_installed(&input).unwrap();
    assert_eq!(&prepared, candidate.native_initialize());
    assert_eq!(candidate.definition().tasks.len(), 2);
    assert_eq!(candidate.execution_profile().skills.len(), 2);
    assert_eq!(candidate.native_initialize().skills.len(), 2);
    assert_eq!(
        candidate.execution_profile().schema_version,
        "engram.swarm-demo/execution-profile.v4"
    );
    assert_eq!(
        candidate.policy_candidate().context_mapping_version,
        "engram-simulation-cedar-context-v4"
    );
    assert_eq!(
        candidate.policy_candidate().execution_profile_sha256,
        Sha256::digest(candidate.execution_profile().encode_to_vec()).to_vec()
    );
    assert_eq!(
        candidate.candidate_sha256(),
        G1BootstrapCandidate::build_installed(&input)
            .unwrap()
            .candidate_sha256()
    );
    assert_eq!(candidate.manifests().count(), 7);
}

#[test]
fn installed_fleet_rejects_missing_capability_duplicate_task_and_excess_navigation_lease() {
    let mut missing = input();
    let mut manifest = missing.source.robots[1].manifest.as_proto().clone();
    manifest.skills.clear();
    missing.source.robots[1].manifest = ValidatedRobotManifest::try_from_proto(manifest).unwrap();
    missing.source.robots[1].artifact.content_hash = missing.source.robots[1]
        .manifest
        .identity()
        .storage_digest()
        .to_vec();
    assert!(G1BootstrapCandidate::build_installed(&missing).is_err());
    let mut duplicate = input();
    duplicate.tasks[1] = duplicate.tasks[0].clone();
    assert!(G1BootstrapCandidate::build_installed(&duplicate).is_err());
    let mut lease = input();
    lease.skills[1].max_duration_ticks = 5_001;
    assert!(G1BootstrapCandidate::build_installed(&lease).is_err());
    let mut forged = input();
    forged.skills[1].manifest_sha256 = vec![1; 32];
    assert!(G1BootstrapCandidate::build_installed(&forged).is_err());
    let mut unavailable = input();
    let mut manifest = unavailable.source.robots[1].manifest.as_proto().clone();
    manifest.skills[0].status = proto::CapabilityStatus::Unavailable as i32;
    unavailable.source.robots[1].manifest =
        ValidatedRobotManifest::try_from_proto(manifest).unwrap();
    unavailable.source.robots[1].artifact.content_hash = unavailable.source.robots[1]
        .manifest
        .identity()
        .storage_digest()
        .to_vec();
    assert!(G1BootstrapCandidate::build_installed(&unavailable).is_err());
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn installed_fleet_provisions_and_replays_without_policy_activation_or_assignment() {
    let input = input();
    let candidate = G1BootstrapCandidate::build_installed(&input).unwrap();
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin =
        crate::provision::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let mut registry = crate::provision::registry();
    registry.extend(engram_hub::mission::lift_execution_schema_registrations());
    registry.extend(engram_hub::mission::manipulation_execution_schema_registrations());
    registry.extend(engram_hub::mission::mixed_execution_schema_registrations());
    let mut provisioned = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    let mission = candidate.definition().scope.mission_id;
    let actor = crate::provision::operator(&candidate);
    let original = provisioned.store.read(&actor, mission).await.unwrap();
    assert_eq!(original.tasks.len(), 2);
    assert!(original.tasks.values().all(|task| task.robot_id.is_none()));
    let receipts = (provisioned.created.clone(), provisioned.configured.clone());
    drop(provisioned);
    let mut restarted = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    assert_eq!(
        (restarted.created.clone(), restarted.configured.clone()),
        receipts
    );
    assert_eq!(
        restarted.store.rebuild(&actor, mission).await.unwrap(),
        original
    );
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.swarm_execution_policies WHERE tenant_id=$1), (SELECT count(*) FROM engram.swarm_execution_requests WHERE tenant_id=$1), (SELECT count(*) FROM engram.swarm_command_outbox WHERE tenant_id=$1)", &[&candidate.definition().scope.tenant_id]).await.unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i64>(2)
        ),
        (0, 0, 0)
    );
}
