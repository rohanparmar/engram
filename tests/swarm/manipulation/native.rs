//! Actual native single-arm manipulation, production delivery/collector and owned `PostgreSQL` Outcome.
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
    construction_execution_schema_registrations, execution_schema_registrations,
    manipulation_execution_schema_registrations, mission_schema_registration,
    mixed_execution_schema_registrations, service_execution_schema_registrations,
};
use engram_hub::mission::{CustodyStatus, GatewaySession};
use engram_inspector_api::swarm::{
    driver::{DriverReportSource, NativeMissionDriver, NativeOdometryCollector, OdometrySource},
    gateway::{GatewayBinding, GatewayClient, GatewayCredentials},
};
use engram_mission::{MissionError, MissionSnapshot, TaskDefinition};
#[path = "driver_sweep.rs"]
mod driver_sweep;
#[path = "owner_fixture.rs"]
mod owner_fixture;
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

fn intent(
    f: &fixture::Fixture,
    state: &MissionSnapshot,
    b: &demo::SimulationSkillBinding,
    assignment: bool,
    key: &str,
) -> demo::WorkerIntent {
    let robot = f.definition.robot_ids[0];
    demo::WorkerIntent {
        schema_version: if !assignment && b.stage.is_some() {
            "engram.swarm-demo/intent.v2"
        } else {
            "engram.swarm-demo/intent.v1"
        }
        .into(),
        mission_id: f.definition.scope.mission_id.as_bytes().to_vec(),
        idempotency_key: key.into(),
        expected_revisions: vec![
            demo::AggregateRevision {
                aggregate: format!("task.{}", b.task_name),
                revision: state.tasks[&b.task_name].revision,
            },
            demo::AggregateRevision {
                aggregate: format!("robot.{robot}"),
                revision: state.robots[&robot],
            },
        ],
        operation: Some(if assignment {
            demo::worker_intent::Operation::Assignment(demo::AssignmentIntent {
                task_name: b.task_name.clone(),
                robot_id: robot.as_bytes().to_vec(),
            })
        } else {
            demo::worker_intent::Operation::Skill(demo::SkillIntent {
                stage_name: b
                    .stage
                    .as_ref()
                    .map_or_else(String::new, |s| s.stage_name.clone()),
                task_name: b.task_name.clone(),
                robot_id: robot.as_bytes().to_vec(),
                request: b.request.clone(),
            })
        }),
    }
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and actual authenticated native single-arm world"]
async fn native_pickup_place_proves_exclusive_custody_from_original_public_evidence() {
    Box::pin(qualify(3, false)).await;
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and actual authenticated native mixed-profile world"]
async fn mixed_profile_preserves_canonical_pickup_place_custody_and_replay() {
    Box::pin(qualify(4, false)).await;
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and actual authenticated native staged world"]
async fn stages_keep_parent_running_until_verified_placement() {
    Box::pin(qualify(5, false)).await;
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and actual authenticated native full-contract world"]
async fn full_contract_preserves_original_staged_custody_and_v6_replay() {
    Box::pin(qualify(6, false)).await;
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL and an actual native retained-cut fault"]
async fn verified_stage_still_reconciles_lost_cut_and_refuses_new_native_authority() {
    Box::pin(qualify(6, true)).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "one public owner to native grasp evidence and canonical custody scenario"
)]
async fn qualify(version: u32, lose_verified_cut: bool) {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let evidence =
        Path::new(&std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap()).join(match version {
            6 if lose_verified_cut => "full-contract-cut-loss",
            6 => "full-contract",
            5 => "staged",
            4 => "mixed",
            _ => "native",
        });
    std::fs::create_dir_all(&evidence).unwrap();
    let mut f = fixture::Fixture::new();
    f.definition.tasks = vec![
        TaskDefinition {
            task_name: "pickup".into(),
            resources: vec!["asset.solar-01.mast".into(), "mechanism.A1.arm".into()],
        },
        TaskDefinition {
            task_name: "place".into(),
            resources: vec![
                "asset.solar-01.mast".into(),
                "mate.solar-01.base-to-mast".into(),
                "mechanism.A1.arm".into(),
            ],
        },
    ];
    if version >= 5 {
        f.definition.tasks = vec![TaskDefinition {
            task_name: "install-mast".into(),
            resources: vec![
                "asset.solar-01.mast".into(),
                "mate.solar-01.base-to-mast".into(),
                "mechanism.A1.arm".into(),
            ],
        }];
    }
    let directory = Path::new("/tmp").canonicalize().unwrap().join(format!(
        "engram-manip-{}",
        &Uuid::now_v7().simple().to_string()[16..]
    ));
    let mut native = gateway::Capture::start_script(
        &workspace,
        &directory,
        &json!({"operator":f.definition.operator_actor_id.to_string(),"driver":f.driver.to_string(),"export_client_credentials":true}),
        "tests/swarm/manipulation/gateway_capture.py",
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
    let mut profile = owner_fixture::profile(&f, &url).await;
    if version >= 4 {
        profile.schema_version = format!("engram.swarm-demo/execution-profile.v{version}");
    }
    if version == 6 {
        profile.max_lease_duration_ns = 180_000_000_000;
        for binding in &mut profile.skills {
            binding.manipulation.as_mut().unwrap().max_wall_duration_ns = 180_000_000_000;
        }
    }
    if version >= 5 {
        for (index, binding) in profile.skills.iter_mut().enumerate() {
            binding.stage = Some(demo::SimulationTaskStage {
                stage_name: binding.task_name.clone(),
                required_predecessors: if index == 0 {
                    vec![]
                } else {
                    vec!["pickup".into()]
                },
                expected_predicate: if index == 0 {
                    "simulation.part-held-stopped"
                } else {
                    "simulation.part-supported-released"
                }
                .into(),
                completes_task: index == 1,
            });
            binding.task_name = "install-mast".into();
            binding.binding_sha256.clear();
            binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
        }
    }
    let robot = f.definition.robot_ids[0];
    let s = &f.definition.scope;
    let mission = s.mission_id;
    let config = demo::GatewayInitialize {
        execution_profile_version: profile.schema_version.clone(),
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
                robot_id: if name == "A1" { robot } else { Uuid::now_v7() }
                    .as_bytes()
                    .to_vec(),
                robot_name: name.into(),
                assignment_fence: 1,
            })
            .collect(),
        skills: profile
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
                resources.extend([format!("robot.{robot}"), format!("task.{}", b.task_name)]);
                resources.sort();
                demo::GatewaySkillBinding {
                    binding: Some(b.clone()),
                    resources,
                }
            })
            .collect(),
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
    registry.extend(manipulation_execution_schema_registrations());
    if version >= 4 {
        registry.extend(mixed_execution_schema_registrations());
        if version >= 5 {
            registry.extend(construction_execution_schema_registrations());
        }
    }
    if version == 6 {
        registry.extend(service_execution_schema_registrations());
    }
    let mut store = f.open(&url, Box::leak(registry.into_boxed_slice())).await;
    let operator = f.actor(ProcessRole::Operator);
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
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
    let reports_dir = directory.join("reports");
    private(&reports_dir);
    let open_reports = || {
        NativeMissionDriver::open(
            binding(),
            credentials("operator"),
            credentials("driver"),
            f.actor(ProcessRole::Driver),
            source(f.driver, 2),
            &reports_dir,
        )
    };
    let mut reports = open_reports().unwrap();
    let journal = directory.join("manipulation");
    private(&journal);
    let open_collector = || {
        NativeOdometryCollector::open_manipulation(
            binding(),
            credentials("driver"),
            vec![OdometrySource {
                robot_id: robot,
                sensor_name: "A1.arm.manipulation".into(),
                actor: f.sensor_actor(),
                source: source(f.sensor, 3),
            }],
            &journal,
        )
    };
    let mut collector = open_collector().unwrap();
    let initial = store.read(&operator, mission).await.unwrap();
    if version < 5 {
        assert_eq!(
            store
                .assign(
                    &f.actor(ProcessRole::Supervisor),
                    &intent(
                        &f,
                        &initial,
                        &profile.skills[1],
                        true,
                        "place-before-custody"
                    )
                )
                .await,
            Err(MissionError::ResourceBusy)
        );
    }
    let mut results = vec![];
    let mut prior_observations = vec![];
    for (index, b) in profile.skills.iter().enumerate() {
        let label = b
            .stage
            .as_ref()
            .map_or(b.task_name.as_str(), |s| s.stage_name.as_str());
        let before = store.read(&operator, mission).await.unwrap();
        if version == 6 {
            let context = store
                .read_context(
                    &f.actor(ProcessRole::Supervisor),
                    &demo::MissionContextRequest {
                        mission_id: mission.as_bytes().to_vec(),
                        max_tasks: 1,
                        max_response_bytes: 7168,
                        expected_mission_sequence: before.mission_sequence,
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
            assert_eq!(context.tasks.len(), 1);
            assert_eq!(context.tasks[0].skills.len(), 1);
            assert_eq!(context.tasks[0].skills[0].stage_name, label);
            assert_eq!(context.tasks[0].stages.len(), index + 1);
            if index == 1 {
                assert_eq!(context.tasks[0].stages[0].status, "VERIFIED");
            }
        }
        if version < 5 || index == 0 {
            store
                .assign(
                    &f.actor(ProcessRole::Supervisor),
                    &intent(&f, &before, b, true, &format!("assign-{label}")),
                )
                .await
                .unwrap();
        }
        let assigned = store.read(&operator, mission).await.unwrap();
        let input = intent(&f, &assigned, b, false, &format!("request-{label}"));
        let (mut client, _) = GatewayClient::connect(&credentials("driver"))
            .await
            .unwrap();
        let clock = client.sample_session(&binding(), robot).await.unwrap();
        let receipt = store
            .request_skill(&f.actor(ProcessRole::Worker), &input, &clock)
            .await
            .unwrap();
        fixture::require_execution(&admin, s.tenant_id, &receipt).await;
        assert_eq!(
            store
                .request_skill(&f.actor(ProcessRole::Worker), &input, &clock)
                .await
                .unwrap(),
            receipt
        );
        let execution = Uuid::from_slice(&receipt.execution_id).unwrap();
        if version >= 5 && index == 1 {
            // A completed intermediate stage belongs to a still-running parent.
            // The next original execution remains discoverable on the next page.
            let driver = f.actor(ProcessRole::Driver);
            let first = store
                .read_driver_work(&driver, mission, 0, 1)
                .await
                .unwrap();
            assert!(first.has_more);
            assert_eq!(first.items.len(), 1);
            assert_ne!(first.items[0].execution_id, execution);
            assert!(first.items[0].last_report_cursor > 0);
            assert_eq!(first.items[0].stage_verified, version == 6);
            let next = store
                .read_driver_work(&driver, mission, first.next_after_request_sequence, 1)
                .await
                .unwrap();
            assert!(!next.has_more);
            assert_eq!(next.items.len(), 1);
            assert_eq!(next.items[0].execution_id, execution);
            assert_eq!(next.items[0].robot_id, robot);
            assert_eq!(next.items[0].requested_sequence, receipt.event_cursor);
            assert_eq!(next.items[0].last_report_cursor, 0);
            assert!(!next.items[0].stage_verified);
        }
        assert_eq!(
            store.read_custody(&operator, mission).await.unwrap().1[0].status,
            CustodyStatus::Unresolved
        );
        let clock = client.sample_session(&binding(), robot).await.unwrap();
        let command = store
            .dispatch_command(&f.actor(ProcessRole::Driver), mission, execution, &clock)
            .await
            .unwrap();
        // Malformed or stale capabilities are rejected by the actual native
        // gateway before the original command receives its first grant.
        let (mut owner, _) = GatewayClient::connect(&credentials("operator"))
            .await
            .unwrap();
        for case in ["binding", "boot", "fence", "epoch"] {
            let mut denied = command.clone();
            match case {
                "binding" => denied.binding_sha256 = vec![0; 32],
                "boot" => {
                    denied.lease.as_mut().unwrap().gateway_boot_id =
                        Uuid::now_v7().as_bytes().to_vec();
                }
                "fence" => {
                    if version >= 5 {
                        // Trusted operator grants may advance v5/v6 authority;
                        // only a stale/lower assignment fence is a negative.
                        denied.lease.as_mut().unwrap().assignment_fence -= 1;
                    } else {
                        denied.lease.as_mut().unwrap().assignment_fence += 1;
                    }
                }
                "epoch" => denied.lease.as_mut().unwrap().policy_epoch += 1,
                _ => unreachable!(),
            }
            assert!(
                matches!(
                    owner
                        .request(demo::gateway_frame::Payload::Grant(demo::GatewayGrant {
                            command: Some(denied)
                        }))
                        .await
                        .unwrap()
                        .result,
                    Some(demo::gateway_reply::Result::Error(_))
                ),
                "{case}"
            );
        }
        drop(owner);
        let command_path = directory.join(format!("{label}.pb"));
        std::fs::write(&command_path, command.encode_to_vec()).unwrap();
        assert_eq!(
            native.request("lose-ack", Some(&command_path))["lost_ack"],
            true
        );
        let poll = reports.poll(&mut store).await.unwrap();
        assert!(poll.dispatched.is_empty());
        assert!(poll.admitted_reports > 0);
        drop(reports);
        reports = open_reports().unwrap();
        assert!(reports
            .poll(&mut store)
            .await
            .unwrap()
            .dispatched
            .is_empty());
        assert_eq!(
            native.request("wait-terminal", Some(&command_path))["phase"],
            "ADAPTER_PHASE_COMPLETED"
        );
        reports.poll(&mut store).await.unwrap();
        if version == 6 && index == 1 && std::env::var_os("ENGRAM_SWARM_DRIVER_LATENCY").is_some() {
            drop(reports);
            store = Box::pin(driver_sweep::qualify(
                store,
                &f,
                binding(),
                credentials("operator"),
                credentials("driver"),
                &reports_dir,
                &evidence,
            ))
            .await;
            reports = open_reports().unwrap();
        }
        let mut window = collector
            .poll(&mut store, robot, execution, &directory)
            .await
            .unwrap();
        let unknown = store
            .verify_execution(
                &f.actor(ProcessRole::Verifier),
                mission,
                execution,
                &[],
                &window.session,
                &directory,
                &format!("missing-{label}"),
            )
            .await
            .unwrap();
        assert_eq!(unknown.verdict, demo::EffectVerdict::Unknown as i32);
        let unresolved = store
            .read_driver_work(&f.actor(ProcessRole::Driver), mission, 0, 64)
            .await
            .unwrap();
        assert!(
            !unresolved
                .items
                .iter()
                .find(|work| work.execution_id == execution)
                .unwrap()
                .stage_verified
        );
        if !prior_observations.is_empty() {
            assert_eq!(
                store
                    .verify_execution(
                        &f.actor(ProcessRole::Verifier),
                        mission,
                        execution,
                        &prior_observations,
                        &window.session,
                        &directory,
                        "wrong-execution",
                    )
                    .await,
                Err(MissionError::ScopeDenied)
            );
        }
        assert_eq!(
            store.read_custody(&operator, mission).await.unwrap().1[0].status,
            CustodyStatus::Unresolved
        );
        drop(collector);
        collector = open_collector().unwrap();
        let settle_deadline = std::time::Instant::now() + Duration::from_mins(1);
        let mut attempt = 0;
        let result = loop {
            let mut capture_start = None;
            for _ in 0..128 {
                window = collector
                    .poll(&mut store, robot, execution, &directory)
                    .await
                    .unwrap();
                let tick = window.session.observed_tick();
                let start = *capture_start.get_or_insert(tick);
                // Verification itself takes real native time. Capture the
                // frozen dwell before that gap, within the retained window;
                // the owner still checks every actual interval and reading.
                if tick.saturating_sub(start)
                    >= b.manipulation.as_ref().unwrap().stable_duration_ticks
                    || std::time::Instant::now() >= settle_deadline
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(35)).await;
            }
            // Explicit negative clock fixture ages the same originals that the
            // fresh session below must independently verify; no physics edit.
            let captured = native.request("clock", None);
            let aged = GatewaySession::from_authenticated_driver(
                f.boot,
                1,
                captured["monotonic_ns"].as_u64().unwrap() + 1_000_000_000,
                captured["tick"].as_u64().unwrap() + 251,
                false,
            )
            .unwrap();
            assert_eq!(
                store
                    .verify_execution(
                        &f.actor(ProcessRole::Verifier),
                        mission,
                        execution,
                        &window.observation_ids,
                        &aged,
                        &directory,
                        &format!("stale-{label}-{attempt}"),
                    )
                    .await
                    .unwrap()
                    .verdict,
                demo::EffectVerdict::Unknown as i32
            );
            let result = store
                .verify_execution(
                    &f.actor(ProcessRole::Verifier),
                    mission,
                    execution,
                    &window.observation_ids,
                    &window.session,
                    &directory,
                    &format!("verify-{label}-{attempt}"),
                )
                .await
                .unwrap();
            if result.verdict == demo::EffectVerdict::Verified as i32 {
                break result;
            }
            assert!(
                std::time::Instant::now() < settle_deadline,
                "{label} did not produce a complete stable evidence interval"
            );
            assert_eq!(
                store.read_custody(&operator, mission).await.unwrap().1[0].status,
                CustodyStatus::Unresolved
            );
            attempt += 1;
        };
        prior_observations.clone_from(&window.observation_ids);
        assert_eq!(
            result.predicate,
            if label == "pickup" {
                "simulation.part-held-stopped"
            } else {
                "simulation.part-supported-released"
            }
        );
        let custody = store.read_custody(&operator, mission).await.unwrap().1;
        assert_eq!(custody.len(), 1);
        assert_eq!(custody[0].execution_id, execution);
        assert!(custody[0].outcome_event_id.is_some());
        assert_eq!(
            custody[0].status,
            if label == "pickup" {
                CustodyStatus::Held
            } else {
                CustodyStatus::Placed
            }
        );
        assert_eq!(
            custody[0].holder_robot_id,
            if label == "pickup" { Some(robot) } else { None }
        );
        let snapshot = store.read(&operator, mission).await.unwrap();
        if version >= 5 && index == 0 {
            assert_eq!(
                snapshot.tasks[&b.task_name].status,
                engram_mission::TaskStatus::Running
            );
            assert_eq!(
                snapshot.resources["asset.solar-01.mast"].owner.as_deref(),
                Some("install-mast")
            );
        } else {
            assert!(snapshot.resources.values().all(|r| r.owner.is_none()));
        }
        assert_eq!(store.rebuild(&operator, mission).await.unwrap(), snapshot);
        results.push(json!({"task":label,"execution_id":execution,"predicate":result.predicate,"observations":window.observation_ids.len()}));
        std::fs::write(
            evidence.join(format!("{label}-verification.pb")),
            result.encode_to_vec(),
        )
        .unwrap();
        if lose_verified_cut {
            let before_loss = store
                .read_driver_work(&f.actor(ProcessRole::Driver), mission, 0, 64)
                .await
                .unwrap();
            assert!(
                before_loss
                    .items
                    .iter()
                    .find(|work| work.execution_id == execution)
                    .unwrap()
                    .stage_verified
            );
            let (mut driver, _) = GatewayClient::connect(&credentials("driver"))
                .await
                .unwrap();
            let retained = driver
                .request(demo::gateway_frame::Payload::Reconcile(
                    demo::GatewayReconcile {
                        execution_ids: vec![execution.as_bytes().to_vec()],
                    },
                ))
                .await
                .unwrap();
            let Some(demo::gateway_reply::Result::Reports(retained)) = retained.result else {
                panic!("retained reports required")
            };
            let terminal = retained.reports.last().unwrap();
            assert_eq!(terminal.phase, demo::AdapterPhase::Completed as i32);
            assert_eq!(terminal.effect_checkpoint_sha256.len(), 32);
            let mut digest = String::with_capacity(64);
            for byte in &terminal.effect_checkpoint_sha256 {
                use std::fmt::Write as _;
                write!(&mut digest, "{byte:02x}").unwrap();
            }
            let checkpoint = directory.join("checkpoints").join(format!("{digest}.bin"));
            // Preserve the exact private fixture bytes while simulating loss
            // of only this original execution's admissible CAS address.
            std::fs::rename(&checkpoint, checkpoint.with_extension("retained-negative")).unwrap();
            let reconciled = reports.poll_page(&mut store, 0).await.unwrap();
            assert!(reconciled.next_after_request_sequence.is_none());
            assert!(reconciled.progress.admitted_reports > 0);
            let after_loss = store
                .read_driver_work(&f.actor(ProcessRole::Driver), mission, 0, 64)
                .await
                .unwrap();
            let finalized = after_loss
                .items
                .iter()
                .find(|work| work.execution_id == execution)
                .unwrap();
            assert!(finalized.stage_verified);
            assert_eq!(finalized.delivery, demo::CommandDeliveryState::Unknown);
            let original = store
                .read_result(
                    &f.actor(ProcessRole::Supervisor),
                    &demo::MissionResultRequest {
                        mission_id: mission.as_bytes().to_vec(),
                        selector: Some(demo::mission_result_request::Selector::ExecutionId(
                            execution.as_bytes().to_vec(),
                        )),
                        after_mission_sequence: 0,
                        max_items: 1,
                        max_response_bytes: 65_536,
                    },
                )
                .await
                .unwrap()
                .summary
                .unwrap();
            assert_eq!(
                original.latest_report.unwrap().phase,
                demo::AdapterPhase::Unknown as i32
            );
            assert_eq!(
                original.latest_outcome.unwrap().verdict,
                demo::EffectVerdict::Verified as i32
            );
            let mut denied = command.clone();
            denied.execution_id = Uuid::now_v7().as_bytes().to_vec();
            let (mut owner, _) = GatewayClient::connect(&credentials("operator"))
                .await
                .unwrap();
            let denied_grant = owner
                .request(demo::gateway_frame::Payload::Grant(demo::GatewayGrant {
                    command: Some(denied.clone()),
                }))
                .await
                .unwrap();
            let denied_execute = driver
                .request(demo::gateway_frame::Payload::Execute(denied))
                .await
                .unwrap();
            for reply in [denied_grant, denied_execute] {
                let Some(demo::gateway_reply::Result::Error(error)) = reply.result else {
                    panic!("lost cut must refuse new authority")
                };
                assert_eq!(error.reason, "CHECKPOINT_UNAVAILABLE");
                assert_eq!(error.code, demo::ErrorCode::UnknownEffect as i32);
            }
            assert_eq!(
                store.read(&operator, mission).await.unwrap().tasks[&b.task_name].status,
                engram_mission::TaskStatus::Running
            );
            break;
        }
    }
    let row = admin
        .query_one(
            "SELECT count(*) FROM engram.action_outcomes WHERE tenant_id=$1 AND status='SUCCEEDED'",
            &[&s.tenant_id],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, i64>(0), if lose_verified_cut { 1 } else { 2 });
    std::fs::write(
        evidence.join("results.json"),
        serde_json::to_vec_pretty(&results).unwrap(),
    )
    .unwrap();
    std::fs::write(
        evidence.join("execution-profile.pb"),
        profile.encode_to_vec(),
    )
    .unwrap();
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
            canonical.join(format!(
                "{}.pb",
                Uuid::from_slice(&event.event_id).unwrap().simple()
            )),
            raw,
        )
        .unwrap();
    }
}
