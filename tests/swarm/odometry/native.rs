//! Actual native samples delivered through production collector and canonical Hub.
#[path = "../execution_owner/fixture.rs"]
#[allow(dead_code, reason = "shared owned database fixture")]
mod fixture;
#[path = "../execution_owner/gateway.rs"]
#[allow(dead_code, reason = "shared owned native process fixture")]
mod gateway;
#[path = "../../../services/inspector-api/src/swarm/launch_recovery.rs"]
mod recovery;
#[path = "replay.rs"]
mod replay;

use engram_core::{
    demo::{self, ProcessRole},
    proto,
};
use engram_hub::mission::mission_schema_registration;
use engram_inspector_api::swarm::{
    driver::{DriverReportSource, NativeMissionDriver, NativeOdometryCollector, OdometrySource},
    gateway::{GatewayBinding, GatewayClient, GatewayCredentials},
};
use engram_mission::MissionError;
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::time::Duration;
use uuid::Uuid;

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}
fn private_directory(path: &Path) {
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
fn events(directory: &Path) -> Vec<(std::path::PathBuf, Vec<u8>, proto::EventEnvelope)> {
    std::fs::read_dir(directory)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "pb"))
        .map(|p| {
            let raw = std::fs::read(&p).unwrap();
            let event = proto::EventEnvelope::decode(raw.as_slice()).unwrap();
            (p, raw, event)
        })
        .collect()
}

