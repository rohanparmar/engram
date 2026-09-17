//! Actual native lift, production delivery/collector and owned `PostgreSQL` Outcome.
#[path = "../execution_owner/fixture.rs"]
#[allow(dead_code, reason = "shared real database fixture")]
mod fixture;
#[path = "../execution_owner/gateway.rs"]
#[allow(dead_code, reason = "shared real native process fixture")]
mod gateway;
use engram_core::{
    demo::{self, ProcessRole},
    proto,
};
use engram_hub::mission::{
    execution_schema_registrations, lift_execution_schema_registrations,
    mission_schema_registration, GatewaySession,
};
use engram_inspector_api::swarm::{
    driver::{DriverReportSource, NativeMissionDriver, NativeOdometryCollector, OdometrySource},
    gateway::{GatewayBinding, GatewayClient, GatewayCredentials},
};
use engram_mission::MissionError;
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{os::unix::fs::PermissionsExt, path::Path, time::Duration};
use uuid::Uuid;
fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
fn private(path: &Path) {
    std::fs::create_dir(path).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
}
fn source(actor_id: Uuid, seed: u8) -> DriverReportSource {
    DriverReportSource {
        actor_id,
        signing_key: ed25519_dalek::SigningKey::from_bytes(&[seed; 32]),
        key_validity: engram_core::signature::KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0)
            .unwrap(),
    }
}

