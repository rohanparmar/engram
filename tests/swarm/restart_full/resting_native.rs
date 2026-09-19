//! Actual owner/native resting restore. No held/service or LIVE acceptance.
use super::{fixture, gateway};
use engram_core::demo::{
    self, gateway_frame::Payload, gateway_reply::Result as Reply, ProcessRole,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::mission::{
    execution_schema_registrations, mission_schema_registration, AuthenticatedActor, MissionStore,
};
use engram_inspector_api::swarm::{
    driver::{
        CheckpointSeal, DriverReportSource, NativeMissionDriver, NativeOdometryCollector,
        OdometrySource,
    },
    gateway::{GatewayBinding, GatewayClient, GatewayCredentials},
};
use engram_mission::MissionError;
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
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
fn actor(f: &fixture::Fixture, role: ProcessRole, generation: u64) -> AuthenticatedActor {
    let s = &f.definition.scope;
    AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        match role {
            ProcessRole::Operator => f.definition.operator_actor_id,
            ProcessRole::Supervisor => f.definition.supervisor_actor_id,
            ProcessRole::Driver => f.driver,
            ProcessRole::Verifier => f.verifier,
            _ => f.worker,
        },
        role,
        generation,
    )
    .unwrap()
}
struct Runtime {
    directory: PathBuf,
    evidence: PathBuf,
    binding: GatewayBinding,
    generation: u64,
}
impl Runtime {
    fn bound(&self) -> GatewayBinding {
        GatewayBinding {
            boot_id: self.binding.boot_id,
            scope: self.binding.scope.clone(),
            run_epoch: self.binding.run_epoch,
            configuration_sha256: self.binding.configuration_sha256,
            dt_numerator: self.binding.dt_numerator,
            dt_denominator: self.binding.dt_denominator,
        }
    }
    fn credentials(&self, name: &str) -> GatewayCredentials {
        let v: Value = serde_json::from_slice(
            &std::fs::read(self.directory.join("native-client.private.json")).unwrap(),
        )
        .unwrap();
        GatewayCredentials {
            socket_path: self.directory.join("gateway.sock"),
            credential_name: name.into(),
            secret: unhex(v["keys"][name].as_str().unwrap()).try_into().unwrap(),
            peer_uid: v["peer_uid"].as_u64().unwrap().try_into().unwrap(),
        }
    }
    fn delivery(&self, f: &fixture::Fixture) -> NativeMissionDriver {
        let path = self.directory.join(format!("delivery-{}", self.generation));
        private(&path);
        NativeMissionDriver::open(
            self.bound(),
            self.credentials("operator"),
            self.credentials("driver"),
            actor(f, ProcessRole::Driver, self.generation),
            source(f.driver, 2),
            &path,
        )
        .unwrap()
    }
    async fn session(&self, robot: Uuid) -> engram_hub::mission::GatewaySession {
        let (mut client, _) = GatewayClient::connect(&self.credentials("driver"))
            .await
            .unwrap();
        client.sample_session(&self.binding, robot).await.unwrap()
    }
    fn save(&self, name: &str, value: &impl Message) {
        std::fs::write(self.evidence.join(name), value.encode_to_vec()).unwrap();
    }
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and real native kill/reopen through resting_native_run.py"]
async fn resting_restore_verifies_fresh_execution_and_mixed_boot_reseal() {
    Box::pin(exercise(false)).await;
}

#[tokio::test]
#[ignore = "requires owned DB and actual replacement travel through resting_native_run.py"]
async fn restored_existing_zone_requires_actual_travel_and_mixed_boot_reseal() {
    Box::pin(exercise(true)).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "one actual native and owner transition with immutable original and mixed-boot checkpoint assertions"
)]
async fn exercise(moving: bool) {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let evidence = PathBuf::from(std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap());
    let mut f = fixture::Fixture::new();
    let mut second = f.definition.tasks[0].clone();
    second.task_name = "park-second".into();
    f.definition.tasks.push(second);
    if moving {
        let mut travel = f.definition.tasks[0].clone();
        travel.task_name = "travel-third".into();
        travel.resources = vec!["corridor.alpha".into(), "zone.work-c2".into()];
        f.definition.tasks.push(travel);
    }
    let identifier = Uuid::now_v7().simple().to_string();
    let directory = workspace
        .join(".cache/gw")
        .join(format!("rest-{}", &identifier[16..]));
    std::fs::write(
        evidence.join("private-runtime.root"),
        directory.to_str().unwrap(),
    )
    .unwrap();
    let mut native = gateway::Capture::start_script(
        &workspace,
        &directory,
        &json!({"operator":f.definition.operator_actor_id.to_string(),"driver":f.driver.to_string(),"export_client_credentials":true}),
        "tests/swarm/restart_full/resting_bridge.py",
    );
    f.boot = Uuid::from_slice(&unhex(native.hello["boot_id"].as_str().unwrap())).unwrap();
    let metadata = native.hello["metadata"].clone();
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
        operation: Some(if moving {
            demo::skill_request::Operation::Park(demo::Park { parking_zone: "work-c1".into() })
        } else {
            demo::skill_request::Operation::Navigate(demo::Navigate { destination_zone: "work-c1".into() })
        }),
    };
    let mut profile = f.execution_profile_for_skill(&url, request).await;
    profile.max_lease_duration_ns = 10_000_000_000;
    let skill = &mut profile.skills[0];
    skill.max_duration_ticks = 5000;
    skill.max_speed_m_s = 0.6;
    skill.target_pose = Some(demo::Pose {
        x_m: 1.0,
        y_m: -2.0,
        qw: 1.0,
        ..Default::default()
    });
    skill.binding_sha256.clear();
    skill.binding_sha256 = Sha256::digest(skill.encode_to_vec()).to_vec();
    let mut second = skill.clone();
    second.task_name = "park-second".into();
    second.binding_sha256.clear();
    second.binding_sha256 = Sha256::digest(second.encode_to_vec()).to_vec();
    profile.skills.push(second);
    if moving {
        let mut travel = profile.skills[0].clone();
        travel.task_name = "travel-third".into();
        travel.request = Some(demo::SkillRequest { operation: Some(demo::skill_request::Operation::Park(demo::Park { parking_zone:"work-c2".into() })) });
        travel.target_pose.as_mut().unwrap().y_m = 0.0;
        travel.binding_sha256.clear();
        travel.binding_sha256 = Sha256::digest(travel.encode_to_vec()).to_vec();
        profile.skills.push(travel);
    }
    let config = configuration(&f, &profile, &metadata, &directory);
    let mut runtime = Runtime {
        directory: directory.clone(),
        evidence: evidence.clone(),
        binding: GatewayBinding {
            boot_id: f.boot,
            scope: config.scope.clone().unwrap(),
            run_epoch: 1,
            configuration_sha256: Sha256::digest(config.encode_to_vec()).into(),
            dt_numerator: 1,
            dt_denominator: 500,
        },
        generation: 1,
    };
    runtime.save("native-configuration.pb", &config);
    runtime.save("execution-profile.pb", &profile);
    let (mut operator, _) = GatewayClient::connect(&runtime.credentials("operator"))
        .await
        .unwrap();
    let ready = operator
        .request(Payload::Initialize(config.clone()))
        .await
        .unwrap();
    assert!(matches!(ready.result, Some(Reply::Ready(_))), "{ready:?}");
    native.request("settle", None);
    let mut document: Value = serde_json::from_slice(f.policy().exact_bytes()).unwrap();
    for s in document["sources"].as_array_mut().unwrap() {
        if s["source_actor_id"] == fixture::hex(f.source.as_bytes()) {
            s["allowed_event_types"]
                .as_array_mut()
                .unwrap()
                .push(json!("engram.swarm.restore.changed"));
        }
    }
    let source_bytes = serde_json::to_vec(&document).unwrap();
    let candidate =
        SourceAdmissionPolicySnapshot::compile(source_bytes.clone().into_boxed_slice()).unwrap();
    let source_sha = candidate.sha256().to_vec();
    let mut registry = vec![
        mission_schema_registration(),
        engram_core::event::action_outcome_schema_registration(),
    ];
    registry.extend(execution_schema_registrations());
    registry.push(engram_hub::mission::resting_restore_schema_registration());
    let mut owner = f.open_with_policy(&url, &registry, candidate).await;
    let mission = f.definition.scope.mission_id;
    owner
        .create(
            &actor(&f, ProcessRole::Operator, 1),
            &f.definition,
            "create",
        )
        .await
        .unwrap();
    owner
        .configure_execution(
            &actor(&f, ProcessRole::Operator, 1),
            mission,
            &profile,
            "profile",
        )
        .await
        .unwrap();
    f.configure_cedar(&mut owner, &profile).await;
    let mut delivery = runtime.delivery(&f);
    let original = Box::pin(effect(
        &runtime,
        &f,
        &profile,
        0,
        &mut owner,
        &mut delivery,
        &mut native,
    ))
    .await;
    let original_view = original_result(&mut owner, &f, 1).await;
    let originals = canonical(&admin, f.definition.scope.tenant_id).await;
    let old_native = reconciled(&runtime, &original.execution_id).await;
    let seals = directory.join("seals-a");
    private(&seals);
    let checkpoint = Uuid::now_v7();
    let seal = delivery
        .seal_checkpoint(
            &mut owner,
            &actor(&f, ProcessRole::Operator, 1),
            checkpoint,
            &seals,
        )
        .await
        .unwrap();
    runtime.save("seal-a-native.pb", seal.native());
    assert_eq!(seal.native().reports.len(), 1);
    let restart = directory.join("restart.json");
    std::fs::write(&restart,serde_json::to_vec(&json!({"configuration":evidence.join("native-configuration.pb"),"configuration_sha256":fixture::hex(&runtime.binding.configuration_sha256),"cut_sha256":fixture::hex(&seal.native().cut_sha256)})).unwrap()).unwrap();
    let replacement = native.request("reopen", Some(&restart));
    assert_eq!(replacement["original_exit_code"], -9);
    let newboot = Uuid::from_slice(&unhex(replacement["boot_id"].as_str().unwrap())).unwrap();
    assert_ne!(newboot, f.boot);
    drop(owner);
    let mut owner = f
        .open_with_policy(
            &url,
            &registry,
            SourceAdmissionPolicySnapshot::compile(source_bytes.into_boxed_slice()).unwrap(),
        )
        .await;
    assert_eq!(
        canonical(&admin, f.definition.scope.tenant_id).await,
        originals
    );
    Box::pin(restore(
        &runtime, &f, &profile, &seal, newboot, source_sha, &mut owner,
    ))
    .await;
    drop(delivery);
    runtime.binding.boot_id = newboot;
    runtime.generation = 2;
    assert_eq!(
        reconciled(&runtime, &original.execution_id).await,
        old_native
    );
    let mut delivery = runtime.delivery(&f);
    let fresh = Box::pin(effect(
        &runtime,
        &f,
        &profile,
        1,
        &mut owner,
        &mut delivery,
        &mut native,
    ))
    .await;
    assert_ne!(fresh.execution_id, original.execution_id);
    if moving {
        let travelled = Box::pin(effect(&runtime, &f, &profile, 2, &mut owner, &mut delivery, &mut native)).await;
        assert_ne!(travelled.execution_id, fresh.execution_id);
        runtime.save("travel-result.pb", &travelled);
    }
    let recovered = original_result(&mut owner, &f, 2).await;
    assert_eq!(recovered.original_receipt, original_view.original_receipt);
    assert_eq!(recovered.original_intent, original_view.original_intent);
    assert_eq!(recovered.summary, original_view.summary);
    assert_eq!(recovered.history, original_view.history);
    runtime.save("original-key-before.pb", &original_view);
    runtime.save("original-key-after.pb", &recovered);
    let after = canonical(&admin, f.definition.scope.tenant_id).await;
    for (id, bytes) in &originals {
        assert_eq!(after.get(id), Some(bytes), "old admitted Event changed");
    }
    assert_eq!(
        reconciled(&runtime, &original.execution_id).await,
        old_native
    );
    let seals = directory.join("seals-b");
    private(&seals);
    let checkpoint = Uuid::now_v7();
    // First capture a complete valid native cut; loss after capture must still refuse publication.
    let (mut freezing, _) = GatewayClient::connect(&runtime.credentials("operator"))
        .await
        .unwrap();
    let frozen = freezing
        .request(Payload::Freeze(demo::GatewayFreeze {
            checkpoint_id: checkpoint.as_bytes().to_vec(),
            configuration_sha256: runtime.binding.configuration_sha256.to_vec(),
            expected_generation: 2,
        }))
        .await
        .unwrap();
    assert!(matches!(frozen.result, Some(Reply::FrozenCut(_))));
    // Even exact canonical history cannot substitute for an available original terminal cut.
    let first_motion: Value =
        serde_json::from_slice(&std::fs::read(evidence.join("motion-0.json")).unwrap()).unwrap();
    let cut_file = directory.join("checkpoints").join(format!(
        "{}.bin",
        first_motion["checkpoint_sha256"].as_str().unwrap()
    ));
    let held = cut_file.with_extension("held-test");
    std::fs::rename(&cut_file, &held).unwrap();
    assert!(delivery
        .seal_checkpoint(
            &mut owner,
            &actor(&f, ProcessRole::Operator, 2),
            checkpoint,
            &seals
        )
        .await
        .is_err());
    assert!(!seals.join(format!("{}.seal", checkpoint.simple())).exists());
    assert_eq!(canonical(&admin, f.definition.scope.tenant_id).await, after);
    std::fs::rename(&held, &cut_file).unwrap();
    let resealed = delivery
        .seal_checkpoint(
            &mut owner,
            &actor(&f, ProcessRole::Operator, 2),
            checkpoint,
            &seals,
        )
        .await
        .unwrap();
    assert_eq!(resealed.native().reports.len(), if moving {3} else {2});
    assert_eq!(resealed.native().original_boot_id, newboot.as_bytes());
    let checked = delivery
        .recheck_checkpoint(
            &mut owner,
            &actor(&f, ProcessRole::Operator, 2),
            checkpoint,
            &seals,
        )
        .await
        .unwrap();
    assert_eq!(checked.sha256(), resealed.sha256());
    assert_eq!(canonical(&admin, f.definition.scope.tenant_id).await, after);
    runtime.save("seal-b-native.pb", resealed.native());
    runtime.save("original-result.pb", &original);
    runtime.save("replacement-result.pb", &fresh);
    std::fs::write(evidence.join("restore-result.json"),serde_json::to_vec_pretty(&json!({"original_boot":f.boot,"replacement_boot":newboot,"native_exit":-9,"reports":resealed.native().reports.len(),"moving_continuation":moving,"original_events_preserved":originals.len(),"recheck_no_event_append":true,"original_native_report_sha256":fixture::hex(&Sha256::digest(&old_native)),"seal_a":fixture::hex(&seal.sha256()),"seal_b":fixture::hex(&resealed.sha256()),"scope":if moving {"Resting three-task fixture with actual replacement travel to existing work-c2; held/service/LIVE not qualified"} else {"resting two-task fixture; replacement effect is newly verified bounded stop, not restored travel; held/service/LIVE not qualified"}})).unwrap()).unwrap();
}

