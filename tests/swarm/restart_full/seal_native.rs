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
use engram_hub::mission::{execution_schema_registrations, mission_schema_registration};
use engram_inspector_api::swarm::{
    driver::{DriverReportSource, FrozenCheckpointHost, NativeMissionDriver},
    gateway::{GatewayBinding, GatewayClient, GatewayCredentials, NativeGatewayClockSource},
    mission::GatewayClockSource,
};
use engram_mission::MissionError;
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;
fn hex(value: &[u8]) -> String {
    let mut result = String::with_capacity(value.len() * 2);
    for byte in value {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}
fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}
#[tokio::test]
#[ignore = "requires owned PostgreSQL and native MuJoCo through seal_run.py"]
#[allow(
    clippy::too_many_lines,
    reason = "one real native and canonical recovery boundary with exact failure and retry evidence"
)]
async fn frozen_original_reports_seal_and_recheck_the_same_canonical_cut() {
    Box::pin(qualify(false)).await;
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and actual native kill/reopen through seal_run.py"]
async fn replacement_frozen_host_rechecks_original_seal_without_new_authority() {
    Box::pin(qualify(true)).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "one actual owned native and canonical fixture with original and replacement-host checks"
)]
async fn qualify(replace_host: bool) {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let evidence = std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap();
    let mut f = fixture::Fixture::new();
    let suffix = Uuid::now_v7().simple().to_string();
    let directory = workspace
        .join(".cache/gw")
        .join(format!("seal-{}", &suffix[16..]));
    std::fs::write(
        Path::new(&evidence).join("private-runtime.root"),
        directory.to_str().unwrap(),
    )
    .unwrap();
    let mut native = gateway::Capture::start_script(
        &workspace,
        &directory,
        &json!({"operator":f.definition.operator_actor_id.to_string(),"driver":f.driver.to_string(),"export_client_credentials":true}),
        if replace_host {
            "tests/swarm/restart_full/reopen_bridge.py"
        } else {
            "tests/swarm/g1/gateway_bridge.py"
        },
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
    let registry = Box::leak(registry.into_boxed_slice());
    let mut store = f.open(&url, registry).await;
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
        idempotency_key: "seal-original".into(),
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
    assert_eq!(
        delivery
            .poll(&mut *owner.lock().await)
            .await
            .unwrap()
            .dispatched
            .len(),
        1
    );
    let seals = directory.join("seals");
    std::fs::create_dir(&seals).unwrap();
    std::fs::set_permissions(&seals, std::fs::Permissions::from_mode(0o700)).unwrap();
    let checkpoint = Uuid::now_v7();
    let seal = delivery
        .seal_checkpoint(&mut *owner.lock().await, &actor, checkpoint, &seals)
        .await
        .unwrap();
    assert_eq!(seal.native().reports.len(), 1);
    assert_eq!(seal.native().reports[0].execution_id, receipt.execution_id);
    assert_eq!(seal.native().original_boot_id, f.boot.as_bytes());
    let checked = delivery
        .recheck_checkpoint(&mut *owner.lock().await, &actor, checkpoint, &seals)
        .await
        .unwrap();
    assert_eq!(seal.sha256(), checked.sha256());
    assert_eq!(seal.watermark(), checked.watermark());
    let retried = delivery
        .seal_checkpoint(&mut *owner.lock().await, &actor, checkpoint, &seals)
        .await
        .unwrap();
    assert_eq!(seal.sha256(), retried.sha256());
    let file = seals.join(format!("{}.seal", checkpoint.simple()));
    let sealed_bytes = std::fs::read(&file).unwrap();
    if replace_host {
        let restart = directory.join("restart.json");
        std::fs::write(
            &restart,
            serde_json::to_vec(&json!({
                "configuration":Path::new(&evidence).join("native-configuration.pb"),
                "configuration_sha256": hex(&Sha256::digest(config.encode_to_vec())),
                "cut_sha256": hex(&seal.native().cut_sha256),
            }))
            .unwrap(),
        )
        .unwrap();
        let replacement = native.request("reopen", Some(&restart));
        let transport_boot_id =
            Uuid::from_slice(&unhex(replacement["boot_id"].as_str().unwrap())).unwrap();
        assert_ne!(transport_boot_id, f.boot);
        let fresh: Value = serde_json::from_slice(
            &std::fs::read(directory.join("native-client.private.json")).unwrap(),
        )
        .unwrap();
        let replacement_credentials = GatewayCredentials {
            socket_path: directory.join("gateway.sock"),
            credential_name: "operator".into(),
            secret: unhex(fresh["keys"]["operator"].as_str().unwrap())
                .try_into()
                .unwrap(),
            peer_uid: fresh["peer_uid"].as_u64().unwrap().try_into().unwrap(),
        };
        let checked = delivery
            .recheck_checkpoint_on_frozen_host(
                &mut *owner.lock().await,
                &actor,
                checkpoint,
                &seals,
                FrozenCheckpointHost {
                    credentials: &replacement_credentials,
                    transport_boot_id,
                },
            )
            .await
            .unwrap();
        assert_eq!(checked.sha256(), seal.sha256());
        assert_eq!(checked.native(), seal.native());
        assert_eq!(checked.watermark(), seal.watermark());
        assert_eq!(std::fs::read(&file).unwrap(), sealed_bytes);
        let retained_watermark = owner
            .lock()
            .await
            .checkpoint_watermark(&actor, mission, None)
            .await
            .unwrap();
        assert_eq!(
            &retained_watermark,
            seal.watermark(),
            "read-only replacement check cannot admit Events"
        );
        for expected_boot in [Uuid::nil(), f.boot, Uuid::now_v7()] {
            let refused = delivery
                .recheck_checkpoint_on_frozen_host(
                    &mut *owner.lock().await,
                    &actor,
                    checkpoint,
                    &seals,
                    FrozenCheckpointHost {
                        credentials: &replacement_credentials,
                        transport_boot_id: expected_boot,
                    },
                )
                .await
                .unwrap_err();
            assert_eq!(
                refused,
                if expected_boot.is_nil() || expected_boot == f.boot {
                    MissionError::InvalidArgument
                } else {
                    MissionError::InvalidStoredState
                }
            );
        }
        assert_eq!(
            delivery
                .recheck_checkpoint_on_frozen_host(
                    &mut *owner.lock().await,
                    &f.actor(ProcessRole::Worker),
                    checkpoint,
                    &seals,
                    FrozenCheckpointHost {
                        credentials: &replacement_credentials,
                        transport_boot_id
                    },
                )
                .await
                .unwrap_err(),
            MissionError::ScopeDenied
        );
        assert!(
            delivery
                .recheck_checkpoint(&mut *owner.lock().await, &actor, checkpoint, &seals)
                .await
                .is_err(),
            "strict original-host wrapper must not attach replacement transport"
        );
        // Validly framed retained-file corruption still cannot relabel the original cut.
        for original in [
            &seal.native().cut_sha256[..],
            &seal.native().original_boot_id[..],
        ] {
            let position = sealed_bytes
                .windows(original.len())
                .position(|v| v == original)
                .unwrap();
            let mut changed = sealed_bytes.clone();
            changed[position] ^= 1;
            std::fs::write(&file, changed).unwrap();
            assert_eq!(
                delivery
                    .recheck_checkpoint_on_frozen_host(
                        &mut *owner.lock().await,
                        &actor,
                        checkpoint,
                        &seals,
                        FrozenCheckpointHost {
                            credentials: &replacement_credentials,
                            transport_boot_id
                        },
                    )
                    .await
                    .unwrap_err(),
                MissionError::StaleRevision
            );
        }
        let configuration_hash = Sha256::digest(config.encode_to_vec());
        let position = sealed_bytes
            .windows(32)
            .position(|v| v == configuration_hash.as_slice())
            .unwrap();
        let mut changed = sealed_bytes.clone();
        changed[position] ^= 1;
        std::fs::write(&file, changed).unwrap();
        assert_eq!(
            delivery
                .recheck_checkpoint_on_frozen_host(
                    &mut *owner.lock().await,
                    &actor,
                    checkpoint,
                    &seals,
                    FrozenCheckpointHost {
                        credentials: &replacement_credentials,
                        transport_boot_id
                    },
                )
                .await
                .unwrap_err(),
            MissionError::InvalidStoredState
        );
        std::fs::write(&file, &sealed_bytes).unwrap();
        let retried = delivery
            .recheck_checkpoint_on_frozen_host(
                &mut *owner.lock().await,
                &actor,
                checkpoint,
                &seals,
                FrozenCheckpointHost {
                    credentials: &replacement_credentials,
                    transport_boot_id,
                },
            )
            .await
            .unwrap();
        assert_eq!(retried.sha256(), seal.sha256());
        owner
            .lock()
            .await
            .replace_supervisor(
                &actor,
                mission,
                f.definition.supervisor_actor_id,
                "replacement-history-ahead",
            )
            .await
            .unwrap();
        assert_eq!(
            delivery
                .recheck_checkpoint_on_frozen_host(
                    &mut *owner.lock().await,
                    &actor,
                    checkpoint,
                    &seals,
                    FrozenCheckpointHost {
                        credentials: &replacement_credentials,
                        transport_boot_id
                    },
                )
                .await
                .unwrap_err(),
            MissionError::StaleGeneration
        );
        let current_operator = engram_hub::mission::AuthenticatedActor::from_authenticated_session(
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            f.definition.operator_actor_id,
            ProcessRole::Operator,
            2,
        )
        .unwrap();
        assert_eq!(
            delivery
                .recheck_checkpoint_on_frozen_host(
                    &mut *owner.lock().await,
                    &current_operator,
                    checkpoint,
                    &seals,
                    FrozenCheckpointHost {
                        credentials: &replacement_credentials,
                        transport_boot_id
                    },
                )
                .await
                .unwrap_err(),
            MissionError::StaleRevision
        );
        assert_eq!(std::fs::read(&file).unwrap(), sealed_bytes);
        let unchanged_native = native.request("unchanged", None);
        assert_eq!(
            unchanged_native["database_sha256"],
            replacement["retained_database_sha256"]
        );
        std::fs::write(
            Path::new(&evidence).join("replacement-host.json"),
            serde_json::to_vec_pretty(&replacement).unwrap(),
        )
        .unwrap();
        std::fs::write(
            Path::new(&evidence).join("sealed-native.pb"),
            seal.native().encode_to_vec(),
        )
        .unwrap();
        std::fs::write(
            Path::new(&evidence).join("seal-original-receipt.pb"),
            receipt.encode_to_vec(),
        )
        .unwrap();
        return;
    }
    assert_eq!(
        std::fs::read_dir(&seals).unwrap().count(),
        2,
        "no visible staging file after commit"
    );
    assert_eq!(
        delivery
            .recheck_checkpoint(
                &mut *owner.lock().await,
                &f.actor(ProcessRole::Worker),
                checkpoint,
                &seals
            )
            .await
            .unwrap_err(),
        MissionError::ScopeDenied
    );
    let missing = directory.join("missing-seal");
    std::fs::create_dir(&missing).unwrap();
    std::fs::set_permissions(&missing, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(delivery
        .recheck_checkpoint(&mut *owner.lock().await, &actor, checkpoint, &missing)
        .await
        .is_err());
    assert_eq!(
        std::fs::read_dir(&missing).unwrap().count(),
        0,
        "recheck must not initialize files"
    );
    std::fs::write(&file, &sealed_bytes[..sealed_bytes.len() / 2]).unwrap();
    assert!(delivery
        .recheck_checkpoint(&mut *owner.lock().await, &actor, checkpoint, &seals)
        .await
        .is_err());
    std::fs::write(&file, &sealed_bytes).unwrap();
    let partial = directory.join("partial-seal");
    std::fs::create_dir(&partial).unwrap();
    std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::copy(seals.join("binding.bin"), partial.join("binding.bin")).unwrap();
    let staged = partial.join(format!("{}.seal.pending", checkpoint.simple()));
    std::fs::write(&staged, b"partial crash bytes").unwrap();
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(delivery
        .seal_checkpoint(&mut *owner.lock().await, &actor, checkpoint, &partial)
        .await
        .is_err());
    assert_eq!(std::fs::read(&staged).unwrap(), b"partial crash bytes");
    assert!(!partial
        .join(format!("{}.seal", checkpoint.simple()))
        .exists());
    // Same private fixture: a fully synced staging file may finish its atomic publication.
    std::fs::write(&staged, &sealed_bytes).unwrap();
    let recovered = delivery
        .seal_checkpoint(&mut *owner.lock().await, &actor, checkpoint, &partial)
        .await
        .unwrap();
    assert_eq!(recovered.sha256(), seal.sha256());
    owner
        .lock()
        .await
        .replace_supervisor(
            &actor,
            mission,
            f.definition.supervisor_actor_id,
            "seal-history-ahead",
        )
        .await
        .unwrap();
    assert_eq!(
        delivery
            .recheck_checkpoint(&mut *owner.lock().await, &actor, checkpoint, &seals)
            .await
            .unwrap_err(),
        MissionError::StaleGeneration
    );
    assert_eq!(
        std::fs::read(&file).unwrap(),
        sealed_bytes,
        "new canonical history cannot rewrite the cut"
    );
    let mut changed_policy: Value = serde_json::from_slice(f.policy().exact_bytes()).unwrap();
    changed_policy["policy_epoch"] = json!(2);
    let changed_policy = engram_core::source_admission::SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&changed_policy)
            .unwrap()
            .into_boxed_slice(),
    )
    .unwrap();
    let changed_owner = engram_hub::mission::MissionStore::reopen_local_candidate(
        &url,
        engram_hub::mission::OwnerConfiguration {
            tenant_id: s.tenant_id,
            site_id: s.site_id,
            purpose: s.purpose.clone(),
            source_actor_id: f.source,
            operator_actor_id: f.definition.operator_actor_id,
        },
        registry,
        changed_policy,
        ed25519_dalek::SigningKey::from_bytes(&[1; 32]),
        engram_core::signature::KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap(),
    )
    .await;
    assert!(
        matches!(changed_owner, Err(MissionError::AdmissionDenied)),
        "changed source policy must fail before a replacement owner can recheck"
    );
    let next_operator = engram_hub::mission::AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        f.definition.operator_actor_id,
        ProcessRole::Operator,
        2,
    )
    .unwrap();
    assert_eq!(
        delivery
            .recheck_checkpoint(&mut *owner.lock().await, &next_operator, checkpoint, &seals)
            .await
            .unwrap_err(),
        MissionError::StaleRevision
    );
    assert_eq!(
        std::fs::read(&file).unwrap(),
        sealed_bytes,
        "source refusal cannot rewrite the seal"
    );
    std::fs::write(
        Path::new(&evidence).join("sealed-native.pb"),
        seal.native().encode_to_vec(),
    )
    .unwrap();
    std::fs::write(
        Path::new(&evidence).join("seal-original-receipt.pb"),
        receipt.encode_to_vec(),
    )
    .unwrap();
    drop(delivery);
    drop(native);
}
