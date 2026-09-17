//! Real HTTP, `PostgreSQL` and native status; explicit synthetic source/policy.

#[path = "../execution_owner/fixture.rs"]
#[allow(dead_code, reason = "shared owned database qualification fixture")]
mod fixture;
#[path = "../execution_owner/gateway.rs"]
#[allow(
    dead_code,
    reason = "shared owned native process qualification fixture"
)]
mod gateway;

#[path = "driver_quota.rs"]
mod quota;

use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use engram_core::demo::{
    self, gateway_frame::Payload, gateway_reply::Result as Reply, ProcessRole,
};
use engram_hub::mission::{execution_schema_registrations, mission_schema_registration};
use engram_inspector_api::swarm::{
    driver::{DriverReportSource, NativeMissionDriver},
    gateway::{GatewayBinding, GatewayClient, GatewayCredentials, NativeGatewayClockSource},
    mission::{
        router, GatewayClockSource, MissionApiConfig, MissionApiState, MissionSessionConfig,
    },
};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Mutex;
use uuid::Uuid;

const TOKEN: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}

async fn request(address: SocketAddr, mission: Uuid, key: &str, body: &Value) -> (u16, Value) {
    let body = body.to_string();
    let request = format!("POST /v0/swarm/missions/{mission}/skills:request HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nAuthorization: Bearer {TOKEN}\r\nIdempotency-Key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    tokio::time::timeout(Duration::from_secs(5), async {
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        (
            headers.split_whitespace().nth(1).unwrap().parse().unwrap(),
            serde_json::from_str(body).unwrap(),
        )
    })
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and native MuJoCo through run.py --http"]
#[allow(
    clippy::too_many_lines,
    reason = "one actual native fault crosses HTTP, canonical admission and dispatch"
)]
async fn authenticated_native_fault_prevents_http_admission_and_dispatches_no_new_command() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let evidence = std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap();
    let mut f = fixture::Fixture::new();
    let suffix = Uuid::now_v7().simple().to_string();
    let directory = workspace
        .join(".cache/gw")
        .join(format!("http-{}", &suffix[16..]));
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
    let open_delivery = || {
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
            f.actor(ProcessRole::Driver),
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
    let mut delivery = open_delivery().unwrap();
    assert!(
        open_delivery().is_err(),
        "a second driver cannot own the same delivery journal"
    );
    if std::env::var_os("ENGRAM_SWARM_SYNC_FAULT_MARKER").is_some() {
        drop(delivery);
        quota::fill(&journal);
        delivery = open_delivery().unwrap();
    }

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (state, revokers) = MissionApiState::open(
        MissionApiConfig {
            origin: format!("http://{address}"),
            scope: scope.clone(),
            sessions: vec![MissionSessionConfig {
                actor_id: f.worker,
                role: ProcessRole::Worker,
                generation: 1,
                bearer_token: TOKEN.into(),
                expires_at: Instant::now() + Duration::from_mins(1),
            }],
        },
        owner.clone(),
        clock.clone(),
    )
    .unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, router(state)).await.unwrap();
    });
    let encode = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
    let mut intent = json!({"schemaVersion":"engram.swarm-demo/intent.v1", "missionId":encode(mission.as_bytes()), "idempotencyKey":"native-http",
        "expectedRevisions":[{"aggregate":"task.park-first","revision":"2"},{"aggregate":format!("robot.{robot}"),"revision":"2"}],
        "skill":{"taskName":"park-first","robotId":encode(robot.as_bytes()),"request":{"navigate":{"destinationZone":"work-c1"}}}});
    let (status, accepted) = request(address, mission, "native-http", &intent).await;
    assert_eq!(status, 202, "{accepted}");
    let execution = base64::engine::general_purpose::STANDARD
        .decode(accepted["executionId"].as_str().unwrap())
        .unwrap();
    let execution = Uuid::from_slice(&execution).unwrap();

    if std::env::var_os("ENGRAM_SWARM_SYNC_FAULT_MARKER").is_some() {
        quota::check(
            &mut delivery,
            &mut *owner.lock().await,
            &admin,
            &journal,
            &credentials("driver"),
            execution,
        )
        .await;
        for revoker in revokers {
            revoker.revoke();
        }
        server.abort();
        assert!(server.await.unwrap_err().is_cancelled());
        drop(native);
        return;
    }
    admin
        .batch_execute("REVOKE INSERT ON engram.swarm_execution_reports FROM engram_app")
        .await
        .unwrap();
    assert!(matches!(
        delivery.poll(&mut *owner.lock().await).await,
        Err(engram_mission::MissionError::Database)
    ));
    let original_path = std::fs::read_dir(&journal)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "pb"))
        .unwrap();
    let original = std::fs::read(&original_path).unwrap();
    let original_event = engram_core::proto::EventEnvelope::decode(original.as_slice()).unwrap();
    let original_id = Uuid::from_slice(&original_event.event_id).unwrap();
    assert!(admin.query_opt("SELECT protobuf FROM engram.event_admission_records WHERE tenant_id=$1 AND site_id=$2 AND event_id=$3", &[&s.tenant_id,&s.site_id,&original_id]).await.unwrap().is_none());
    std::fs::write(
        Path::new(&evidence).join("report-retry-original.pb"),
        &original,
    )
    .unwrap();
    drop(delivery);
    admin
        .batch_execute("GRANT INSERT ON engram.swarm_execution_reports TO engram_app")
        .await
        .unwrap();
    let mut delivery = open_delivery().unwrap();
    let poll = delivery.poll(&mut *owner.lock().await).await.unwrap();
    assert!(
        poll.dispatched.is_empty(),
        "recovery must reconcile the original native execution"
    );
    assert!(poll.admitted_reports >= 1);
    assert_eq!(std::fs::read(&original_path).unwrap(), original);
    let retained: Vec<u8> = admin.query_one("SELECT protobuf FROM engram.event_admission_records WHERE tenant_id=$1 AND site_id=$2 AND event_id=$3", &[&s.tenant_id,&s.site_id,&original_id]).await.unwrap().get(0);
    assert_eq!(retained, original);
    let (mut driver, _) = GatewayClient::connect(&credentials("driver"))
        .await
        .unwrap();
    // Real OS durability failure in this test's empty native checkpoint directory.
    std::fs::remove_dir(directory.join("checkpoints")).unwrap();
    std::fs::write(
        directory.join("checkpoints"),
        b"deliberate-owned-storage-failure",
    )
    .unwrap();
    driver
        .request(Payload::Cancel(demo::GatewayCancel {
            execution_id: execution.as_bytes().to_vec(),
        }))
        .await
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(4);
    let fault = loop {
        let reply = driver
            .request(Payload::Reconcile(demo::GatewayReconcile {
                execution_ids: vec![execution.as_bytes().to_vec()],
            }))
            .await
            .unwrap();
        if reply.status.as_ref().is_some_and(|s| s.dispatch_fault) {
            break reply;
        }
        assert!(
            Instant::now() < deadline,
            "native durability fault not observed"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    std::fs::write(
        Path::new(&evidence).join("native-fault.pb"),
        fault.encode_to_vec(),
    )
    .unwrap();
    let poll = delivery.poll(&mut *owner.lock().await).await.unwrap();
    assert!(poll.dispatched.is_empty());
    assert!(poll.admitted_reports >= 1);
    intent["idempotencyKey"] = json!("after-native-fault");
    let (status, denied) = request(address, mission, "after-native-fault", &intent).await;
    assert_eq!(status, 202, "{denied}");
    assert!(
        denied
            .get("executionId")
            .is_none_or(|v| v.as_str() == Some("")),
        "{denied}"
    );
    assert_ne!(denied["decisionId"], accepted["decisionId"]);
    assert_eq!(
        request(address, mission, "after-native-fault", &intent).await,
        (202, denied.clone())
    );
    let result = owner
        .lock()
        .await
        .read_result(
            &f.actor(ProcessRole::Worker),
            &demo::MissionResultRequest {
                mission_id: mission.as_bytes().to_vec(),
                selector: Some(demo::mission_result_request::Selector::IdempotencyKey(
                    "after-native-fault".into(),
                )),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    std::fs::write(
        Path::new(&evidence).join("canonical-denial.pb"),
        result.encode_to_vec(),
    )
    .unwrap();
    let decision = result.summary.unwrap().decision.unwrap();
    assert_eq!(
        decision.final_decision,
        engram_core::proto::Decision::Deny as i32
    );
    assert_eq!(decision.reason_codes[0], "EmergencyStop");
    let sample = clock.sample().await.unwrap();
    assert!(owner
        .lock()
        .await
        .dispatch_command(
            &f.actor(ProcessRole::Driver),
            mission,
            execution,
            &sample.session
        )
        .await
        .is_err());
    std::fs::write(
        Path::new(&evidence).join("http-receipts.json"),
        serde_json::to_vec_pretty(&json!({"accepted":accepted,"denied":denied})).unwrap(),
    )
    .unwrap();
    for revoker in revokers {
        revoker.revoke();
    }
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    drop(native);
}
