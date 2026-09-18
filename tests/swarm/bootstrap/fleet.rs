//! Synthetic installed declarations exercise startup binding, not LIVE effects.
use crate::bootstrap::{BootstrapSourceInput, G1BootstrapCandidate, InstalledMissionInput};
use engram_core::{demo, proto, robot_manifest::ValidatedRobotManifest};
use engram_mission::TaskDefinition;
use prost::Message;
use sha2::{Digest, Sha256};

pub(super) fn input() -> InstalledMissionInput {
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
fn carrier_profile_preparation_is_explicit_and_legacy_profiles_reject_carrier_fields() {
    let mut input = input();
    input.source.native.execution_profile_version = "engram.swarm-demo/execution-profile.v7".into();
    let prepare = |input: &InstalledMissionInput| {
        crate::bootstrap::prepare_installed_native_initialize(
            &input.source.native,
            &input.tasks,
            &input.skills,
            &input.source.robots,
        )
    };
    assert_eq!(
        prepare(&input).unwrap().execution_profile_version,
        "engram.swarm-demo/execution-profile.v7"
    );
    // The draft field never grants authority to a historical profile, even when
    // the existing navigation material is otherwise valid for that profile.
    for version in [4, 6] {
        input.source.native.execution_profile_version =
            format!("engram.swarm-demo/execution-profile.v{version}");
        input.skills[0].carrier = Some(demo::SimulationCarrierQualification::default());
        assert!(prepare(&input).is_err());
        input.skills[0].carrier = None;
        assert!(prepare(&input).is_ok());
    }
}

fn carrier_input() -> InstalledMissionInput {
    let mut input = input();
    input.source.native.execution_profile_version = "engram.swarm-demo/execution-profile.v7".into();
    input.tasks.truncate(1);
    input.skills.truncate(1);
    input.tasks[0].resources.extend([
        "asset.solar-04.base".into(),
        "mechanism.A1.arm".into(),
        "mechanism.C2.lift".into(),
        "support.carrier-c2".into(),
    ]);
    let skill = &mut input.skills[0];
    skill
        .robot_id
        .clone_from(&input.source.robots[3].worker.robot_id);
    skill.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::LoadedTransport(
            demo::LoadedTransport {
                part_name: "solar-04.base".into(),
                grasp_name: "grasp-0".into(),
                destination_zone: "work-c1".into(),
                ..Default::default()
            },
        )),
    });
    skill.stage = Some(demo::SimulationTaskStage {
        stage_name: "carrier-transport".into(),
        expected_predicate: "simulation.carrier-supported".into(),
        ..Default::default()
    });
    skill.manipulation = Some(demo::SimulationManipulationQualification {
        robot_name: "A1".into(),
        part_name: "solar-04.base".into(),
        ..Default::default()
    });
    skill.carrier = Some(demo::SimulationCarrierQualification {
        carrier_robot_id: input.source.robots[1].worker.robot_id.clone(),
        carrier_name: "C2".into(),
        support_target_name: "carrier-c2".into(),
        fork_sensor_name: "C2.carrier".into(),
        ..Default::default()
    });
    let mut capability = input.source.robots[0].manifest.as_proto().skills[0].clone();
    capability.skill_name = "loaded_transport".into();
    for index in [1, 3] {
        let robot = &mut input.source.robots[index];
        let mut manifest = robot.manifest.as_proto().clone();
        manifest.skills = vec![capability.clone()];
        if index == 1 {
            let mut sensor = manifest.sensor_capabilities[0].clone();
            sensor.capability_id = "C2.carrier".into();
            sensor.modality = "carrier".into();
            manifest.sensor_capabilities.push(sensor);
        }
        robot.manifest = ValidatedRobotManifest::try_from_proto(manifest).unwrap();
        robot.artifact.content_hash = robot.manifest.identity().storage_digest().to_vec();
    }
    input
}

