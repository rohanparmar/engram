use crate::{authored_g1, bootstrap, candidate, provision};
use base64::Engine as _;
use engram_core::{demo, proto};
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn bytes(hex: &str) -> Vec<u8> {
    hex.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn native_input() -> bootstrap::G1BootstrapInput {
    let mut input = candidate::input();
    let visuals: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../demo/swarm/robots/g1-visuals.json"))
            .unwrap();
    input.native.scene_sha256 =
        bytes("9ea05ab8312c2a79331cda81829a39f7ca24b828c60160b47c0ed3c319476bc3");
    input.native.source_profile_sha256 = bytes(visuals["source_profile_sha256"].as_str().unwrap());
    input.native.model_sha256 = bytes(visuals["source_model_sha256"].as_str().unwrap());
    input.native.static_scene_mjcf =
        include_bytes!("../../../demo/swarm/assets/authored-worksite-v1/scene.xml").to_vec();
    input.native.static_scene_sha256 = Sha256::digest(&input.native.static_scene_mjcf).to_vec();
    input
}

fn authored_input() -> bootstrap::G1BootstrapInput {
    let mut input = native_input();
    let workers = input
        .robots
        .iter()
        .map(|r| r.worker.clone())
        .collect::<Vec<_>>();
    let material = authored_g1::authored_c1_navigate(
        &input.native,
        &workers,
        Uuid::now_v7(),
        input.not_before,
    )
    .unwrap();
    for (robot, (manifest, artifact)) in input.robots.iter_mut().zip(material.manifests) {
        robot.manifest = manifest;
        robot.artifact = artifact;
    }
    input.task = material.task;
    input.skill = material.skill;
    input.goal_preimage = material.goal_preimage;
    input.verification = material.verification;
    input.design_preimage =
        include_bytes!("../../../demo/swarm/cad/design-v1/export/manifest.json").to_vec();
    input
}

#[test]
fn authored_material_uses_exact_sources_and_only_implemented_capabilities() {
    let input = native_input();
    let workers = input
        .robots
        .iter()
        .map(|r| r.worker.clone())
        .collect::<Vec<_>>();
    let procedure = Uuid::now_v7();
    let issued_at = input.not_before;
    let material =
        authored_g1::authored_c1_navigate(&input.native, &workers, procedure, issued_at).unwrap();
    assert_eq!(material.manifests.len(), 7);
    let visuals: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../demo/swarm/robots/g1-visuals.json"))
            .unwrap();
    let bodies = visuals["geometries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|geometry| geometry["body_name"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(material.skill.robot_id, input.native.robots[0].robot_id);
    assert_eq!(material.task.resources, ["zone.work-c1"]);
    assert_eq!(material.skill.max_duration_ticks, 5000);
    assert_eq!(material.skill.max_speed_m_s.to_bits(), 0.65_f64.to_bits());
    assert_eq!(
        material.skill.target_pose.as_ref().unwrap().x_m.to_bits(),
        1.0_f64.to_bits()
    );
    assert_eq!(
        material.skill.target_pose.as_ref().unwrap().y_m.to_bits(),
        (-2.0_f64).to_bits()
    );
    assert_eq!(material.verification.stopped_duration_ticks, 100);
    assert_eq!(material.verification.max_observation_age_ticks, 50);
    assert_eq!(
        material.verification.max_position_uncertainty_m.to_bits(),
        0.02_f64.to_bits()
    );
    assert_eq!(
        material.verification.verifier_profile_sha256,
        Sha256::digest(&material.verification_preimage).to_vec()
    );
    for ((manifest, artifact), preimage) in material
        .manifests
        .iter()
        .zip(&material.declaration_preimages)
    {
        assert_eq!(
            manifest.as_proto().content_hash,
            Sha256::digest(preimage).to_vec()
        );
        assert_eq!(artifact.content_hash, manifest.identity().storage_digest());
        assert!(manifest.as_proto().signature.is_none());
        assert_eq!(manifest.as_proto().issued_at, Some(issued_at));
        assert_eq!(manifest.capabilities().sensors().len(), 4);
        let selected = manifest.as_proto().robot_id == material.skill.robot_id;
        assert_eq!(
            manifest.capabilities().skills().len(),
            usize::from(selected)
        );
        assert!(manifest
            .as_proto()
            .coordinate_frames
            .iter()
            .all(|frame| frame.transform_from_parent.is_none()));
        assert!(manifest
            .as_proto()
            .coordinate_frames
            .iter()
            .all(|frame| frame.frame_id == "world" || bodies.contains(frame.frame_id.as_str())));
        assert!(manifest.as_proto().local_model_capabilities.is_empty());
        assert!(
            !manifest
                .as_proto()
                .network_capabilities
                .as_ref()
                .unwrap()
                .public_cloud_available
        );
        assert!(manifest
            .capabilities()
            .skills()
            .iter()
            .all(|skill| skill.certificate_id.is_empty() && skill.skill_name == "navigate"));
    }
    assert!(material
        .skill
        .procedure
        .as_ref()
        .unwrap()
        .content_hash
        .is_empty());
    assert_eq!(
        material.skill.procedure.as_ref().unwrap().procedure_id,
        procedure.as_bytes()
    );
    assert_eq!(
        material.skill.procedure.as_ref().unwrap().skill_slots[0].kind,
        proto::SkillSlotKind::Effector as i32
    );
}

#[test]
fn authored_inputs_refuse_different_native_tuple_and_roster() {
    let mut input = native_input();
    let mut workers = input
        .robots
        .iter()
        .map(|r| r.worker.clone())
        .collect::<Vec<_>>();
    let id = Uuid::now_v7();
    let now = input.not_before;
    assert!(authored_g1::authored_c1_navigate(
        &input.native,
        &workers,
        id,
        prost_types::Timestamp { nanos: -1, ..now }
    )
    .is_err());
    input.native.source_profile_sha256[0] ^= 1;
    assert!(authored_g1::authored_c1_navigate(&input.native, &workers, id, now).is_err());
    input.native.source_profile_sha256[0] ^= 1;
    input.native.static_scene_mjcf.push(b' ');
    assert!(authored_g1::authored_c1_navigate(&input.native, &workers, id, now).is_err());
    input.native.static_scene_mjcf.pop();
    workers[1].robot_id = workers[0].robot_id.clone();
    assert!(authored_g1::authored_c1_navigate(&input.native, &workers, id, now).is_err());
    workers[1] = input.robots[1].worker.clone();
    input.native.robots[2].robot_name = "C1".into();
    assert!(authored_g1::authored_c1_navigate(&input.native, &workers, id, now).is_err());
}

#[test]
fn native_preparation_has_no_boot_input_and_matches_final_candidate_bytes() {
    let mut input = authored_input();
    let prepared = bootstrap::prepare_native_initialize(
        &input.native,
        &input.task,
        &input.skill,
        &input.robots,
    )
    .unwrap();
    assert!(bootstrap::prepare_native_initialize(
        &prepared,
        &input.task,
        &input.skill,
        &input.robots
    )
    .is_err());
    assert!(input.native.skills.is_empty());
    let candidate = bootstrap::G1BootstrapCandidate::build(&input).unwrap();
    assert_eq!(
        prepared.encode_to_vec(),
        candidate.native_initialize().encode_to_vec()
    );
    assert_eq!(
        prepared.skills[0].binding,
        Some(candidate.execution_profile().skills[0].clone())
    );
    // Another supplied boot changes the owner candidate, never native bytes.
    input.boot_id = Uuid::now_v7();
    let another = bootstrap::G1BootstrapCandidate::build(&input).unwrap();
    assert_ne!(
        another.execution_profile().gateway_boot_id,
        candidate.execution_profile().gateway_boot_id
    );
    assert_eq!(
        prepared.encode_to_vec(),
        another.native_initialize().encode_to_vec()
    );
    assert!(matches!(
        prepared.skills[0]
            .binding
            .as_ref()
            .unwrap()
            .request
            .as_ref()
            .unwrap()
            .operation,
        Some(demo::skill_request::Operation::Navigate(_))
    ));
}

fn actual_native_boot(
    input: &bootstrap::G1BootstrapInput,
    prepared: &demo::GatewayInitialize,
) -> Uuid {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let material = serde_json::to_vec(&serde_json::json!({
        "initialize":base64::engine::general_purpose::STANDARD.encode(prepared.encode_to_vec()),
        "operator":input.operator_actor_id,"driver":input.driver.actor_id,
    }))
    .unwrap();
    let output = crate::cold_process::run(
        &crate::cold_process::directory(),
        &material,
        std::process::Command::new(root.join(".venv/bin/python"))
            .args(["-B", "tests/swarm/bootstrap/native_probe.py"])
            .current_dir(&root)
            .env(
                "PYTHONPATH",
                format!(
                    "{}:{}:{}",
                    root.display(),
                    root.join("python").display(),
                    root.join("gen/python").display()
                ),
            ),
        std::time::Duration::from_secs(15),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "native probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let observed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        bytes(observed["configuration_sha256"].as_str().unwrap()),
        Sha256::digest(prepared.encode_to_vec()).to_vec()
    );
    assert_eq!(
        observed["sensor_names"],
        serde_json::json!([
            "C1.odometry",
            "C1.proximity.front-left",
            "C1.proximity.front",
            "C1.proximity.front-right"
        ])
    );
    if let Ok(evidence) = std::env::var("ENGRAM_SWARM_EVIDENCE_DIR") {
        let evidence = root.join(evidence);
        std::fs::write(
            evidence.join("authored-native-initialize.pb"),
            prepared.encode_to_vec(),
        )
        .unwrap();
        std::fs::write(evidence.join("authored-native-read.json"), &output.stdout).unwrap();
    }
    println!(
        "authored native authenticated read: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    Uuid::parse_str(observed["boot_id"].as_str().unwrap()).unwrap()
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and the pinned native interpreter"]
async fn authored_bytes_initialize_real_native_boot_then_provision_without_policy_activation() {
    let mut input = authored_input();
    let prepared = bootstrap::prepare_native_initialize(
        &input.native,
        &input.task,
        &input.skill,
        &input.robots,
    )
    .unwrap();
    // The native process is initialized first and obtains its own real boot.
    // It ends after its authenticated read; this is setup proof, not dispatch.
    input.boot_id = actual_native_boot(&input, &prepared);
    let candidate = bootstrap::G1BootstrapCandidate::build(&input).unwrap();
    assert_eq!(
        prepared.encode_to_vec(),
        candidate.native_initialize().encode_to_vec()
    );
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin =
        provision::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let registry = provision::registry();
    let mut first = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    assert_eq!(first.registrations.len(), 7);
    let snapshot = first
        .store
        .read(
            &provision::operator(&candidate),
            candidate.definition().scope.mission_id,
        )
        .await
        .unwrap();
    assert!(snapshot.tasks.values().all(|task| task.robot_id.is_none()));
    assert_eq!(snapshot.mission_sequence, 2);
    drop(first);
    let second = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    assert!(second
        .registrations
        .iter()
        .all(|r| r.application == engram_hub::robots::RegistrationApplication::Idempotent));
    let row=admin.query_one("SELECT (SELECT count(*) FROM engram.swarm_execution_policies WHERE tenant_id=$1), (SELECT count(*) FROM engram.swarm_execution_requests WHERE tenant_id=$1), (SELECT count(*) FROM engram.robot_manifest_versions WHERE tenant_id=$1 AND integrity_verified)",&[&candidate.definition().scope.tenant_id]).await.unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i64>(2)
        ),
        (0, 0, 0)
    );
}
