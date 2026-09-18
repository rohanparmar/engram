//! Actual native reports cross a canonical coordinator generation barrier.
#[path = "../execution_owner/fixture.rs"]
#[allow(dead_code, reason = "shared owned database qualification fixture")]
mod fixture;
#[path = "../execution_owner/gateway.rs"]
#[allow(
    dead_code,
    reason = "shared owned native process qualification fixture"
)]
mod gateway;
use engram_core::demo::{
    self, gateway_frame::Payload, gateway_reply::Result as Reply, ProcessRole,
};
use engram_hub::mission::{
    execution_schema_registrations, mission_schema_registration, AuthenticatedActor,
};
use engram_inspector_api::swarm::{
    driver::{DriverReportSource, NativeMissionDriver},
    gateway::{GatewayBinding, GatewayClient, GatewayCredentials, NativeGatewayClockSource},
    mission::GatewayClockSource,
};
use engram_mission::MissionError;
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;
fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}
#[tokio::test]
#[ignore = "requires owned PostgreSQL and native MuJoCo through generation_run.py"]
#[allow(
    clippy::too_many_lines,
    reason = "one real native and canonical recovery boundary with exact failure and retry evidence"
)]
async fn canonical_generation_admits_original_reports_before_native_activation() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let evidence = std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap();
    let mut f = fixture::Fixture::new();
    let suffix = Uuid::now_v7().simple().to_string();
    let directory = workspace
        .join(".cache/gw")
        .join(format!("g-{}", &suffix[16..]));
    std::fs::write(
        Path::new(&evidence).join("private-runtime.root"),
        directory.to_str().unwrap(),
    )
    .unwrap();
    let native = gateway::Capture::start_script(
        &workspace,
        &directory,
        &json!({"operator":f.definition.operator_actor_id.to_string(),"driver":f.driver.to_string(),"export_client_credentials":true}),
        "tests/swarm/g1/gateway_bridge.py",
    );
    let metadata = &native.hello["metadata"];
    f.boot = Uuid::from_slice(&unhex(native.hello["boot_id"].as_str().unwrap())).unwrap();
    f.definition.scene_sha256 = unhex(metadata["scene_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    f.definition.profile_sha256 = unhex(metadata["physics_profile_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    let private: Value = serde_json::from_slice(
        &std::fs::read(directory.join("native-client.private.json")).unwrap(),
    )
    .unwrap();
    let credentials = |name: &str| GatewayCredentials {
        socket_path: directory.join("gateway.sock"),
        credential_name: name.into(),
        secret: unhex(private["keys"][name].as_str().unwrap())
            .try_into()
            .unwrap(),
        peer_uid: private["peer_uid"].as_u64().unwrap().try_into().unwrap(),
    };
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut profile = f
        .execution_profile_for_skill(
            &url,
            demo::SkillRequest {
                operation: Some(demo::skill_request::Operation::Navigate(demo::Navigate {
                    destination_zone: "work-c1".into(),
                })),
            },
        )
        .await;
    profile.skills[0].target_pose = Some(demo::Pose {
        x_m: 1.0,
        y_m: -2.0,
        qw: 1.0,
        ..Default::default()
    });
    profile.skills[0].binding_sha256.clear();
    profile.skills[0].binding_sha256 = Sha256::digest(profile.skills[0].encode_to_vec()).to_vec();
    let s = &f.definition.scope;
    let mission = s.mission_id;
    let robot = f.definition.robot_ids[0];
    let scope = demo::Scope {
        tenant_id: s.tenant_id.as_bytes().to_vec(),
        site_id: s.site_id.as_bytes().to_vec(),
        mission_id: mission.as_bytes().to_vec(),
        run_id: s.run_id.as_bytes().to_vec(),
        purpose: s.purpose.clone(),
    };
    let mut resources = f.definition.tasks[0].resources.clone();
    resources.extend(["task.park-first".into(), format!("robot.{robot}")]);
    resources.sort();
    let config = demo::GatewayInitialize {
        execution_profile_version: String::new(),
        mechanisms_profile_sha256: vec![],
        scope: Some(scope.clone()),
        run_epoch: 1,
        scene_sha256: profile.scene_sha256.clone(),
        source_profile_sha256: profile.physics_profile_sha256.clone(),
        model_sha256: unhex(metadata["model_sha256"].as_str().unwrap()),
        static_scene_sha256: unhex(metadata["static_scene_sha256"].as_str().unwrap()),
        static_scene_mjcf: std::fs::read(directory.join("scene.xml")).unwrap(),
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
    let (mut operator, _) = GatewayClient::connect(&credentials("operator"))
        .await
        .unwrap();
    for (name, bytes) in [
        ("native-configuration.pb", config.encode_to_vec()),
        ("execution-profile.pb", profile.encode_to_vec()),
        (
            "synthetic-policy.pb",
            f.cedar_policy(&profile).encode_to_vec(),
        ),
    ] {
        std::fs::write(Path::new(&evidence).join(name), bytes).unwrap();
    }
    let initialized = operator
        .request(Payload::Initialize(config.clone()))
        .await
        .unwrap();
    let Some(Reply::Ready(ready)) = initialized.result else {
        panic!("native initialization failed");
    };
    assert!(!initialized.status.unwrap().dispatch_fault);
    let clock = Arc::new(NativeGatewayClockSource::new(
        credentials("driver"),
        GatewayBinding {
            boot_id: f.boot,
            scope: scope.clone(),
            run_epoch: 1,
            configuration_sha256: ready.configuration_sha256.try_into().unwrap(),
            dt_numerator: 1,
            dt_denominator: 500,
        },
        robot,
    ));
    let mut registry = vec![
        mission_schema_registration(),
        engram_core::event::action_outcome_schema_registration(),
    ];
    registry.extend(execution_schema_registrations());
    let mut store = f.open(&url, Box::leak(registry.into_boxed_slice())).await;
    let actor = f.actor(ProcessRole::Operator);
    store.create(&actor, &f.definition, "create").await.unwrap();
    store
        .configure_execution(&actor, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(
            &f.actor(ProcessRole::Supervisor),
            &f.intent("assignment", true),
        )
        .await
        .unwrap();
    let owner = Arc::new(Mutex::new(store));
    let journal = directory.join("delivery");
    std::fs::create_dir(&journal).unwrap();
    std::fs::set_permissions(&journal, std::fs::Permissions::from_mode(0o700)).unwrap();
    let open_delivery = |generation| {
        NativeMissionDriver::open(
            GatewayBinding {
                boot_id: f.boot,
                scope: scope.clone(),
                run_epoch: 1,
                configuration_sha256: Sha256::digest(config.encode_to_vec()).into(),
                dt_numerator: 1,
                dt_denominator: 500,
            },
            credentials("operator"),
            credentials("driver"),
            engram_hub::mission::AuthenticatedActor::from_authenticated_session(
                s.tenant_id,
                s.site_id,
                s.purpose.clone(),
                f.driver,
                ProcessRole::Driver,
                generation,
            )
            .unwrap(),
            DriverReportSource {
                actor_id: f.driver,
                signing_key: ed25519_dalek::SigningKey::from_bytes(&[2; 32]),
                key_validity: engram_core::signature::KeyValidity::new(
                    1_700_000_000,
                    0,
                    2_100_000_000,
                    0,
                )
                .unwrap(),
            },
            &journal,
        )
    };
    let mut delivery = open_delivery(1).unwrap();
    assert!(
        open_delivery(1).is_err(),
        "a second driver cannot own the same delivery journal"
    );
    let intent = demo::WorkerIntent {
        schema_version: "engram.swarm-demo/intent.v1".into(),
        mission_id: mission.as_bytes().to_vec(),
        idempotency_key: "generation-original".into(),
        expected_revisions: vec![
            demo::AggregateRevision {
                aggregate: "task.park-first".into(),
                revision: 2,
            },
            demo::AggregateRevision {
                aggregate: format!("robot.{robot}"),
                revision: 2,
            },
        ],
        operation: Some(demo::worker_intent::Operation::Skill(demo::SkillIntent {
            task_name: "park-first".into(),
            robot_id: robot.as_bytes().to_vec(),
            request: profile.skills[0].request.clone(),
            stage_name: String::new(),
        })),
    };
    let receipt = owner
        .lock()
        .await
        .request_skill(
            &f.actor(ProcessRole::Worker),
            &intent,
            &clock.sample().await.unwrap().session,
        )
        .await
        .unwrap();
    assert!(!receipt.execution_id.is_empty());
    // Actual owned-database write refusal loses canonical admission after
    // native acceptance. The exact original signed report remains journaled.
    admin
        .batch_execute("REVOKE INSERT ON engram.swarm_execution_reports FROM engram_app")
        .await
        .unwrap();
    assert!(delivery.poll(&mut *owner.lock().await).await.is_err());
    let transition = demo::GatewayGenerationTransition {
        transition_id: Uuid::now_v7().as_bytes().to_vec(),
        configuration_sha256: Sha256::digest(config.encode_to_vec()).to_vec(),
        expected_generation: 1,
        next_generation: 2,
        phase: demo::GatewayGenerationPhase::Begin as i32,
        reconciled: vec![],
    };
    let begun = operator
        .request(Payload::GenerationTransition(transition.clone()))
        .await
        .unwrap();
    let Some(Reply::Generation(begun)) = begun.result else {
        panic!("begin refused");
    };
    assert!(begun.dispatch_blocked);
    assert_eq!(begun.required_reconciliation.len(), 1);
    assert_eq!(
        begun.required_reconciliation[0].execution_id,
        receipt.execution_id
    );
    owner
        .lock()
        .await
        .replace_supervisor(
            &f.actor(ProcessRole::Operator),
            mission,
            f.definition.supervisor_actor_id,
            "generation-replace",
        )
        .await
        .unwrap();
    assert_eq!(
        delivery
            .reconcile_generation(&mut *owner.lock().await, &transition)
            .await
            .unwrap_err(),
        MissionError::StaleGeneration
    );
    drop(delivery);
    let mut delivery = open_delivery(2).unwrap();
    assert_eq!(
        delivery
            .reconcile_generation(&mut *owner.lock().await, &transition)
            .await
            .unwrap_err(),
        MissionError::Database
    );
    for invalid in [
        demo::GatewayGenerationTransition {
            next_generation: 3,
            ..transition.clone()
        },
        demo::GatewayGenerationTransition {
            configuration_sha256: vec![0; 32],
            ..transition.clone()
        },
        demo::GatewayGenerationTransition {
            phase: demo::GatewayGenerationPhase::Activate as i32,
            ..transition.clone()
        },
    ] {
        assert_eq!(
            delivery
                .reconcile_generation(&mut *owner.lock().await, &invalid)
                .await
                .unwrap_err(),
            MissionError::InvalidArgument
        );
    }
    let reply = operator
        .request(Payload::GenerationTransition(transition.clone()))
        .await
        .unwrap();
    let Some(Reply::Generation(pending)) = reply.result else {
        panic!("pending unavailable");
    };
    assert_eq!(pending.current_generation, 1);
    assert!(pending.dispatch_blocked);
    admin
        .batch_execute("GRANT INSERT ON engram.swarm_execution_reports TO engram_app")
        .await
        .unwrap();
    let activated = delivery
        .reconcile_generation(&mut *owner.lock().await, &transition)
        .await
        .unwrap();
    assert_eq!(activated.current_generation, 2);
    assert!(!activated.dispatch_blocked);
    let repeat = delivery
        .reconcile_generation(&mut *owner.lock().await, &transition)
        .await
        .unwrap();
    assert_eq!(repeat.current_generation, 2);
    assert!(!repeat.dispatch_blocked);
    let driver_work = owner
        .lock()
        .await
        .read_driver_work(
            &AuthenticatedActor::from_authenticated_session(
                s.tenant_id,
                s.site_id,
                s.purpose.clone(),
                f.driver,
                ProcessRole::Driver,
                2,
            )
            .unwrap(),
            mission,
            0,
            16,
        )
        .await
        .unwrap();
    assert_eq!(driver_work.items.len(), 1);
    assert_eq!(
        driver_work.items[0].execution_id.as_bytes(),
        receipt.execution_id.as_slice()
    );
    assert!(driver_work.items[0].last_report_cursor > 0);
    let later = demo::GatewayGenerationTransition {
        transition_id: Uuid::now_v7().as_bytes().to_vec(),
        expected_generation: 2,
        next_generation: 3,
        ..transition.clone()
    };
    let (mut operator, _) = GatewayClient::connect(&credentials("operator"))
        .await
        .unwrap();
    let later_reply = operator
        .request(Payload::GenerationTransition(later))
        .await
        .unwrap();
    assert!(
        matches!(later_reply.result,Some(Reply::Generation(state)) if state.current_generation==2 && state.dispatch_blocked)
    );
    owner
        .lock()
        .await
        .replace_supervisor(
            &AuthenticatedActor::from_authenticated_session(
                s.tenant_id,
                s.site_id,
                s.purpose.clone(),
                f.definition.operator_actor_id,
                ProcessRole::Operator,
                2,
            )
            .unwrap(),
            mission,
            f.definition.supervisor_actor_id,
            "generation-replace-again",
        )
        .await
        .unwrap();
    assert_eq!(
        delivery
            .reconcile_generation(&mut *owner.lock().await, &transition)
            .await
            .unwrap_err(),
        MissionError::StaleGeneration
    );
    let retained = operator
        .request(Payload::GenerationTransition(transition))
        .await
        .unwrap();
    assert!(
        matches!(retained.result,Some(Reply::Generation(state)) if state.current_generation==2 && state.dispatch_blocked)
    );
    std::fs::write(
        Path::new(&evidence).join("generation-activated.pb"),
        activated.encode_to_vec(),
    )
    .unwrap();
    std::fs::write(
        Path::new(&evidence).join("generation-original-receipt.pb"),
        receipt.encode_to_vec(),
    )
    .unwrap();
    drop(delivery);
    drop(native);
}