fn configuration(
    f: &fixture::Fixture,
    p: &demo::SimulationExecutionProfile,
    m: &Value,
    directory: &Path,
) -> demo::GatewayInitialize {
    let s = &f.definition.scope;
    let robot = f.definition.robot_ids[0];
    demo::GatewayInitialize {
        scope: Some(demo::Scope {
            tenant_id: s.tenant_id.as_bytes().to_vec(),
            site_id: s.site_id.as_bytes().to_vec(),
            mission_id: s.mission_id.as_bytes().to_vec(),
            run_id: s.run_id.as_bytes().to_vec(),
            purpose: s.purpose.clone(),
        }),
        run_epoch: 1,
        scene_sha256: p.scene_sha256.clone(),
        source_profile_sha256: p.physics_profile_sha256.clone(),
        model_sha256: unhex(m["model_sha256"].as_str().unwrap()),
        static_scene_sha256: unhex(m["static_scene_sha256"].as_str().unwrap()),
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
        skills: p
            .skills
            .iter()
            .map(|b| {
                let mut resources = f
                    .definition
                    .tasks
                    .iter()
                    .find(|t| t.task_name == b.task_name)
                    .unwrap()
                    .resources
                    .clone();
                resources.extend([format!("task.{}", b.task_name), format!("robot.{robot}")]);
                resources.sort();
                demo::GatewaySkillBinding {
                    binding: Some(b.clone()),
                    resources,
                }
            })
            .collect(),
        max_lease_duration_ns: p.max_lease_duration_ns,
        ..Default::default()
    }
}
async fn canonical(
    admin: &tokio_postgres::Client,
    tenant: Uuid,
) -> std::collections::BTreeMap<Uuid, Vec<u8>> {
    admin.query("SELECT event_id,protobuf FROM engram.event_admission_records WHERE tenant_id=$1 ORDER BY event_id",&[&tenant]).await.unwrap().iter().map(|r|(r.get(0),r.get(1))).collect()
}
async fn reconciled(runtime: &Runtime, execution: &[u8]) -> Vec<u8> {
    let (mut client, _) = GatewayClient::connect(&runtime.credentials("driver"))
        .await
        .unwrap();
    let reply = client
        .request(Payload::Reconcile(demo::GatewayReconcile {
            execution_ids: vec![execution.to_vec()],
        }))
        .await
        .unwrap();
    let Some(Reply::Reports(reports)) = reply.result else {
        panic!("{reply:?}")
    };
    reports.encode_to_vec()
}