fn require_send<T: Send>(value: T) -> T {
    value
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and actual native MuJoCo through odometry/run.py"]
async fn native_originals_survive_database_failure_and_reopen_then_verify_public_effect() {
    require_send(Box::pin(exercise(false))).await;
}

#[tokio::test]
#[ignore = "real captured samples; authenticated transport replay fixture, not native timing proof"]
async fn recorded_native_tick_replay_preserves_first_identity_and_rechecks_evidence() {
    require_send(Box::pin(exercise(true))).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "shared real native and canonical database setup for two distinct public collector proofs"
)]
async fn exercise(replayed: bool) {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let evidence = Path::new(&std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap())
        .join(if replayed { "replay" } else { "native" });
    std::fs::create_dir(&evidence).unwrap();
    let mut f = fixture::Fixture::new();
    let identifier = Uuid::now_v7().simple().to_string();
    let directory = workspace
        .join(".cache/gw")
        .join(format!("odom-{}", &identifier[16..]));
    std::fs::write(
        Path::new(&evidence).join("private-runtime.root"),
        directory.to_str().unwrap(),
    )
    .unwrap();
    let mut native = gateway::Capture::start_script(
        &workspace,
        &directory,
        &json!({"operator":f.definition.operator_actor_id.to_string(),"driver":f.driver.to_string(),"export_client_credentials":true}),
        "tests/swarm/g1/gateway_bridge.py",
    );
    let metadata = native.hello["metadata"].clone();
    f.boot = Uuid::from_slice(&unhex(native.hello["boot_id"].as_str().unwrap())).unwrap();
    f.definition.scene_sha256 = unhex(metadata["scene_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    f.definition.profile_sha256 = unhex(metadata["physics_profile_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let request = demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Navigate(demo::Navigate {
            destination_zone: "work-c1".into(),
        })),
    };
    let mut profile = f.execution_profile_for_skill(&url, request).await;
    profile.max_lease_duration_ns = 10_000_000_000;
    let binding = &mut profile.skills[0];
    binding.max_duration_ticks = 5000;
    binding.max_speed_m_s = 0.6;
    binding.target_pose = Some(demo::Pose {
        x_m: 1.0,
        y_m: -2.0,
        qw: 1.0,
        ..Default::default()
    });
    binding.binding_sha256.clear();
    binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
    let s = &f.definition.scope;
    let mission = s.mission_id;
    let robot = f.definition.robot_ids[0];
    let mut resources = f.definition.tasks[0].resources.clone();
    resources.extend(["task.park-first".into(), format!("robot.{robot}")]);
    resources.sort();
    let config = demo::GatewayInitialize {
        execution_profile_version: String::new(),
        mechanisms_profile_sha256: vec![],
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
        max_lease_duration_ns: 10_000_000_000,
    };
    let config_path = directory.join("configuration.pb");
    std::fs::write(&config_path, config.encode_to_vec()).unwrap();
    std::fs::write(
        evidence.join("native-configuration.pb"),
        config.encode_to_vec(),
    )
    .unwrap();
    std::fs::write(
        evidence.join("execution-profile.pb"),
        profile.encode_to_vec(),
    )
    .unwrap();
    assert_eq!(
        native.request("initialize", Some(&config_path))["ready"],
        true
    );
    let mut registry = vec![
        mission_schema_registration(),
        engram_core::event::action_outcome_schema_registration(),
    ];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let verifier = f.actor(ProcessRole::Verifier);
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    let policy = f.cedar_policy(&profile);
    std::fs::write(
        directory.join("synthetic-policy.pb"),
        policy.encode_to_vec(),
    )
    .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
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
    let binding = || GatewayBinding {
        boot_id: f.boot,
        scope: config.scope.clone().unwrap(),
        run_epoch: 1,
        configuration_sha256: Sha256::digest(config.encode_to_vec()).into(),
        dt_numerator: 1,
        dt_denominator: 500,
    };
    let journal = directory.join("odometry");
    private_directory(&journal);
    let open = || {
        NativeOdometryCollector::open(
            binding(),
            credentials("driver"),
            vec![OdometrySource {
                robot_id: robot,
                sensor_name: "C1.odometry".into(),
                actor: f.sensor_actor(),
                source: source(f.sensor, 3),
            }],
            &journal,
        )
    };
    if replayed {
        let captured = replay::capture_same_tick(&credentials("driver"), robot).await;
        for (index, reply) in captured.iter().enumerate() {
            std::fs::write(
                evidence.join(format!("captured-native-observe-{index}.pb")),
                reply.encode_to_vec(),
            )
            .unwrap();
        }
        let fixture_path = directory.join("replay.sock");
        let fixture = replay::Replay::start(
            &fixture_path,
            credentials("driver").secret,
            f.boot,
            captured.clone(),
        );
        let replay_credentials = || {
            let mut value = credentials("driver");
            value.socket_path.clone_from(&fixture_path);
            value
        };
        let replay_open = || {
            NativeOdometryCollector::open(
                binding(),
                replay_credentials(),
                vec![OdometrySource {
                    robot_id: robot,
                    sensor_name: "C1.odometry".into(),
                    actor: f.sensor_actor(),
                    source: source(f.sensor, 3),
                }],
                &journal,
            )
        };
        let mut collector = replay_open().unwrap();
        assert!(collector
            .poll(&mut store, robot, Uuid::now_v7(), &directory)
            .await
            .unwrap()
            .observation_ids
            .is_empty());
        let mut retained = events(&journal);
        assert_eq!(retained.len(), 1);
        let (path, raw, event) = retained.pop().unwrap();
        let observed =
            demo::RobotObservation::decode(event.payload.as_ref().unwrap().value.as_slice())
                .unwrap();
        let samples = captured
            .iter()
            .map(|r| {
                let Some(demo::gateway_reply::Result::Observations(v)) = &r.result else {
                    panic!("actual native observations required")
                };
                v.observations
                    .iter()
                    .find(|s| s.sensor_name == "C1.odometry")
                    .unwrap()
                    .clone()
            })
            .collect::<Vec<_>>();
        assert_eq!(observed, samples[0]);
        assert_eq!(samples[0].sample_time, samples[1].sample_time);
        assert_ne!(samples[0].observation_id, samples[1].observation_id);
        let cas = directory
            .join("evidence")
            .join(format!("{}.pb", fixture::hex(&observed.evidence_sha256)));
        let held = cas.with_extension("held-test");
        std::fs::rename(&cas, &held).unwrap();
        // An already admitted duplicate must still pass current canonical CAS
        // checks; choosing the second native ID would evade the first identity.
        assert!(matches!(
            collector
                .poll(&mut store, robot, Uuid::now_v7(), &directory)
                .await,
            Err(MissionError::AdmissionDenied)
        ));
        std::fs::rename(&held, &cas).unwrap();
        collector
            .poll(&mut store, robot, Uuid::now_v7(), &directory)
            .await
            .unwrap();
        assert_eq!(events(&journal).len(), 1);
        assert_eq!(std::fs::read(&path).unwrap(), raw);
        drop(collector);
        let mut reopened = replay_open().unwrap();
        reopened
            .poll(&mut store, robot, Uuid::now_v7(), &directory)
            .await
            .unwrap();
        assert_eq!(events(&journal).len(), 1);
        assert_eq!(std::fs::read(&path).unwrap(), raw);
        let second_id = Uuid::from_slice(&samples[1].observation_id).unwrap();
        assert!(admin
            .query_opt(
                "SELECT event_id FROM engram.swarm_observations WHERE observation_id=$1",
                &[&second_id]
            )
            .await
            .unwrap()
            .is_none());
        std::fs::write(evidence.join("first-original.pb"), &raw).unwrap();
        for (i, sample) in samples.iter().enumerate() {
            let preimage = std::fs::read(
                directory
                    .join("evidence")
                    .join(format!("{}.pb", fixture::hex(&sample.evidence_sha256))),
            )
            .unwrap();
            assert_eq!(Sha256::digest(&preimage).as_slice(), sample.evidence_sha256);
            std::fs::write(evidence.join(format!("captured-cas-{i}.pb")), preimage).unwrap();
        }
        std::fs::write(evidence.join("replay-semantics.json"), serde_json::to_vec_pretty(&json!({
            "classification":"AUTHENTICATED_TRANSPORT_FIXTURE_REPLAY_NOT_NATIVE_TIMING_PROOF",
            "observations":"two unchanged native-captured observations and original CAS, same actual tick, distinct IDs",
            "synthetic_fields":"Hello/session nonce and transport delivery; private credential authenticates fixture only",
            "tick":observed.sample_time.unwrap().tick, "first_id":fixture::hex(&samples[0].observation_id), "second_id":second_id,
            "original_sha256":fixture::hex(&Sha256::digest(&raw)), "files_after_duplicate_and_reopen":events(&journal).len()
        })).unwrap()).unwrap();
        drop(reopened);
        // Reopen verifies stored signature, not only the bound filename.
        let mut changed = raw;
        let last = changed.len() - 1;
        changed[last] ^= 1;
        std::fs::write(&path, changed).unwrap();
        assert!(matches!(
            replay_open(),
            Err(MissionError::InvalidStoredState)
        ));
        fixture.close().await;
        drop(native);
        return;
    }
    let mut collector = open().unwrap();
    let ambient = collector
        .poll(&mut store, robot, Uuid::now_v7(), &directory)
        .await
        .unwrap();
    assert!(
        ambient.observation_ids.is_empty(),
        "ambient sample cannot acquire requested execution ID"
    );
    assert!(matches!(
        collector
            .poll(&mut store, Uuid::now_v7(), Uuid::now_v7(), &directory)
            .await,
        Err(MissionError::InvalidArgument)
    ));
    let (mut driver, _) = GatewayClient::connect(&credentials("driver"))
        .await
        .unwrap();
    let clock = driver.sample_session(&binding(), robot).await.unwrap();
    let mut intent = f.intent("navigate", false);
    if let Some(demo::worker_intent::Operation::Skill(skill)) = &mut intent.operation {
        skill.request.clone_from(&profile.skills[0].request);
    }
    let requested = store
        .request_skill(&f.actor(ProcessRole::Worker), &intent, &clock)
        .await
        .unwrap();
    fixture::require_execution(&admin, s.tenant_id, &requested).await;
    let execution = Uuid::from_slice(&requested.execution_id).unwrap();
    let clock = driver.sample_session(&binding(), robot).await.unwrap();
    let command = store
        .dispatch_command(&f.actor(ProcessRole::Driver), mission, execution, &clock)
        .await
        .unwrap();
    let command_path = directory.join("command.pb");
    std::fs::write(&command_path, command.encode_to_vec()).unwrap();
    let captured = native.request("execute", Some(&command_path));
    assert_eq!(captured["phase"], "ADAPTER_PHASE_COMPLETED");
    assert!(captured["displacement_m"].as_f64().unwrap() > 3.9);
    let report_directory = directory.join("reports-delivery");
    private_directory(&report_directory);
    let mut reports = NativeMissionDriver::open(
        binding(),
        credentials("operator"),
        credentials("driver"),
        f.actor(ProcessRole::Driver),
        source(f.driver, 2),
        &report_directory,
    )
    .unwrap();
    let delivered = reports.poll(&mut store).await.unwrap();
    assert!(delivered.dispatched.is_empty());
    assert!(
        delivered.admitted_reports >= 2,
        "original STARTED and terminal must be admitted"
    );
    let (mut driver, _) = GatewayClient::connect(&credentials("driver"))
        .await
        .unwrap();
    let clock = driver.sample_session(&binding(), robot).await.unwrap();
    let missing_key = recovery::evidence_key(execution, &[]);
    let unknown = store
        .verify_execution(
            &verifier,
            mission,
            execution,
            &[],
            &clock,
            &directory,
            &missing_key,
        )
        .await
        .unwrap();
    assert_eq!(unknown.verdict, demo::EffectVerdict::Unknown as i32);
    assert!(store
        .read(&operator, mission)
        .await
        .unwrap()
        .resources
        .values()
        .all(|r| r.owner.is_some()));

    // Original authenticated Observe must be durably signed before this real
    // projection failure. Source admission and the canonical Event roll back.
    admin
        .batch_execute("REVOKE INSERT ON engram.swarm_observations FROM engram_app")
        .await
        .unwrap();
    assert!(matches!(
        collector
            .poll(&mut store, robot, execution, &directory)
            .await,
        Err(MissionError::Database)
    ));
    let (original_path, original, event) = events(&journal)
        .into_iter()
        .find(|(_, _, event)| {
            demo::RobotObservation::decode(event.payload.as_ref().unwrap().value.as_slice())
                .unwrap()
                .execution_id
                == execution.as_bytes()
        })
        .unwrap();
    let original_id = Uuid::from_slice(&event.event_id).unwrap();
    let sample =
        demo::RobotObservation::decode(event.payload.as_ref().unwrap().value.as_slice()).unwrap();
    let observation_id = Uuid::from_slice(&sample.observation_id).unwrap();
    assert_eq!(event.source_actor_id, f.sensor.as_bytes());
    assert_eq!(event.robot_id, robot.as_bytes());
    assert_eq!(event.robot_boot_id, f.boot.as_bytes());
    assert_eq!(
        event.source_sequence,
        Some(sample.sample_time.as_ref().unwrap().tick)
    );
    assert_eq!(event.observed_at, event.recorded_at);
    assert!(admin
        .query_opt(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&original_id]
        )
        .await
        .unwrap()
        .is_none());
    std::fs::write(
        Path::new(&evidence).join("original-before-db-retry.pb"),
        &original,
    )
    .unwrap();
    drop(collector);
    admin
        .batch_execute("GRANT INSERT ON engram.swarm_observations TO engram_app")
        .await
        .unwrap();

    // Missing real evidence prevents recovery and fresh Observe. Restore only
    // this test-owned exact CAS path, then reopen the same journal.
    let cas = directory
        .join("evidence")
        .join(format!("{}.pb", fixture::hex(&sample.evidence_sha256)));
    let held_cas = cas.with_extension("held-test");
    std::fs::rename(&cas, &held_cas).unwrap();
    let mut reopened = open().unwrap();
    let before = events(&journal).len();
    assert!(matches!(
        reopened
            .poll(&mut store, robot, execution, &directory)
            .await,
        Err(MissionError::AdmissionDenied)
    ));
    assert_eq!(
        events(&journal).len(),
        before,
        "pending recovery must precede fresh Observe"
    );
    std::fs::rename(&held_cas, &cas).unwrap();
    drop(reopened);
    let material = json!({
        "configuration":fixture::hex(&config.encode_to_vec()), "directory":directory, "boot":f.boot,
        "source_policy":fixture::hex(f.policy().exact_bytes()), "source":f.source, "operator":f.definition.operator_actor_id,
        "sensor":f.sensor, "robot":robot, "execution":execution, "required_observation":observation_id,
    });
    let child_evidence = evidence.clone();
    // Keep the parent's database connections running, including the queued
    // rollback from the refused CAS transaction, while the child recovers.
    tokio::task::spawn_blocking(move || super::cold::recover(&child_evidence, &material))
        .await
        .unwrap();
    let mut reopened = open().unwrap();
    let recovered = reopened
        .poll(&mut store, robot, execution, &directory)
        .await
        .unwrap();
    assert!(recovered.observation_ids.contains(&observation_id));
    assert_eq!(std::fs::read(&original_path).unwrap(), original);
    let admitted: Vec<u8> = admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&original_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(admitted, original);
    std::fs::write(
        Path::new(&evidence).join("original-after-db-retry.pb"),
        admitted,
    )
    .unwrap();

    // Continuous actual native observations form the public stopped interval;
    // the collector never reads the terminal cut's hidden native arrays.
    let mut window = recovered;
    for _ in 0..135 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        window = reopened
            .poll(&mut store, robot, execution, &directory)
            .await
            .unwrap();
    }
    assert_eq!(
        window.observation_ids.len(),
        128,
        "response window is bounded, originals remain retained"
    );
    let tick_by_id = events(&journal)
        .into_iter()
        .map(|(_, _, e)| {
            let sample =
                demo::RobotObservation::decode(e.payload.unwrap().value.as_slice()).unwrap();
            assert_eq!(
                sample.sensor_name, "C1.odometry",
                "proximity shares the tick but not the odometry source sequence"
            );
            (
                Uuid::from_slice(&sample.observation_id).unwrap(),
                sample.sample_time.unwrap().tick,
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let ticks = window
        .observation_ids
        .iter()
        .map(|id| tick_by_id[id])
        .collect::<Vec<_>>();
    assert!(ticks.windows(2).all(|w| w[1] > w[0]));
    let supervisor = f.actor(ProcessRole::Supervisor);
    let before_retry = store
        .read_result(
            &supervisor,
            &demo::MissionResultRequest {
                mission_id: mission.as_bytes().to_vec(),
                selector: Some(demo::mission_result_request::Selector::ExecutionId(
                    execution.as_bytes().to_vec(),
                )),
                max_items: 64,
                max_response_bytes: 65536,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let summary = before_retry.summary.unwrap();
    assert!(recovery::needs_evidence(&summary));
    // Reload admitted history instead of retaining a process-local attempt count.
    let attempts = recovery::attempts(&mut store, &supervisor, mission, execution)
        .await
        .unwrap();
    let recovered_attempts = recovery::attempts(&mut store, &supervisor, mission, execution)
        .await
        .unwrap();
    let fresh_key = recovery::next_key(
        &summary,
        &attempts,
        execution,
        &window.observation_ids,
        window.session.observed_tick(),
        profile
            .verification
            .as_ref()
            .unwrap()
            .stopped_duration_ticks,
    )
    .expect("fresh original evidence can reconcile UNKNOWN");
    assert_eq!(
        Some(fresh_key.clone()),
        recovery::next_key(
            &summary,
            &recovered_attempts,
            execution,
            &window.observation_ids,
            window.session.observed_tick(),
            profile
                .verification
                .as_ref()
                .unwrap()
                .stopped_duration_ticks
        )
    );
    assert_ne!(fresh_key, missing_key);
    let success = store
        .verify_execution(
            &verifier,
            mission,
            execution,
            &window.observation_ids,
            &window.session,
            &directory,
            &fresh_key,
        )
        .await
        .unwrap();
    assert_eq!(success.verdict, demo::EffectVerdict::Verified as i32);
    assert_eq!(
        store
            .verify_execution(
                &verifier,
                mission,
                execution,
                &[],
                &window.session,
                &directory,
                &missing_key
            )
            .await
            .unwrap(),
        unknown
    );
    let state = store.read(&operator, mission).await.unwrap();
    assert!(state.resources.values().all(|r| r.owner.is_none()));
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), state);
    let unrelated = reopened
        .poll(&mut store, robot, Uuid::now_v7(), &directory)
        .await
        .unwrap();
    assert!(
        unrelated.observation_ids.is_empty(),
        "a supplied execution ID never rewrites native correlation"
    );
    std::fs::write(Path::new(&evidence).join("collector-result.json"), serde_json::to_vec_pretty(&json!({
        "execution_id":execution, "original_event_id":original_id, "original_observation_id":observation_id,
        "original_sha256":fixture::hex(&Sha256::digest(&original)), "window_ticks":ticks,
        "unknown":unknown.verdict, "verified":success.verdict, "admitted_reports":delivered.admitted_reports,
        "native_displacement_m":captured["displacement_m"], "private_runtime":directory.to_str().unwrap(),
        "utc_semantics":"collector receipt observation; not calibrated sensor or actuation UTC"
    })).unwrap()).unwrap();
    let event_output = Path::new(&evidence).join("collector-events");
    std::fs::create_dir(&event_output).unwrap();
    for (path, raw, _) in events(&journal) {
        std::fs::write(event_output.join(path.file_name().unwrap()), raw).unwrap();
    }
    let canonical = evidence.join("canonical-events");
    std::fs::create_dir(&canonical).unwrap();
    for row in admin.query("SELECT a.protobuf FROM engram.event_admission_records a JOIN engram.events e USING(tenant_id,site_id,event_id) WHERE e.tenant_id=$1 ORDER BY e.recorded_at,e.event_id", &[&s.tenant_id]).await.unwrap() {
        let raw: Vec<u8> = row.get(0);
        let event = proto::EventEnvelope::decode(raw.as_slice()).unwrap();
        std::fs::write(canonical.join(format!("{}.pb", fixture::hex(&event.event_id))), raw).unwrap();
    }
    drop(native);
}
