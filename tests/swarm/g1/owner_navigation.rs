//! Canonical owner and authored native world, using a strict synthetic Cedar policy.
use crate::{fixture, gateway};
use engram_core::{
    demo::{self, ProcessRole},
    proto,
};
use engram_hub::mission::{mission_schema_registration, GatewaySession};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}
fn read_proto<M: Message + Default>(path: &Path) -> M {
    M::decode(std::fs::read(path).unwrap().as_slice()).unwrap()
}
fn session(boot: Uuid, clock: &Value) -> GatewaySession {
    GatewaySession::from_authenticated_driver(
        boot,
        1,
        clock["monotonic_ns"].as_u64().unwrap(),
        clock["tick"].as_u64().unwrap(),
        false,
    )
    .unwrap()
}
fn write_json(path: &Path, value: &Value) {
    std::fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

// Read-only export of the canonical Event machine contract complements the
// public MissionStore assertions; it never creates an Outcome or projection.
async fn canonical_events(
    admin: &tokio_postgres::Client,
    tenant: Uuid,
    directory: &Path,
) -> Vec<proto::EventEnvelope> {
    let rows = admin.query("SELECT a.protobuf FROM engram.event_admission_records a JOIN engram.events e USING(tenant_id,site_id,event_id) WHERE e.tenant_id=$1 ORDER BY e.recorded_at,e.event_id", &[&tenant]).await.unwrap();
    let output = directory.join("canonical-events");
    std::fs::create_dir_all(&output).unwrap();
    rows.into_iter()
        .map(|row| {
            let bytes: Vec<u8> = row.get(0);
            let event = proto::EventEnvelope::decode(bytes.as_slice()).unwrap();
            std::fs::write(
                output.join(format!("{}.pb", fixture::hex(&event.event_id))),
                bytes,
            )
            .unwrap();
            event
        })
        .collect()
}

#[tokio::test]
#[ignore = "requires tests/swarm/g1/run.py with its own PostgreSQL and native host"]
#[allow(
    clippy::too_many_lines,
    reason = "one real route crosses canonical authorization, transport, evidence and Outcome seams"
)]
async fn authored_route_requires_public_evidence_then_preserves_unknown_on_exact_retry() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let evidence = std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap();
    let mut f = fixture::Fixture::new();
    let identifier = Uuid::now_v7().simple().to_string();
    let directory = workspace
        .join(".cache/gw")
        .join(format!("g1-{}", &identifier[16..]));
    std::fs::write(
        Path::new(&evidence).join("private-runtime.root"),
        directory.to_str().unwrap(),
    )
    .unwrap();
    let mut native = gateway::Capture::start_script(
        &workspace,
        &directory,
        &json!({"operator":f.definition.operator_actor_id.to_string(),"driver":f.driver.to_string()}),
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
    let clock = native.request("clock", None);
    let gateway = session(f.boot, &clock);
    let mut intent = f.intent("navigate", false);
    if let Some(demo::worker_intent::Operation::Skill(skill)) = &mut intent.operation {
        skill.request = profile.skills[0].request.clone();
    }
    let requested = store
        .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
        .await
        .unwrap();
    fixture::require_execution(&admin, s.tenant_id, &requested).await;
    let execution = Uuid::from_slice(&requested.execution_id).unwrap();
    let dispatch_clock = native.request("clock", None);
    let command = store
        .dispatch_command(
            &f.actor(ProcessRole::Driver),
            mission,
            execution,
            &session(f.boot, &dispatch_clock),
        )
        .await
        .unwrap();
    let lease = command.lease.as_ref().unwrap();
    assert_eq!(lease.duration_ns, 10_000_000_000);
    assert_eq!(
        lease.expires_monotonic_ns,
        clock["monotonic_ns"].as_u64().unwrap() + lease.duration_ns
    );
    let command_path = directory.join("command.pb");
    std::fs::write(&command_path, command.encode_to_vec()).unwrap();
    let captured = native.request("execute", Some(&command_path));
    assert_eq!(captured["phase"], "ADAPTER_PHASE_COMPLETED");
    assert!(captured["displacement_m"].as_f64().unwrap() > 3.9);
    // The scheduling target is 20 ms; macOS wall jitter is retained in full.
    // The frozen verifier contract bounds actual evidence gaps in native ticks.
    assert!(captured["native_sample_max_gap_ticks"].as_u64().unwrap() <= 50);
    assert!(captured["remaining_lease_ns"].as_i64().unwrap() > 0);
    let mut produced_start = None;
    let mut produced_end = None;
    let mut last_mono = 0;
    for item in captured["reports"].as_array().unwrap() {
        let report: demo::AdapterReport =
            read_proto(&directory.join(item["path"].as_str().unwrap()));
        assert_eq!(report.execution_id, command.execution_id);
        assert_eq!(
            report.gateway_boot_id,
            command.lease.as_ref().unwrap().gateway_boot_id
        );
        assert!(report.produced_monotonic_ns > last_mono);
        last_mono = report.produced_monotonic_ns;
        if report.phase == demo::AdapterPhase::Started as i32 {
            produced_start = report.produced_at;
        }
        produced_end = report.produced_at;
        store
            .record_adapter_report(
                &f.actor(ProcessRole::Driver),
                mission,
                &f.signed_report_at(
                    &report,
                    &registry,
                    item["observed_unix_ns"].as_i64().unwrap(),
                ),
            )
            .await
            .unwrap();
    }
    // Adapter COMPLETED and its real cut still cannot close the task without
    // public odometry. The original empty-evidence result stays immutable.
    let now = session(f.boot, &native.request("clock", None));
    let unknown = store
        .verify_execution(
            &verifier,
            mission,
            execution,
            &[],
            &now,
            &directory,
            "missing-public-evidence",
        )
        .await
        .unwrap();
    assert_eq!(unknown.verdict, demo::EffectVerdict::Unknown as i32);
    let held = store.read(&operator, mission).await.unwrap();
    assert!(held.resources.values().all(|r| r.owner.is_some()));
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), held);
    let unknown_events = canonical_events(&admin, s.tenant_id, &directory).await;
    let old_outcome_event = unknown_events
        .iter()
        .find(|e| e.event_type == "engram.action.outcome.recorded")
        .unwrap()
        .clone();
    let old_outcome =
        proto::ActionOutcome::decode(old_outcome_event.payload.as_ref().unwrap().value.as_slice())
            .unwrap();
    assert_eq!(
        old_outcome.status,
        proto::ActionOutcomeStatus::OutcomeUnknown as i32
    );
    assert!(old_outcome.observed_effects.is_empty());
    let window = native.request("window", None);
    let mut ids = Vec::new();
    let mut ticks = Vec::new();
    for path in window["observations"].as_array().unwrap() {
        let sample: demo::RobotObservation = read_proto(&directory.join(path.as_str().unwrap()));
        assert_eq!(sample.sensor_name, "C1.odometry");
        assert_eq!(sample.execution_id, command.execution_id);
        ticks.push(sample.sample_time.as_ref().unwrap().tick);
        ids.push(Uuid::from_slice(&sample.observation_id).unwrap());
        store
            .admit_observation(
                &f.sensor_actor(),
                mission,
                &f.signed_observation(&sample, &registry),
                &directory,
            )
            .await
            .unwrap();
    }
    assert!(ids.len() <= 128 && ticks.last().unwrap() - ticks.first().unwrap() >= 100);
    assert!(ticks.windows(2).all(|v| v[1] > v[0] && v[1] - v[0] <= 50));
    let fresh = native.request("clock", None);
    let now = session(f.boot, &fresh);
    assert_eq!(
        store
            .verify_execution(
                &verifier,
                mission,
                execution,
                &[],
                &now,
                &directory,
                "missing-public-evidence"
            )
            .await
            .unwrap(),
        unknown
    );
    let successful_verification = store
        .verify_execution(
            &verifier,
            mission,
            execution,
            &ids,
            &now,
            &directory,
            "complete-public-evidence",
        )
        .await
        .unwrap();
    assert_eq!(
        successful_verification.verdict,
        demo::EffectVerdict::Verified as i32
    );
    assert_ne!(
        successful_verification.verification_id,
        unknown.verification_id
    );
    assert_eq!(
        store
            .verify_execution(
                &verifier,
                mission,
                execution,
                &ids,
                &now,
                &directory,
                "complete-public-evidence"
            )
            .await
            .unwrap(),
        successful_verification
    );
    let final_state = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        final_state.tasks["park-first"].status,
        engram_mission::TaskStatus::Verified
    );
    assert!(final_state.resources.values().all(|r| r.owner.is_none()));
    assert_eq!(
        store.rebuild(&operator, mission).await.unwrap(),
        final_state
    );
    drop(store);
    let mut reopened = f.open(&url, &registry).await;
    assert_eq!(
        reopened.read(&operator, mission).await.unwrap(),
        final_state
    );
    assert_eq!(
        reopened.rebuild(&operator, mission).await.unwrap(),
        final_state
    );
    let events = canonical_events(&admin, s.tenant_id, &directory).await;
    assert!(events.contains(&old_outcome_event));
    let outcomes = events
        .iter()
        .filter(|e| e.event_type == "engram.action.outcome.recorded")
        .map(|e| {
            proto::ActionOutcome::decode(e.payload.as_ref().unwrap().value.as_slice()).unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(outcomes.len(), 2);
    let success = outcomes
        .iter()
        .find(|o| o.status == proto::ActionOutcomeStatus::Succeeded as i32)
        .unwrap();
    assert!(produced_start.is_some() && produced_end.is_some());
    assert_eq!(success.started_at, produced_start);
    assert_eq!(success.ended_at, produced_end);
    assert_eq!(success.authorization_decision_id, requested.decision_id);
    assert_eq!(success.observed_effects.len(), 1);
    let requested_record = events
        .iter()
        .filter(|e| e.event_type == "engram.swarm.execution.changed")
        .filter_map(|e| {
            match demo::MissionExecutionEvent::decode(e.payload.as_ref().unwrap().value.as_slice())
                .unwrap()
                .operation
            {
                Some(demo::mission_execution_event::Operation::Requested(value)) => Some(value),
                _ => None,
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(requested_record.len(), 1);
    let original = &requested_record[0];
    assert_eq!(original.command.as_ref(), Some(&command));
    assert_eq!(
        original.decision.as_ref().unwrap().policy_result,
        proto::EvaluationResult::Allow as i32
    );
    let evaluated = original
        .input
        .as_ref()
        .unwrap()
        .policy_evaluation
        .as_ref()
        .unwrap();
    assert_eq!(evaluated.result, proto::EvaluationResult::Allow as i32);
    assert_eq!(
        evaluated.policy_bundle_sha256,
        Sha256::digest(policy.encode_to_vec()).to_vec()
    );
    assert!(!evaluated.reason_policy_ids.is_empty());
    write_json(
        &directory.join("owner-result.json"),
        &json!({"scope":"deterministic integration; no LIVE or G1 acceptance","execution_id":execution,"unknown_verification_id":fixture::hex(&unknown.verification_id),"successful_verification_id":fixture::hex(&successful_verification.verification_id),"canonical_outcome_ids":outcomes.iter().map(|o|fixture::hex(&o.action_outcome_id)).collect::<Vec<_>>(),"successful_outcome_id":fixture::hex(&success.action_outcome_id),"observation_count":ids.len(),"stopped_interval_ticks":ticks.last().unwrap()-ticks.first().unwrap(),"observation_max_gap_ticks":ticks.windows(2).map(|v|v[1]-v[0]).max().unwrap(),"fresh_gateway_tick":fresh["tick"],"canonical_event_count":events.len(),"lease_duration_ns":lease.duration_ns,"lease_deadline_ns":lease.expires_monotonic_ns,"captured":captured}),
    );
}