#[allow(
    clippy::too_many_lines,
    reason = "one actual bounded effect through public owner, native and observation seams"
)]
async fn effect(
    runtime: &Runtime,
    f: &fixture::Fixture,
    profile: &demo::SimulationExecutionProfile,
    index: usize,
    owner: &mut MissionStore<'_>,
    delivery: &mut NativeMissionDriver,
    native: &mut gateway::Capture,
) -> demo::IntentReceipt {
    let mission = f.definition.scope.mission_id;
    let robot = f.definition.robot_ids[0];
    let task = &profile.skills[index].task_name;
    let generation = runtime.generation;
    let state = owner
        .read(&actor(f, ProcessRole::Operator, generation), mission)
        .await
        .unwrap();
    let mut intent = f.intent(&format!("assign-{index}"), true);
    intent.expected_revisions[0].aggregate = format!("task.{task}");
    intent.expected_revisions[0].revision = state.tasks[task].revision;
    intent.expected_revisions[1].revision = state.robots[&robot];
    let Some(demo::worker_intent::Operation::Assignment(a)) = &mut intent.operation else {
        unreachable!()
    };
    a.task_name.clone_from(task);
    owner
        .assign(&actor(f, ProcessRole::Supervisor, generation), &intent)
        .await
        .unwrap();
    let state = owner
        .read(&actor(f, ProcessRole::Operator, generation), mission)
        .await
        .unwrap();
    intent.idempotency_key = format!("navigate-{index}");
    intent.expected_revisions[0].revision = state.tasks[task].revision;
    intent.expected_revisions[1].revision = state.robots[&robot];
    intent.operation = Some(demo::worker_intent::Operation::Skill(demo::SkillIntent {
        task_name: task.clone(),
        robot_id: robot.as_bytes().to_vec(),
        request: profile.skills[index].request.clone(),
        stage_name: String::new(),
    }));
    let requested = owner
        .request_skill(
            &actor(f, ProcessRole::Worker, generation),
            &intent,
            &runtime.session(robot).await,
        )
        .await
        .unwrap();
    assert!(
        !requested.execution_id.is_empty(),
        "nonexecutable: {requested:?}"
    );
    let execution = Uuid::from_slice(&requested.execution_id).unwrap();
    let command = owner
        .dispatch_command(
            &actor(f, ProcessRole::Driver, generation),
            mission,
            execution,
            &runtime.session(robot).await,
        )
        .await
        .unwrap();
    assert_eq!(
        command.lease.as_ref().unwrap().gateway_boot_id,
        runtime.binding.boot_id.as_bytes()
    );
    runtime.save(&format!("command-{index}.pb"), &command);
    let path = runtime.evidence.join(format!("command-{index}.pb"));
    let captured = native.request("execute", Some(&path));
    std::fs::write(
        runtime.evidence.join(format!("motion-{index}.json")),
        serde_json::to_vec_pretty(&captured).unwrap(),
    )
    .unwrap();
    assert_eq!(captured["phase"], "ADAPTER_PHASE_COMPLETED");
    if index == 0 {
        assert!(captured["displacement_m"].as_f64().unwrap() > 3.9);
    } else if index == 2 {
        assert!(captured["displacement_m"].as_f64().unwrap() > 1.9);
    }
    assert!(delivery.poll(owner).await.unwrap().admitted_reports >= 2);
    let verifier_actor = actor(f, ProcessRole::Verifier, generation);
    let unknown = owner
        .verify_execution(
            &verifier_actor,
            mission,
            execution,
            &[],
            &runtime.session(robot).await,
            &runtime.directory,
            &format!("unknown-{index}"),
        )
        .await
        .unwrap();
    assert_eq!(unknown.verdict, demo::EffectVerdict::Unknown as i32);
    let path = runtime.directory.join(format!("observations-{generation}-{index}"));
    private(&path);
    let s = &f.definition.scope;
    let sensor = AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        f.sensor,
        ProcessRole::Driver,
        generation,
    )
    .unwrap();
    let mut collector = NativeOdometryCollector::open(
        runtime.bound(),
        runtime.credentials("driver"),
        vec![OdometrySource {
            robot_id: robot,
            sensor_name: "C1.odometry".into(),
            actor: sensor,
            source: source(f.sensor, 3),
        }],
        &path,
    )
    .unwrap();
    let mut window = collector
        .poll(owner, robot, execution, &runtime.directory)
        .await
        .unwrap();
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        window = collector
            .poll(owner, robot, execution, &runtime.directory)
            .await
            .unwrap();
    }
    let verified = owner
        .verify_execution(
            &verifier_actor,
            mission,
            execution,
            &window.observation_ids,
            &window.session,
            &runtime.directory,
            &format!("verified-{index}"),
        )
        .await
        .unwrap();
    assert_eq!(
        verified.verdict,
        demo::EffectVerdict::Verified as i32,
        "{verified:?}"
    );
    assert_eq!(
        owner
            .request_skill(
                &actor(f, ProcessRole::Worker, generation),
                &intent,
                &runtime.session(robot).await
            )
            .await
            .unwrap(),
        requested
    );
    assert_eq!(
        owner
            .verify_execution(
                &verifier_actor,
                mission,
                execution,
                &window.observation_ids,
                &window.session,
                &runtime.directory,
                &format!("verified-{index}")
            )
            .await
            .unwrap(),
        verified
    );
    runtime.save(&format!("verified-{index}.pb"), &verified);
    requested
}