#[test]
fn carrier_preparation_binds_peer_manifest_and_reserves_its_mechanism() {
    let mut input = carrier_input();
    let prepare = |input: &InstalledMissionInput| {
        crate::bootstrap::prepare_installed_native_initialize(
            &input.source.native,
            &input.tasks,
            &input.skills,
            &input.source.robots,
        )
    };
    let prepared = prepare(&input).unwrap();
    let rule = &prepared.skills[0];
    let binding = rule.binding.as_ref().unwrap();
    let carrier = binding.carrier.as_ref().unwrap();
    assert_eq!(binding.robot_id, input.source.robots[3].worker.robot_id);
    assert_eq!(carrier.carrier_manifest_activation_generation, 1);
    assert_eq!(carrier.carrier_manifest_version, "declared-simulation-1");
    assert_eq!(
        carrier.carrier_manifest_sha256,
        input.source.robots[1].artifact.content_hash
    );
    assert!(rule.resources.contains(&"mechanism.C2.lift".into()));
    let peer_id = uuid::Uuid::from_slice(&carrier.carrier_robot_id).unwrap();
    assert!(rule.resources.contains(&format!("robot.{peer_id}")));
    input.skills[0]
        .carrier
        .as_mut()
        .unwrap()
        .carrier_manifest_sha256 = vec![1; 32];
    assert!(prepare(&input).is_err());
    input.skills[0]
        .carrier
        .as_mut()
        .unwrap()
        .carrier_manifest_sha256
        .clear();
    input.skills[0].carrier.as_mut().unwrap().fork_sensor_name = "C1.carrier".into();
    assert!(prepare(&input).is_err());
    input.skills[0].carrier.as_mut().unwrap().fork_sensor_name = "C2.carrier".into();
    input.tasks[0]
        .resources
        .retain(|name| name != "mechanism.C2.lift");
    assert!(prepare(&input).is_err());
}

#[test]
fn carrier_place_and_pickup_do_not_require_a_fictitious_peer_arm_capability() {
    for pickup in [false, true] {
        let mut input = carrier_input();
        let operation = if pickup { "pickup" } else { "place" };
        if !pickup {
            input.skills[0]
                .manipulation
                .as_mut()
                .unwrap()
                .destination_name = "carrier-c2".into();
        }
        input.skills[0].request.as_mut().unwrap().operation = Some(if pickup {
            demo::skill_request::Operation::Pickup(demo::Pickup {
                part_name: "solar-04.base".into(),
                grasp_name: "grasp-0".into(),
            })
        } else {
            demo::skill_request::Operation::Place(demo::Place {
                part_name: "solar-04.base".into(),
                grasp_name: "grasp-0".into(),
                destination_name: "carrier-c2".into(),
            })
        });
        for index in [1, 3] {
            let robot = &mut input.source.robots[index];
            let mut manifest = robot.manifest.as_proto().clone();
            if index == 1 {
                manifest.skills.clear();
            } else {
                manifest.skills[0].skill_name = operation.into();
            }
            robot.manifest = ValidatedRobotManifest::try_from_proto(manifest).unwrap();
            robot.artifact.content_hash = robot.manifest.identity().storage_digest().to_vec();
        }
        let prepare = |input: &InstalledMissionInput| {
            crate::bootstrap::prepare_installed_native_initialize(
                &input.source.native,
                &input.tasks,
                &input.skills,
                &input.source.robots,
            )
        };
        assert!(prepare(&input).is_ok());
        if !pickup {
            input.skills[0]
                .manipulation
                .as_mut()
                .unwrap()
                .destination_name = "wrong-support".into();
            assert!(prepare(&input).is_err());
            input.skills[0]
                .manipulation
                .as_mut()
                .unwrap()
                .destination_name = "carrier-c2".into();
            input.skills[0]
                .manipulation
                .as_mut()
                .unwrap()
                .support_target_name = "carrier-c2".into();
            assert!(prepare(&input).is_err());
            input.skills[0]
                .manipulation
                .as_mut()
                .unwrap()
                .support_target_name
                .clear();
        }
        input.skills[0].stage.as_mut().unwrap().completes_task = true;
        assert!(prepare(&input).is_err());
    }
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