#[tokio::test]
#[ignore = "requires explicitly owned PostgreSQL and native MuJoCo"]
#[allow(
    clippy::too_many_lines,
    reason = "one public owner to native joint evidence and canonical Outcome scenario"
)]
async fn native_named_lift_proves_joint_effect_with_original_delivery_identity() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let evidence = Path::new(&std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap()).join("native");
    std::fs::create_dir_all(&evidence).unwrap();
    let mut f = fixture::Fixture::new();
    f.definition.tasks[0].resources = vec!["mechanism.C1.lift".into()];
    let directory = workspace.join(".cache/gw").join(format!(
        "lift-{}",
        &Uuid::now_v7().simple().to_string()[16..]
    ));
    let mut native = gateway::Capture::start(
        &workspace,
        &directory,
        &json!({"operator":f.definition.operator_actor_id.to_string(),"driver":f.driver.to_string(),"mechanisms":true,"export_client_credentials":true}),
    );
    let metadata = native.hello["metadata"].clone();
    f.boot = Uuid::from_slice(&unhex(native.hello["boot_id"].as_str().unwrap())).unwrap();
    f.definition.scene_sha256 = unhex(metadata["scene_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    f.definition.profile_sha256 = unhex(metadata["profile_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let request = demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Lift(demo::Lift {
            target_name: "travel".into(),
        })),
    };
    let profile = f.execution_profile_for_skill(&url, request).await;
    let robot = f.definition.robot_ids[0];
    let mission = f.definition.scope.mission_id;
    let mut resources = f.definition.tasks[0].resources.clone();
    resources.extend(["task.park-first".into(), format!("robot.{robot}")]);
    resources.sort();
    let s = &f.definition.scope;
    let config = demo::GatewayInitialize {
        execution_profile_version: String::new(),
        scope: Some(demo::Scope {
            tenant_id: s.tenant_id.as_bytes().to_vec(),
            site_id: s.site_id.as_bytes().to_vec(),
            mission_id: mission.as_bytes().to_vec(),
            run_id: s.run_id.as_bytes().to_vec(),
            purpose: s.purpose.clone(),
        }),
        run_epoch: 1,
        scene_sha256: profile.scene_sha256.clone(),
        source_profile_sha256: profile.physics_profile_sha256.clone(),
        model_sha256: unhex(metadata["model_sha256"].as_str().unwrap()),
        static_scene_sha256: profile.scene_sha256.clone(),
        static_scene_mjcf: std::fs::read(directory.join("scene.xml")).unwrap(),
        mechanisms_profile_sha256: unhex(metadata["mechanisms_sha256"].as_str().unwrap()),
        coordinator_generation: 1,
        policy_epoch: 1,
        robots: ["C1", "C2", "C3", "A1", "L1", "I1", "S1"]
            .into_iter()
            .map(|name| demo::GatewayRobotBinding {
                robot_id: if name == "C1" { robot } else { Uuid::now_v7() }
                    .as_bytes()
                    .to_vec(),
                robot_name: name.into(),
                assignment_fence: 1,
            })
            .collect(),
        skills: vec![demo::GatewaySkillBinding {
            binding: Some(profile.skills[0].clone()),
            resources,
        }],
        max_lease_duration_ns: profile.max_lease_duration_ns,
    };
    let config_path = directory.join("configuration.pb");
    std::fs::write(&config_path, config.encode_to_vec()).unwrap();
    assert_eq!(
        native.request("initialize", Some(&config_path))["ready"],
        true
    );
    let mut registry = vec![
        mission_schema_registration(),
        engram_core::event::action_outcome_schema_registration(),
    ];
    registry.extend(execution_schema_registrations());
    registry.extend(lift_execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let verifying_actor = f.actor(ProcessRole::Verifier);
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    let mut legacy = profile.clone();
    legacy.schema_version = "engram.swarm-demo/execution-profile.v1".into();
    assert_eq!(
        store
            .configure_execution(&operator, mission, &legacy, "legacy-refuses-lift")
            .await,
        Err(MissionError::InvalidArgument)
    );
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let material: Value = serde_json::from_slice(
        &std::fs::read(directory.join("native-client.private.json")).unwrap(),
    )
    .unwrap();
    let credentials = |name: &str| GatewayCredentials {
        socket_path: directory.join("gateway.sock"),
        credential_name: name.into(),
        secret: unhex(material["keys"][name].as_str().unwrap())
            .try_into()
            .unwrap(),
        peer_uid: material["peer_uid"].as_u64().unwrap().try_into().unwrap(),
    };
    let binding = || GatewayBinding {
        boot_id: f.boot,
        scope: config.scope.clone().unwrap(),
        run_epoch: 1,
        configuration_sha256: Sha256::digest(config.encode_to_vec()).into(),
        dt_numerator: 1,
        dt_denominator: 500,
    };
    let (mut client, _) = GatewayClient::connect(&credentials("driver"))
        .await
        .unwrap();
    let clock = client.sample_session(&binding(), robot).await.unwrap();
    let mut intent = f.intent("lift", false);
    if let Some(demo::worker_intent::Operation::Skill(skill)) = &mut intent.operation {
        skill.request.clone_from(&profile.skills[0].request);
    }
    let receipt = store
        .request_skill(&f.actor(ProcessRole::Worker), &intent, &clock)
        .await
        .unwrap();
    fixture::require_execution(&admin, s.tenant_id, &receipt).await;
    let execution = Uuid::from_slice(&receipt.execution_id).unwrap();
    assert_eq!(
        store
            .request_skill(&f.actor(ProcessRole::Worker), &intent, &clock)
            .await
            .unwrap(),
        receipt
    );
    let clock = client.sample_session(&binding(), robot).await.unwrap();
    let command = store
        .dispatch_command(&f.actor(ProcessRole::Driver), mission, execution, &clock)
        .await
        .unwrap();
    let path = directory.join("command.pb");
    std::fs::write(&path, command.encode_to_vec()).unwrap();
    assert_eq!(native.request("lose-ack", Some(&path))["lost_ack"], true);
    let reports_dir = directory.join("reports-delivery");
    private(&reports_dir);
    let mut reports = NativeMissionDriver::open(
        binding(),
        credentials("operator"),
        credentials("driver"),
        f.actor(ProcessRole::Driver),
        source(f.driver, 2),
        &reports_dir,
    )
    .unwrap();
    let dispatched = reports.poll(&mut store).await.unwrap();
    assert!(dispatched.dispatched.is_empty());
    assert!(dispatched.admitted_reports > 0);
    // Reopen delivery and reconcile the original accepted ID; no second dispatch.
    drop(reports);
    let mut reports = NativeMissionDriver::open(
        binding(),
        credentials("operator"),
        credentials("driver"),
        f.actor(ProcessRole::Driver),
        source(f.driver, 2),
        &reports_dir,
    )
    .unwrap();
    assert!(reports
        .poll(&mut store)
        .await
        .unwrap()
        .dispatched
        .is_empty());
    assert_eq!(
        native.request("wait-terminal", Some(&path))["phase"],
        "ADAPTER_PHASE_COMPLETED"
    );
    reports.poll(&mut store).await.unwrap();
    let journal = directory.join("joints");
    private(&journal);
    let open = || {
        NativeOdometryCollector::open_joints(
            binding(),
            credentials("driver"),
            vec![OdometrySource {
                robot_id: robot,
                sensor_name: "C1.lift.joints".into(),
                actor: f.sensor_actor(),
                source: source(f.sensor, 3),
            }],
            &journal,
        )
    };
    let mut collector = open().unwrap();
    let mut window = collector
        .poll(&mut store, robot, execution, &directory)
        .await
        .unwrap();
    for _ in 0..20 {
        window = collector
            .poll(&mut store, robot, execution, &directory)
            .await
            .unwrap();
    }
    let before = store.read(&operator, mission).await.unwrap();
    assert!(before.resources.values().all(|r| r.owner.is_some()));
    for (key, ids) in [
        ("missing", vec![]),
        ("short", vec![*window.observation_ids.last().unwrap()]),
    ] {
        assert_eq!(
            store
                .verify_execution(
                    &verifying_actor,
                    mission,
                    execution,
                    &ids,
                    &window.session,
                    &directory,
                    key
                )
                .await
                .unwrap()
                .verdict,
            demo::EffectVerdict::Unknown as i32
        );
    }
    let captured_clock = native.request("clock", None);
    let aged_session = GatewaySession::from_authenticated_driver(
        f.boot,
        1,
        captured_clock["monotonic_ns"].as_u64().unwrap() + 1_000_000_000,
        captured_clock["tick"].as_u64().unwrap() + 251,
        false,
    )
    .unwrap();
    assert_eq!(
        store
            .verify_execution(
                &verifying_actor,
                mission,
                execution,
                &window.observation_ids,
                &aged_session,
                &directory,
                "aged_session"
            )
            .await
            .unwrap()
            .verdict,
        demo::EffectVerdict::Unknown as i32
    );
    // Authenticated fixture injects a wrong joint name into otherwise captured
    // fresh native sensor values; these are negative evidence, not native originals.
    let (mut client, _) = GatewayClient::connect(&credentials("driver"))
        .await
        .unwrap();
    let mut wrong_ids = vec![];
    let mut wrong_clock = None;
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(40)).await;
        let (clock, samples) = client.sample_observations(&binding(), robot).await.unwrap();
        let mut sample = samples
            .into_iter()
            .find(|s| s.sensor_name == "C1.lift.joints")
            .unwrap();
        if let Some(demo::robot_observation::Reading::Joints(j)) = &mut sample.reading {
            j.joint_names[0] = "C2.lift.z".into();
        }
        sample.evidence_sha256.clear();
        let raw = sample.encode_to_vec();
        sample.evidence_sha256 = Sha256::digest(&raw).to_vec();
        std::fs::write(
            directory
                .join("evidence")
                .join(format!("{}.pb", fixture::hex(&sample.evidence_sha256))),
            raw,
        )
        .unwrap();
        store
            .admit_observation(
                &f.sensor_actor(),
                mission,
                &f.signed_observation(&sample, &registry),
                &directory,
            )
            .await
            .unwrap();
        wrong_ids.push(Uuid::from_slice(&sample.observation_id).unwrap());
        wrong_clock = Some(clock);
    }
    assert_eq!(
        store
            .verify_execution(
                &verifying_actor,
                mission,
                execution,
                &wrong_ids,
                wrong_clock.as_ref().unwrap(),
                &directory,
                "wrong-joint"
            )
            .await
            .unwrap()
            .verdict,
        demo::EffectVerdict::Unknown as i32
    );
    drop(collector);
    let mut collector = open().unwrap();
    for _ in 0..20 {
        window = collector
            .poll(&mut store, robot, execution, &directory)
            .await
            .unwrap();
    }
    let result = store
        .verify_execution(
            &verifying_actor,
            mission,
            execution,
            &window.observation_ids,
            &window.session,
            &directory,
            "result",
        )
        .await
        .unwrap();
    assert_eq!(result.verdict, demo::EffectVerdict::Verified as i32);
    assert_eq!(result.predicate, "simulation.lift-at-detent-stopped");
    let snapshot = store.read(&operator, mission).await.unwrap();
    assert!(snapshot.resources.values().all(|r| r.owner.is_none()));
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), snapshot);
    let row = admin
        .query_one(
            "SELECT parameters,expected_effects FROM engram.action_proposals WHERE tenant_id=$1",
            &[&s.tenant_id],
        )
        .await
        .unwrap();
    let parameters: Value = row.get(0);
    let expected: Value = row.get(1);
    assert_eq!(
        parameters,
        json!({"target_name":"travel","joint_name":"C1.lift.z","target_position_m":0.25})
    );
    assert_eq!(
        expected[0]["effect_type"],
        "simulation.lift-at-detent-stopped"
    );
    std::fs::write(evidence.join("result.json"),serde_json::to_vec_pretty(&json!({"transport":"authenticated Unix socket","execution_id":execution,"result":result.verdict,"predicate":result.predicate,"observations":window.observation_ids.len(),"parameters":parameters,"expected_effects":expected})).unwrap()).unwrap();
    for name in ["execution-profile", "cedar-policy", "verification"] {
        let raw = match name {
            "execution-profile" => profile.encode_to_vec(),
            "cedar-policy" => f.cedar_policy(&profile).encode_to_vec(),
            _ => result.encode_to_vec(),
        };
        std::fs::write(evidence.join(format!("{name}.pb")), raw).unwrap();
    }
    let canonical = evidence.join("canonical");
    std::fs::create_dir(&canonical).unwrap();
    for row in admin
        .query(
            "SELECT protobuf FROM engram.event_admission_records WHERE tenant_id=$1",
            &[&s.tenant_id],
        )
        .await
        .unwrap()
    {
        let raw: Vec<u8> = row.get(0);
        let event = proto::EventEnvelope::decode(raw.as_slice()).unwrap();
        std::fs::write(
            canonical.join(format!("{}.pb", fixture::hex(&event.event_id))),
            raw,
        )
        .unwrap();
    }
    drop(native);
}