#[allow(
    clippy::too_many_lines,
    reason = "exact actual owner/native phase boundary and original receipt retries"
)]
async fn restore(
    runtime: &Runtime,
    f: &fixture::Fixture,
    profile: &demo::SimulationExecutionProfile,
    seal: &CheckpointSeal,
    newboot: Uuid,
    source_sha: Vec<u8>,
    owner: &mut MissionStore<'_>,
) {
    let mission = f.definition.scope.mission_id;
    let mut policy = f.cedar_policy(profile);
    policy.policy_epoch = 2;
    policy.cedar_policy_text = policy
        .cedar_policy_text
        .replace(&f.boot.to_string(), &newboot.to_string())
        .replace(
            "\"coordinator_generation\":\"1\"",
            "\"coordinator_generation\":\"2\"",
        );
    let binding = demo::SimulationRestoreBinding {
        schema_version: "engram.swarm-demo/resting-restore.v1".into(),
        transition_id: Uuid::now_v7().as_bytes().to_vec(),
        scope: Some(runtime.binding.scope.clone()),
        frozen_cut: Some(seal.native().clone()),
        seal_sha256: seal.sha256().to_vec(),
        canonical_mission_sequence: seal.watermark().mission_sequence,
        canonical_watermark_sha256: seal.watermark().sha256.to_vec(),
        expected_generation: 1,
        next_generation: 2,
        replacement_boot_id: newboot.as_bytes().to_vec(),
        execution_profile_sha256: Sha256::digest(profile.encode_to_vec()).to_vec(),
        expected_policy_epoch: 1,
        next_policy_epoch: 2,
        replacement_policy_sha256: Sha256::digest(policy.encode_to_vec()).to_vec(),
        source_policy_sha256: source_sha,
        authority_epoch: profile.authority_epoch,
    };
    runtime.save("restore-binding.pb", &binding);
    runtime.save("replacement-policy.pb", &policy);
    let begun = owner
        .begin_resting_restore(&actor(f, ProcessRole::Operator, 1), &binding, "begin")
        .await
        .unwrap();
    let current = actor(f, ProcessRole::Operator, 2);
    presentation(
        owner,
        &current,
        mission,
        "Resting restore begun; dispatch blocked",
    )
    .await;
    let (mut operator, hello) = GatewayClient::connect(&runtime.credentials("operator"))
        .await
        .unwrap();
    assert_eq!(operator.boot_id(), newboot.as_bytes());
    assert!(hello.initialized);
    let prepare = demo::GatewayRestoreTransition {
        binding: Some(binding.clone()),
        phase: demo::GatewayRestorePhase::Prepare as i32,
        ..Default::default()
    };
    let reply = operator
        .request(Payload::RestoreTransition(prepare.clone()))
        .await
        .unwrap();
    assert!(reply.status.as_ref().unwrap().dispatch_fault);
    let Some(Reply::Restored(prepared)) = reply.result else {
        panic!("{reply:?}")
    };
    assert!(prepared.dispatch_blocked);
    runtime.save("prepared.pb", &prepared);
    let committed = demo::SimulationRestoreCommitted {
        binding: Some(binding.clone()),
        replacement_policy: Some(policy),
        prepared: Some(prepared),
    };
    let commit = owner
        .commit_resting_restore(&current, &committed, "commit")
        .await
        .unwrap();
    let status = owner
        .resting_restore_status(&current, mission)
        .await
        .unwrap();
    presentation(
        owner,
        &current,
        mission,
        "Resting restore committed; activation pending",
    )
    .await;
    // COMMIT changes boot/policy but may not issue a fresh command before ACTIVATE acknowledgement.
    let blocked = owner
        .replace_supervisor_at(
            &current,
            mission,
            f.definition.supervisor_actor_id,
            2,
            "commit-race",
        )
        .await;
    assert_eq!(blocked, Err(MissionError::ResourceBusy));
    let activate = demo::GatewayRestoreTransition {
        binding: Some(binding),
        phase: demo::GatewayRestorePhase::Activate as i32,
        canonical_commit_event_id: status.commit_event_id.unwrap().as_bytes().to_vec(),
        canonical_commit_event_sha256: status.commit_event_sha256.unwrap().to_vec(),
    };
    let reply = operator
        .request(Payload::RestoreTransition(activate.clone()))
        .await
        .unwrap();
    assert!(!reply.status.as_ref().unwrap().dispatch_fault);
    let Some(Reply::Restored(activated)) = reply.result else {
        panic!("{reply:?}")
    };
    assert!(!activated.dispatch_blocked);
    runtime.save("activated.pb", &activated);
    let duplicate = operator
        .request(Payload::RestoreTransition(activate))
        .await
        .unwrap();
    assert_eq!(duplicate.result, Some(Reply::Restored(activated.clone())));
    let ack = demo::SimulationRestoreActivated {
        transition_id: committed.binding.as_ref().unwrap().transition_id.clone(),
        activated: Some(activated),
    };
    owner
        .acknowledge_resting_restore(&current, mission, &ack, "activated")
        .await
        .unwrap();
    presentation(
        owner,
        &current,
        mission,
        "Resting restore activation acknowledged",
    )
    .await;
    assert_eq!(
        owner
            .begin_resting_restore(&current, committed.binding.as_ref().unwrap(), "begin")
            .await
            .unwrap(),
        begun
    );
    assert_eq!(
        owner
            .commit_resting_restore(&current, &committed, "commit")
            .await
            .unwrap(),
        commit
    );
}

async fn original_result(
    owner: &mut MissionStore<'_>,
    f: &fixture::Fixture,
    generation: u64,
) -> demo::MissionResult {
    let result = owner
        .read_result(
            &actor(f, ProcessRole::Worker, generation),
            &demo::MissionResultRequest {
                mission_id: f.definition.scope.mission_id.as_bytes().to_vec(),
                selector: Some(demo::mission_result_request::Selector::IdempotencyKey(
                    "navigate-0".into(),
                )),
                max_items: 64,
                max_response_bytes: 65536,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(result.found && result.original_receipt.is_some() && result.summary.is_some());
    result
}

async fn presentation(
    owner: &mut MissionStore<'_>,
    operator: &AuthenticatedActor,
    mission: Uuid,
    expected: &str,
) {
    let state = owner.read(operator, mission).await.unwrap();
    let view = owner.read_presentation(operator, mission).await.unwrap();
    assert_eq!(view.state, state);
    let event = view.events.last().unwrap();
    assert_eq!(event.cursor, state.mission_sequence);
    assert_eq!(event.summary, expected);
    assert_eq!(event.kind, "restore");
    assert!(event.subject_name.is_empty());
    assert_eq!(owner.read(operator, mission).await.unwrap(), state);
}
