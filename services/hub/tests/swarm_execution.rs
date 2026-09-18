//! Actual execution owner qualification, using a disposable scoped `PostgreSQL` instance.
#[path = "../../../tests/swarm/execution_owner/context.rs"]
mod context;
#[path = "../../../tests/swarm/execution_owner/driver_work.rs"]
mod driver_work;
#[path = "../../../tests/swarm/execution_owner/fixture.rs"]
mod fixture;
#[path = "../../../tests/swarm/execution_owner/policy.rs"]
mod policy;
#[path = "../../../tests/swarm/execution_owner/policy_replay.rs"]
mod policy_replay;
use engram_core::demo::ProcessRole;
use engram_hub::mission::{mission_schema_registration, GatewaySession};
use engram_mission::MissionError;

#[test]
fn adapter_report_admission_requires_original_valid_producer_clocks() {
    use engram_core::demo::{AdapterPhase, AdapterReport, SimulationTime};
    use engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS;
    use prost::Message;
    let valid = AdapterReport {
        schema_version: "engram.swarm-demo/adapter-report.v1".into(),
        execution_id: uuid::Uuid::now_v7().as_bytes().to_vec(),
        gateway_boot_id: uuid::Uuid::now_v7().as_bytes().to_vec(),
        time: Some(SimulationTime {
            run_id: uuid::Uuid::now_v7().as_bytes().to_vec(),
            epoch: 1,
            dt_numerator: 1,
            dt_denominator: 500,
            ..Default::default()
        }),
        report_cursor: 1,
        phase: AdapterPhase::Started as i32,
        produced_at: Some(prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 123_456_789,
        }),
        produced_monotonic_ns: 1,
        ..Default::default()
    };
    let registration = engram_hub::mission::execution_schema_registrations()
        .into_iter()
        .find(|r| r.event_type == "engram.swarm.adapter.reported")
        .unwrap();
    let validate = |report: &AdapterReport| {
        (registration.validator)(&report.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS)
    };
    assert!(validate(&valid).is_ok());
    let mut missing = valid.clone();
    missing.produced_at = None;
    assert!(validate(&missing).is_err());
    let mut invalid = valid.clone();
    invalid.produced_at.as_mut().unwrap().nanos = 1_000_000_000;
    assert!(validate(&invalid).is_err());
    invalid = valid.clone();
    invalid.produced_at.as_mut().unwrap().seconds = 253_402_300_800;
    assert!(validate(&invalid).is_err());
    invalid = valid.clone();
    invalid.produced_monotonic_ns = 0;
    assert!(validate(&invalid).is_err());
    invalid = valid;
    invalid.phase = AdapterPhase::Completed as i32;
    invalid.error = Some(engram_core::demo::Error {
        code: engram_core::demo::ErrorCode::UnknownEffect as i32,
        correlation_id: uuid::Uuid::now_v7().as_bytes().to_vec(),
        reason: "UNCERTAIN_EFFECT".into(),
        ..Default::default()
    });
    assert!(validate(&invalid).is_err());
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn assignment_without_separate_dispatch_profile_cannot_execute() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let registry = [mission_schema_registration()];
    let mut store = f
        .open(&std::env::var("ENGRAM_SWARM_TEST_URL").unwrap(), &registry)
        .await;
    store
        .create(&f.actor(ProcessRole::Operator), &f.definition, "create")
        .await
        .unwrap();
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    assert_eq!(
        store
            .request_skill(
                &f.actor(ProcessRole::Worker),
                &f.intent("skill", false),
                &gateway
            )
            .await,
        Err(MissionError::ScopeDenied)
    );
    let count: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.events WHERE tenant_id=$1",
            &[&f.definition.scope.tenant_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 2);
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn profile_without_evaluated_cedar_policy_cannot_execute() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let before = store.read(&operator, mission).await.unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    assert_eq!(
        store
            .request_skill(
                &f.actor(ProcessRole::Worker),
                &f.intent("skill", false),
                &gateway
            )
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one canonical Procedure fixture covers reuse and transactional mismatch rejection"
)]
async fn profile_reuses_one_exact_procedure_across_tasks_and_missions() {
    use prost::Message;
    use sha2::{Digest, Sha256};
    let mut f = fixture::Fixture::new();
    let mut second_task = f.definition.tasks[0].clone();
    second_task.task_name = "park-second".into();
    f.definition.tasks.push(second_task);
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut profile = f.execution_profile(&url).await;
    let mut second = profile.skills[0].clone();
    second.task_name = "park-second".into();
    second.binding_sha256.clear();
    second.binding_sha256 = Sha256::digest(second.encode_to_vec()).to_vec();
    profile.skills.push(second);
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(
            &operator,
            f.definition.scope.mission_id,
            &profile,
            "profile",
        )
        .await
        .expect("two task bindings can reuse one exact immutable Procedure");
    let procedure_id =
        uuid::Uuid::from_slice(&profile.skills[0].procedure.as_ref().unwrap().procedure_id)
            .unwrap();
    let original_source: uuid::Uuid = admin
        .query_one(
            "SELECT source_event_id FROM engram.procedures WHERE tenant_id=$1 AND site_id=$2 AND procedure_id=$3 AND version='1'",
            &[&f.definition.scope.tenant_id, &f.definition.scope.site_id, &procedure_id],
        )
        .await
        .unwrap()
        .get(0);
    let mut later = f.definition.clone();
    later.scope.mission_id = uuid::Uuid::now_v7();
    later.scope.run_id = uuid::Uuid::now_v7();
    store.create(&operator, &later, "create").await.unwrap();
    store
        .configure_execution(&operator, later.scope.mission_id, &profile, "profile")
        .await
        .expect("another mission can reuse the exact canonical Procedure");
    later.scope.mission_id = uuid::Uuid::now_v7();
    later.scope.run_id = uuid::Uuid::now_v7();
    store.create(&operator, &later, "create").await.unwrap();
    let before = store.read(&operator, later.scope.mission_id).await.unwrap();
    let mut changed = profile.clone();
    for binding in &mut changed.skills {
        let procedure = binding.procedure.as_mut().unwrap();
        procedure.goal = "A changed goal cannot reuse the old version identity".into();
        binding.procedure_sha256 = Sha256::digest(procedure.encode_to_vec()).to_vec();
        binding.binding_sha256.clear();
        binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
    }
    assert_eq!(
        store
            .configure_execution(&operator, later.scope.mission_id, &changed, "changed")
            .await,
        Err(MissionError::IdempotencyConflict)
    );
    assert_eq!(
        store.read(&operator, later.scope.mission_id).await.unwrap(),
        before
    );
    let retained = admin
        .query_one(
            "SELECT source_event_id,goal FROM engram.procedures WHERE tenant_id=$1 AND site_id=$2 AND procedure_id=$3 AND version='1'",
            &[&f.definition.scope.tenant_id, &f.definition.scope.site_id, &procedure_id],
        )
        .await
        .unwrap();
    assert_eq!(retained.get::<_, uuid::Uuid>(0), original_source);
    assert_eq!(
        retained.get::<_, String>(1),
        profile.skills[0].procedure.as_ref().unwrap().goal
    );
    let mut unsupported = profile.clone();
    for binding in &mut unsupported.skills {
        let procedure = binding.procedure.as_mut().unwrap();
        procedure.content_hash = vec![7; 32];
        binding.procedure_sha256 = Sha256::digest(procedure.encode_to_vec()).to_vec();
        binding.binding_sha256.clear();
        binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
    }
    assert_eq!(
        store
            .configure_execution(
                &operator,
                later.scope.mission_id,
                &unsupported,
                "content-hash"
            )
            .await,
        Err(MissionError::InvalidArgument)
    );
    assert_eq!(
        store.read(&operator, later.scope.mission_id).await.unwrap(),
        before
    );
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn operator_profile_is_append_once_and_rebuild_preserves_it() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    store
        .create(&f.actor(ProcessRole::Operator), &f.definition, "create")
        .await
        .unwrap();
    let mission = f.definition.scope.mission_id;
    assert_eq!(
        store
            .configure_execution(&f.actor(ProcessRole::Worker), mission, &profile, "profile")
            .await,
        Err(MissionError::ScopeDenied)
    );
    let first = store
        .configure_execution(
            &f.actor(ProcessRole::Operator),
            mission,
            &profile,
            "profile",
        )
        .await
        .unwrap();
    assert_eq!(first.event_cursor, 2);
    assert_eq!(
        store
            .configure_execution(
                &f.actor(ProcessRole::Operator),
                mission,
                &profile,
                "profile"
            )
            .await
            .unwrap(),
        first
    );
    let mut changed = profile.clone();
    changed.max_lease_duration_ns -= 1;
    assert_eq!(
        store
            .configure_execution(
                &f.actor(ProcessRole::Operator),
                mission,
                &changed,
                "profile"
            )
            .await,
        Err(MissionError::IdempotencyConflict)
    );
    assert_eq!(
        store
            .configure_execution(
                &f.actor(ProcessRole::Operator),
                mission,
                &profile,
                "another-key"
            )
            .await,
        Err(MissionError::IdempotencyConflict)
    );
    assert_eq!(
        store
            .rebuild(&f.actor(ProcessRole::Operator), mission)
            .await
            .unwrap()
            .mission_sequence,
        2
    );
    drop(store);
    let mut cold = f.open(&url, &registry).await;
    assert_eq!(
        cold.configure_execution(
            &f.actor(ProcessRole::Operator),
            mission,
            &profile,
            "profile"
        )
        .await
        .unwrap(),
        first
    );
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn execution_profile_requires_the_target_zone_in_task_resources() {
    let mut f = fixture::Fixture::new();
    f.definition.tasks[0].resources = vec!["corridor.alpha".into()];
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    let before = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        store
            .configure_execution(&operator, mission, &profile, "profile")
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one manifest activation proves dispatch refusal and retained reconciliation visibility"
)]
async fn retained_profile_rechecks_current_manifest_authority() {
    use engram_core::{proto::RobotManifest, robot_manifest::ValidatedRobotManifest};
    use engram_hub::{append::TrustedEventScope, robots::RobotRegistry};
    use prost::Message;
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    let receipt = store
        .request_skill(
            &f.actor(ProcessRole::Worker),
            &f.intent("skill", false),
            &gateway,
        )
        .await
        .unwrap();
    let execution = uuid::Uuid::from_slice(&receipt.execution_id).unwrap();
    let pending = store
        .read_driver_work(&f.actor(ProcessRole::Driver), mission, 0, 0)
        .await
        .unwrap();
    let before = store.read(&operator, mission).await.unwrap();
    // Read fixture bytes solely to prepare a legitimate new immutable version;
    // activation and both assertions use the public registry/owner interfaces.
    let s = &f.definition.scope;
    let bytes: Vec<u8> = admin.query_one(
        "SELECT manifest_wire FROM engram.robot_manifest_versions WHERE tenant_id=$1 AND site_id=$2 AND robot_id=$3",
        &[&s.tenant_id, &s.site_id, &f.definition.robot_ids[0]],
    ).await.unwrap().get(0);
    let mut manifest = RobotManifest::decode(bytes.as_slice()).unwrap();
    manifest.manifest_version = "simulation-2".into();
    let scope = TrustedEventScope::new(
        s.tenant_id,
        s.site_id,
        f.source,
        f.definition.robot_ids[0],
        &s.purpose,
    )
    .unwrap();
    let activated = RobotRegistry::open_local_candidate(&url, scope)
        .unwrap()
        .register_manifest(&ValidatedRobotManifest::try_from_proto(manifest).unwrap())
        .await
        .unwrap();
    assert_eq!(activated.active.activation_generation, 2);
    assert_eq!(
        store
            .dispatch_command(&f.actor(ProcessRole::Driver), mission, execution, &gateway)
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .read_driver_work(&f.actor(ProcessRole::Driver), mission, 0, 0)
            .await
            .unwrap(),
        pending,
        "changed manifest cannot hide a committed execution needing reconciliation"
    );

    let context_query = engram_core::demo::MissionContextRequest {
        mission_id: mission.as_bytes().to_vec(),
        ..Default::default()
    };
    let result_query = engram_core::demo::MissionResultRequest {
        mission_id: mission.as_bytes().to_vec(),
        selector: Some(
            engram_core::demo::mission_result_request::Selector::IdempotencyKey("missing".into()),
        ),
        ..Default::default()
    };
    for actor in [
        f.actor(ProcessRole::Worker),
        f.actor(ProcessRole::Supervisor),
    ] {
        assert_eq!(
            store.read_context(&actor, &context_query).await,
            Err(MissionError::ScopeDenied)
        );
        assert_eq!(
            store.read_result(&actor, &result_query).await,
            Err(MissionError::ScopeDenied),
            "current manifest is checked even before returning absent own-key results"
        );
    }
    assert_eq!(
        store
            .configure_execution(&operator, mission, &profile, "profile")
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn action_decision_outbox_and_running_projection_commit_once() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let worker = f.actor(ProcessRole::Worker);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    let intent = f.intent("skill", false);
    let receipt = store
        .request_skill(&worker, &intent, &gateway)
        .await
        .unwrap();
    assert!(receipt.error.is_none());
    assert_eq!(receipt.execution_id.len(), 16);
    assert_eq!(receipt.decision_id.len(), 16);
    assert_eq!(receipt.event_cursor, 5);
    assert_eq!(
        store
            .request_skill(&worker, &intent, &gateway)
            .await
            .unwrap(),
        receipt
    );
    let mut changed = intent.clone();
    changed.expected_revisions[0].revision += 1;
    assert_eq!(
        store.request_skill(&worker, &changed, &gateway).await,
        Err(MissionError::IdempotencyConflict)
    );
    let current = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        current.tasks["park-first"].status,
        engram_mission::TaskStatus::Running
    );
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), current);
    for table in [
        "action_proposals",
        "authorization_decisions",
        "swarm_command_outbox",
    ] {
        let count: i64 = admin
            .query_one(
                &format!("SELECT count(*) FROM engram.{table} WHERE tenant_id=$1"),
                &[&f.definition.scope.tenant_id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 1, "{table}");
    }
    let denied = store
        .request_skill(&worker, &f.intent("second-execution", false), &gateway)
        .await
        .unwrap();
    assert!(denied.execution_id.is_empty());
    assert!(denied.error.is_some());
    assert_eq!(
        store
            .request_skill(&worker, &f.intent("second-execution", false), &gateway)
            .await
            .unwrap(),
        denied
    );
}

#[path = "../../../tests/swarm/execution_owner/gateway.rs"]
mod gateway;
#[path = "../../../tests/swarm/execution_owner/process.rs"]
mod process;

#[tokio::test]
#[ignore = "child of the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one actual child-process entry shares fixture bootstrapping for independently exercised owner operations"
)]
async fn execution_process() {
    use prost::Message;
    let spec: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var("SWARM_EXECUTION_PROCESS_SPEC").unwrap()).unwrap(),
    )
    .unwrap();
    let f = fixture::Fixture::from_json(&spec["fixture"]);
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f
        .open(&std::env::var("ENGRAM_SWARM_TEST_URL").unwrap(), &registry)
        .await;
    if spec["operation"] == "read-driver-work" {
        let page = store
            .read_driver_work(
                &f.actor(ProcessRole::Driver),
                f.definition.scope.mission_id,
                0,
                0,
            )
            .await
            .unwrap();
        std::fs::write(
            std::env::var("SWARM_EXECUTION_PROCESS_OUTPUT").unwrap(),
            serde_json::to_vec(&driver_work::page_json(&page)).unwrap(),
        )
        .unwrap();
        return;
    }
    if ["read-context", "read-result"].contains(&spec["operation"].as_str().unwrap_or("")) {
        let wire: Vec<u8> = serde_json::from_value(spec["query_wire"].clone()).unwrap();
        let actor = f.actor(ProcessRole::Worker);
        let response = if spec["operation"] == "read-context" {
            store
                .read_context(
                    &actor,
                    &engram_core::demo::MissionContextRequest::decode(wire.as_slice()).unwrap(),
                )
                .await
                .unwrap()
                .encode_to_vec()
        } else {
            store
                .read_result(
                    &actor,
                    &engram_core::demo::MissionResultRequest::decode(wire.as_slice()).unwrap(),
                )
                .await
                .unwrap()
                .encode_to_vec()
        };
        std::fs::write(
            std::env::var("SWARM_EXECUTION_PROCESS_OUTPUT").unwrap(),
            serde_json::to_vec(&serde_json::json!({"wire":response})).unwrap(),
        )
        .unwrap();
        return;
    }
    if spec["operation"] == "fifo-observation" {
        let signed = std::fs::read(spec["signed_event"].as_str().unwrap()).unwrap();
        let started = std::time::Instant::now();
        assert_eq!(
            store
                .admit_observation(
                    &f.sensor_actor(),
                    f.definition.scope.mission_id,
                    &signed,
                    std::path::Path::new(spec["artifact_root"].as_str().unwrap()),
                )
                .await,
            Err(MissionError::AdmissionDenied)
        );
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        return;
    }
    if let Some(barrier) = spec["barrier"].as_str() {
        std::fs::write(spec["ready"].as_str().unwrap(), b"ready").unwrap();
        let start = std::time::Instant::now();
        while !std::path::Path::new(barrier).exists() {
            assert!(start.elapsed() < std::time::Duration::from_secs(30));
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    if ["policy-update", "dispatch"].contains(&spec["operation"].as_str().unwrap_or("")) {
        let result = if spec["operation"] == "policy-update" {
            let bytes = std::fs::read(spec["bundle_path"].as_str().unwrap()).unwrap();
            let bundle =
                engram_core::demo::SimulationCedarPolicy::decode(bytes.as_slice()).unwrap();
            store
                .configure_execution_policy(
                    &f.actor(ProcessRole::Operator),
                    f.definition.scope.mission_id,
                    &bundle,
                    1,
                    "replace-policy",
                )
                .await
                .map(|_| ())
        } else {
            store
                .dispatch_command(
                    &f.actor(ProcessRole::Driver),
                    f.definition.scope.mission_id,
                    spec["execution_id"].as_str().unwrap().parse().unwrap(),
                    &gateway,
                )
                .await
                .map(|_| ())
        };
        std::fs::write(std::env::var("SWARM_EXECUTION_PROCESS_OUTPUT").unwrap(),
            serde_json::to_vec(&serde_json::json!({"accepted":result.is_ok(),"error":result.err().map(|e|e.to_string())})).unwrap()).unwrap();
        return;
    }
    let result = store
        .request_skill(
            &f.actor(ProcessRole::Worker),
            &f.intent(spec["key"].as_str().unwrap(), false),
            &gateway,
        )
        .await;
    if spec["crash_after_commit"] == true {
        assert!(result.is_ok());
        std::process::exit(19);
    }
    let value = match result {
        Ok(receipt) => {
            serde_json::json!({"wire":receipt.encode_to_vec(),"execution_id":fixture::hex(&receipt.execution_id),"error":receipt.error.map(|e|e.reason)})
        }
        Err(error) => serde_json::json!({"error":error.to_string()}),
    };
    std::fs::write(
        std::env::var("SWARM_EXECUTION_PROCESS_OUTPUT").unwrap(),
        serde_json::to_vec_pretty(&value).unwrap(),
    )
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn competing_processes_and_lost_response_keep_one_original_execution() {
    use serde_json::json;
    for scenario in ["same-key", "different-keys", "lost-response"] {
        let f = fixture::Fixture::new();
        let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
        f.setup(&admin).await;
        let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
        let profile = f.execution_profile(&url).await;
        let mut registry = vec![mission_schema_registration()];
        registry.extend(engram_hub::mission::execution_schema_registrations());
        let mut store = f.open(&url, &registry).await;
        let operator = f.actor(ProcessRole::Operator);
        let mission = f.definition.scope.mission_id;
        store
            .create(&operator, &f.definition, "create")
            .await
            .unwrap();
        store
            .configure_execution(&operator, mission, &profile, "profile")
            .await
            .unwrap();
        f.configure_cedar(&mut store, &profile).await;
        store
            .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
            .await
            .unwrap();
        drop(store);
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.cache/swarm-evidence/execution-owner")
            .join(format!("process-{scenario}-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&directory).unwrap();
        let first = json!({"fixture":f.json(),"key":"work"});
        if scenario == "lost-response" {
            let mut crash = first.clone();
            crash["crash_after_commit"] = json!(true);
            let mut child = process::spawn(&directory, &crash, "crash");
            assert_eq!(child.wait().unwrap().code(), Some(19));
            let mut cold = process::spawn(&directory, &first, "cold");
            assert!(cold.wait().unwrap().success());
            let result = process::result(&directory, "cold");
            let execution:uuid::Uuid=admin.query_one("SELECT execution_id FROM engram.swarm_execution_requests WHERE tenant_id=$1 AND execution_id IS NOT NULL",&[&f.definition.scope.tenant_id]).await.unwrap().get(0);
            assert_eq!(result["execution_id"], fixture::hex(execution.as_bytes()));
        } else {
            let mut second = first.clone();
            if scenario == "different-keys" {
                second["key"] = json!("other-work");
            }
            let results = process::concurrent(&directory, [first, second]).await;
            if scenario == "same-key" {
                assert_eq!(results[0], results[1]);
                assert!(!results[0]["execution_id"].as_str().unwrap().is_empty());
            } else {
                assert_eq!(
                    results
                        .iter()
                        .filter(|r| !r["execution_id"].as_str().unwrap().is_empty())
                        .count(),
                    1
                );
            }
        }
        let count: i64 = admin
            .query_one(
                "SELECT count(*) FROM engram.swarm_command_outbox WHERE tenant_id=$1",
                &[&f.definition.scope.tenant_id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 1);
    }
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn dispatch_keeps_original_deadline_and_rechecks_gateway_and_generation() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let driver = f.actor(ProcessRole::Driver);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    let receipt = store
        .request_skill(
            &f.actor(ProcessRole::Worker),
            &f.intent("skill", false),
            &gateway,
        )
        .await
        .unwrap();
    let execution = uuid::Uuid::from_slice(&receipt.execution_id).unwrap();
    let command = store
        .dispatch_command(&driver, mission, execution, &gateway)
        .await
        .unwrap();
    assert_eq!(command.execution_id, receipt.execution_id);
    assert_eq!(
        command.lease.as_ref().unwrap().expires_monotonic_ns,
        8_000_000_100
    );
    let later = GatewaySession::from_authenticated_driver(f.boot, 1, 1000, 1, false).unwrap();
    assert_eq!(
        store
            .dispatch_command(&driver, mission, execution, &later)
            .await
            .unwrap(),
        command
    );
    for denied in [
        GatewaySession::from_authenticated_driver(uuid::Uuid::now_v7(), 1, 1000, 1, false).unwrap(),
        GatewaySession::from_authenticated_driver(f.boot, 2, 1000, 1, false).unwrap(),
        GatewaySession::from_authenticated_driver(f.boot, 1, 1000, 1, true).unwrap(),
        GatewaySession::from_authenticated_driver(f.boot, 1, 8_000_000_100, 1, false).unwrap(),
    ] {
        assert_eq!(
            store
                .dispatch_command(&driver, mission, execution, &denied)
                .await,
            Err(MissionError::ScopeDenied)
        );
    }
    assert_eq!(
        store
            .dispatch_command(&f.actor(ProcessRole::Worker), mission, execution, &later)
            .await,
        Err(MissionError::ScopeDenied)
    );
    let replacement = uuid::Uuid::now_v7();
    admin.execute("INSERT INTO engram.actors(tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES($1,$2,$3,'ADAPTER',ARRAY[$4])",&[&f.definition.scope.tenant_id,&f.definition.scope.site_id,&replacement,&f.definition.scope.purpose]).await.unwrap();
    store
        .replace_supervisor(&operator, mission, replacement, "replace")
        .await
        .unwrap();
    assert_eq!(
        store
            .dispatch_command(&driver, mission, execution, &later)
            .await,
        Err(MissionError::StaleGeneration)
    );
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn failed_outbox_write_rolls_back_canonical_event_actions_and_projection() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let before = store.read(&operator, mission).await.unwrap();
    let suffix = f.definition.scope.tenant_id.simple();
    admin.batch_execute(&format!("CREATE FUNCTION engram.fail_outbox_{suffix}() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.tenant_id='{}'::uuid THEN RAISE EXCEPTION 'injected outbox failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER fail_outbox_{suffix} BEFORE INSERT ON engram.swarm_command_outbox FOR EACH ROW EXECUTE FUNCTION engram.fail_outbox_{suffix}();",f.definition.scope.tenant_id)).await.unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    let intent = f.intent("skill", false);
    assert_eq!(
        store
            .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
            .await,
        Err(MissionError::Database)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
    for (table, want) in [
        ("events", 4_i64),
        ("action_proposals", 0),
        ("authorization_decisions", 0),
        ("swarm_command_outbox", 0),
    ] {
        let count: i64 = admin
            .query_one(
                &format!("SELECT count(*) FROM engram.{table} WHERE tenant_id=$1"),
                &[&f.definition.scope.tenant_id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, want, "{table}");
    }
    admin.batch_execute(&format!("DROP TRIGGER fail_outbox_{suffix} ON engram.swarm_command_outbox; DROP FUNCTION engram.fail_outbox_{suffix}();")).await.unwrap();
    assert!(store
        .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
        .await
        .unwrap()
        .error
        .is_none());
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "keep the complete native or database scenario at the public owner seam"
)]
async fn native_public_observation_requires_source_scope_and_reopened_exact_evidence() {
    use prost::Message;
    use sha2::{Digest, Sha256};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let capture = root.join("tests/swarm/execution_owner/native_capture.py");
    let python = root.join(".venv/bin/python");
    let metadata = std::process::Command::new(root.join("scripts/mise.sh"))
        .args(["exec", "--"])
        .arg(&python)
        .arg(&capture)
        .arg("metadata")
        .output()
        .unwrap();
    assert!(
        metadata.status.success(),
        "{}",
        String::from_utf8_lossy(&metadata.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&metadata.stdout).unwrap();
    let decode = |key: &str| -> Vec<u8> {
        let h = metadata[key].as_str().unwrap();
        (0..h.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
            .collect()
    };
    let mut f = fixture::Fixture::new();
    f.definition.scene_sha256 = decode("scene_sha256").try_into().unwrap();
    f.definition.profile_sha256 = decode("profile_sha256").try_into().unwrap();
    f.definition.tasks[0].resources[1] = "zone.park-c1".into();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut profile = f.execution_profile(&url).await;
    let binding = &mut profile.skills[0];
    binding.request = Some(engram_core::demo::SkillRequest {
        operation: Some(engram_core::demo::skill_request::Operation::Park(
            engram_core::demo::Park {
                parking_zone: "park-c1".into(),
            },
        )),
    });
    binding.target_pose = Some(engram_core::demo::Pose {
        x_m: -3.0,
        y_m: -2.0,
        qw: 1.0,
        ..Default::default()
    });
    binding.binding_sha256.clear();
    binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    registry.push(engram_core::event::action_outcome_schema_registration());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 250, false).unwrap();
    let mut intent = f.intent("skill", false);
    if let Some(engram_core::demo::worker_intent::Operation::Skill(skill)) = &mut intent.operation {
        skill.request = profile.skills[0].request.clone();
    }
    let result = store
        .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
        .await
        .unwrap();
    let command = store
        .dispatch_command(
            &f.actor(ProcessRole::Driver),
            mission,
            uuid::Uuid::from_slice(&result.execution_id).unwrap(),
            &gateway,
        )
        .await
        .unwrap();
    let directory = root
        .join(".cache/swarm-evidence/execution-owner")
        .join(format!("native-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&directory).unwrap();
    let command_path = directory.join("command.pb");
    std::fs::write(&command_path, command.encode_to_vec()).unwrap();
    let native = std::process::Command::new(root.join("scripts/mise.sh"))
        .args(["exec", "--"])
        .arg(&python)
        .arg(&capture)
        .arg(&command_path)
        .arg(&directory)
        .output()
        .unwrap();
    std::fs::write(directory.join("native.stdout"), &native.stdout).unwrap();
    std::fs::write(directory.join("native.stderr"), &native.stderr).unwrap();
    assert!(
        native.status.success(),
        "{}",
        String::from_utf8_lossy(&native.stderr)
    );
    let captured: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("capture.json")).unwrap()).unwrap();
    assert_eq!(captured["phase"], "COMPLETED");
    let observed = engram_core::demo::RobotObservation::decode(
        std::fs::read(directory.join(captured["observations"][0].as_str().unwrap()))
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    let signed = f.signed_observation(&observed, &registry);
    let mut wrong_name = observed.clone();
    wrong_name.observation_id = uuid::Uuid::now_v7().as_bytes().to_vec();
    wrong_name.sensor_name = "wrong.odometry".into();
    wrong_name.evidence_sha256.clear();
    let preimage = wrong_name.encode_to_vec();
    wrong_name.evidence_sha256 = Sha256::digest(&preimage).to_vec();
    std::fs::write(
        directory
            .join("evidence")
            .join(format!("{}.pb", fixture::hex(&wrong_name.evidence_sha256))),
        preimage,
    )
    .unwrap();
    let wrong_signed = f.signed_observation(&wrong_name, &registry);
    assert_eq!(
        store
            .admit_observation(&f.sensor_actor(), mission, &wrong_signed, &directory)
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .admit_observation(&f.actor(ProcessRole::Worker), mission, &signed, &directory)
            .await,
        Err(MissionError::ScopeDenied)
    );
    let event = store
        .admit_observation(&f.sensor_actor(), mission, &signed, &directory)
        .await
        .unwrap();
    assert_eq!(
        store
            .admit_observation(&f.sensor_actor(), mission, &signed, &directory)
            .await
            .unwrap(),
        event
    );
    let evidence = directory
        .join("evidence")
        .join(format!("{}.pb", fixture::hex(&observed.evidence_sha256)));
    let original = std::fs::read(&evidence).unwrap();
    std::fs::write(&evidence, b"corrupt").unwrap();
    assert!(store
        .admit_observation(&f.sensor_actor(), mission, &signed, &directory)
        .await
        .is_err());
    std::fs::write(&evidence, original).unwrap();
    let alias = directory.join("shared-observation.pb");
    std::fs::hard_link(&evidence, &alias).unwrap();
    assert_eq!(
        store
            .admit_observation(&f.sensor_actor(), mission, &signed, &directory)
            .await,
        Err(MissionError::AdmissionDenied)
    );
    std::fs::remove_file(&alias).unwrap();
    std::fs::rename(&evidence, &alias).unwrap();
    std::os::unix::fs::symlink(&alias, &evidence).unwrap();
    assert_eq!(
        store
            .admit_observation(&f.sensor_actor(), mission, &signed, &directory)
            .await,
        Err(MissionError::AdmissionDenied)
    );
    std::fs::remove_file(&evidence).unwrap();
    std::fs::rename(&alias, &evidence).unwrap();
    process::fifo_observation_refused(&directory, &f.json(), &signed, &evidence).await;
    for table in [
        "swarm_observations",
        "evidence_objects",
        "evidence_segments",
    ] {
        let count: i64 = admin
            .query_one(
                &format!("SELECT count(*) FROM engram.{table} WHERE tenant_id=$1"),
                &[&f.definition.scope.tenant_id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 1, "{table}");
    }
    let mut observations = vec![uuid::Uuid::from_slice(&observed.observation_id).unwrap()];
    for path in captured["observations"].as_array().unwrap().iter().skip(1) {
        let value = engram_core::demo::RobotObservation::decode(
            std::fs::read(directory.join(path.as_str().unwrap()))
                .unwrap()
                .as_slice(),
        )
        .unwrap();
        store
            .admit_observation(
                &f.sensor_actor(),
                mission,
                &f.signed_observation(&value, &registry),
                &directory,
            )
            .await
            .unwrap();
        observations.push(uuid::Uuid::from_slice(&value.observation_id).unwrap());
    }
    let now = GatewaySession::from_authenticated_driver(
        f.boot,
        1,
        captured["monotonic_ns"].as_u64().unwrap(),
        captured["tick"].as_u64().unwrap(),
        false,
    )
    .unwrap();
    let execution = uuid::Uuid::from_slice(&result.execution_id).unwrap();
    assert!(store
        .verify_execution(
            &f.actor(ProcessRole::Verifier),
            mission,
            execution,
            &observations,
            &now,
            &directory,
            "verify-missing-start"
        )
        .await
        .is_err());
    for item in captured["reports"].as_array().unwrap() {
        let report = engram_core::demo::AdapterReport::decode(
            std::fs::read(directory.join(item["path"].as_str().unwrap()))
                .unwrap()
                .as_slice(),
        )
        .unwrap();
        let signed = f.signed_report_at(
            &report,
            &registry,
            item["observed_unix_ns"].as_i64().unwrap(),
        );
        store
            .record_adapter_report(&f.actor(ProcessRole::Driver), mission, &signed)
            .await
            .unwrap();
    }
    let unknown = store
        .verify_execution(
            &f.actor(ProcessRole::Verifier),
            mission,
            execution,
            &observations,
            &now,
            &directory,
            "verify-missing-cut",
        )
        .await
        .unwrap();
    assert_eq!(
        unknown.verdict,
        engram_core::demo::EffectVerdict::Unknown as i32
    );
    assert_eq!(
        store
            .verify_execution(
                &f.actor(ProcessRole::Verifier),
                mission,
                execution,
                &observations,
                &now,
                &directory,
                "verify-missing-cut"
            )
            .await
            .unwrap(),
        unknown
    );
    let before = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        before.tasks["park-first"].status,
        engram_mission::TaskStatus::OutcomeUnknown
    );
    assert_eq!(
        before.tasks["park-first"].robot_id,
        Some(f.definition.robot_ids[0])
    );
    assert!(before
        .resources
        .values()
        .all(|resource| resource.owner.is_some()));
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), before);
    let row = admin
        .query_one(
            "SELECT status::text,observed_effects FROM engram.action_outcomes WHERE tenant_id=$1",
            &[&f.definition.scope.tenant_id],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "OUTCOME_UNKNOWN");
    assert_eq!(row.get::<_, serde_json::Value>(1), serde_json::json!([]));
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "keep the complete native or database scenario at the public owner seam"
)]
async fn authenticated_report_history_is_retained_and_cannot_claim_effect_success() {
    use engram_core::demo::{AdapterPhase, AdapterReport, SimulationTime};
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let driver = f.actor(ProcessRole::Driver);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 10, false).unwrap();
    let request = store
        .request_skill(
            &f.actor(ProcessRole::Worker),
            &f.intent("skill", false),
            &gateway,
        )
        .await
        .unwrap();
    fixture::require_execution(&admin, f.definition.scope.tenant_id, &request).await;
    let mut report = AdapterReport {
        schema_version: "engram.swarm-demo/adapter-report.v1".into(),
        execution_id: request.execution_id.clone(),
        gateway_boot_id: f.boot.as_bytes().to_vec(),
        time: Some(SimulationTime {
            run_id: f.definition.scope.run_id.as_bytes().to_vec(),
            epoch: 1,
            tick: 11,
            dt_numerator: 1,
            dt_denominator: 500,
        }),
        report_cursor: 1,
        phase: AdapterPhase::Started as i32,
        produced_at: Some(prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 123_456_789,
        }),
        produced_monotonic_ns: 101,
        ..Default::default()
    };
    let first = f.signed_report(&report, &registry);
    assert_eq!(
        store
            .record_adapter_report(&f.actor(ProcessRole::Worker), mission, &first)
            .await,
        Err(MissionError::ScopeDenied)
    );
    let event = store
        .record_adapter_report(&driver, mission, &first)
        .await
        .unwrap();
    assert_eq!(
        store
            .record_adapter_report(&driver, mission, &first)
            .await
            .unwrap(),
        event
    );
    let mut changed = report.clone();
    changed.phase = AdapterPhase::Completed as i32;
    let changed = f.signed_report(&changed, &registry);
    assert_eq!(
        store
            .record_adapter_report(&driver, mission, &changed)
            .await,
        Err(MissionError::IdempotencyConflict)
    );
    report.report_cursor = 2;
    report.phase = AdapterPhase::Completed as i32;
    report.time.as_mut().unwrap().tick = 20;
    report.produced_monotonic_ns = 102;
    let before_clock_denials = store.read(&operator, mission).await.unwrap();
    let mut reversed_utc = report.clone();
    reversed_utc.produced_at.as_mut().unwrap().seconds -= 1;
    let mut reversed_monotonic = report.clone();
    reversed_monotonic.produced_monotonic_ns = 101;
    let mut different_boot = report.clone();
    different_boot.gateway_boot_id = uuid::Uuid::now_v7().as_bytes().to_vec();
    for rejected in [reversed_utc, reversed_monotonic, different_boot] {
        assert_eq!(
            store
                .record_adapter_report(&driver, mission, &f.signed_report(&rejected, &registry))
                .await,
            Err(MissionError::ScopeDenied)
        );
        assert_eq!(
            store.read(&operator, mission).await.unwrap(),
            before_clock_denials
        );
    }
    let terminal = f.signed_report(&report, &registry);
    store
        .record_adapter_report(&driver, mission, &terminal)
        .await
        .unwrap();
    report.report_cursor = 3;
    report.produced_monotonic_ns = 103;
    report.phase = AdapterPhase::Started as i32;
    let backslide = f.signed_report(&report, &registry);
    assert_eq!(
        store
            .record_adapter_report(&driver, mission, &backslide)
            .await,
        Err(MissionError::ScopeDenied)
    );
    report.phase = AdapterPhase::Unknown as i32;
    let uncertainty = f.signed_report(&report, &registry);
    store
        .record_adapter_report(&driver, mission, &uncertainty)
        .await
        .unwrap();
    let before = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        before.tasks["park-first"].status,
        engram_mission::TaskStatus::Running
    );
    assert_eq!(before.mission_sequence, 8);
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), before);
    drop(store);
    let mut cold = f.open(&url, &registry).await;
    assert_eq!(
        cold.record_adapter_report(&driver, mission, &first)
            .await
            .unwrap(),
        event
    );
    assert_eq!(cold.read(&operator, mission).await.unwrap(), before);
    let count: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.action_outcomes WHERE tenant_id=$1",
            &[&f.definition.scope.tenant_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0);
    let count: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.swarm_execution_reports WHERE tenant_id=$1",
            &[&f.definition.scope.tenant_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 3);
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "keep the complete native or database scenario at the public owner seam"
)]
async fn actual_gateway_cut_and_public_interval_are_both_required_for_atomic_success() {
    use engram_core::demo;
    use prost::Message;
    use sha2::{Digest, Sha256};
    use uuid::Uuid;
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let metadata = std::process::Command::new(workspace.join("scripts/mise.sh"))
        .args(["exec", "--"])
        .arg(workspace.join(".venv/bin/python"))
        .arg(workspace.join("tests/swarm/execution_owner/native_capture.py"))
        .arg("metadata")
        .output()
        .unwrap();
    assert!(
        metadata.status.success(),
        "{}",
        String::from_utf8_lossy(&metadata.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&metadata.stdout).unwrap();
    let unhex = |h: &str| -> Vec<u8> {
        (0..h.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
            .collect()
    };
    let mut f = fixture::Fixture::new();
    f.definition.scene_sha256 = unhex(metadata["scene_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    f.definition.profile_sha256 = unhex(metadata["profile_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    f.definition.tasks[0].resources[1] = "zone.park-c1".into();
    let identifier = Uuid::now_v7().simple().to_string();
    let directory = workspace.join(".cache/gw").join(&identifier[16..]);
    std::fs::create_dir_all(workspace.join(".cache/swarm-evidence/execution-owner")).unwrap();
    std::fs::write(
        workspace
            .join(".cache/swarm-evidence/execution-owner")
            .join(format!("gateway-{identifier}.root")),
        directory.to_str().unwrap(),
    )
    .unwrap();
    let mut native = gateway::Capture::start(
        &workspace,
        &directory,
        &serde_json::json!({"operator":f.definition.operator_actor_id.to_string(),"driver":f.driver.to_string()}),
    );
    f.boot = Uuid::from_slice(&unhex(native.hello["boot_id"].as_str().unwrap())).unwrap();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut profile = f.execution_profile(&url).await;
    let binding = &mut profile.skills[0];
    binding.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Park(demo::Park {
            parking_zone: "park-c1".into(),
        })),
    });
    binding.target_pose = Some(demo::Pose {
        x_m: -3.0,
        y_m: -2.0,
        qw: 1.0,
        ..Default::default()
    });
    binding.binding_sha256.clear();
    binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
    let s = &f.definition.scope;
    let scope = demo::Scope {
        tenant_id: s.tenant_id.as_bytes().to_vec(),
        site_id: s.site_id.as_bytes().to_vec(),
        mission_id: s.mission_id.as_bytes().to_vec(),
        run_id: s.run_id.as_bytes().to_vec(),
        purpose: s.purpose.clone(),
    };
    let robot = f.definition.robot_ids[0];
    let mut resources = vec![
        "corridor.alpha".into(),
        "zone.park-c1".into(),
        "task.park-first".into(),
        format!("robot.{robot}"),
    ];
    resources.sort();
    let config = demo::GatewayInitialize {
        execution_profile_version: String::new(),
        mechanisms_profile_sha256: vec![],
        scope: Some(scope),
        run_epoch: 1,
        scene_sha256: profile.scene_sha256.clone(),
        source_profile_sha256: profile.physics_profile_sha256.clone(),
        model_sha256: unhex(metadata["model_sha256"].as_str().unwrap()),
        static_scene_sha256: profile.scene_sha256.clone(),
        static_scene_mjcf: metadata["scene"].as_str().unwrap().as_bytes().to_vec(),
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
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let verifier = f.actor(ProcessRole::Verifier);
    let mission = s.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let clock = native.request("clock", None);
    let gateway = GatewaySession::from_authenticated_driver(
        f.boot,
        1,
        clock["monotonic_ns"].as_u64().unwrap(),
        clock["tick"].as_u64().unwrap(),
        false,
    )
    .unwrap();
    let mut intent = f.intent("skill", false);
    if let Some(demo::worker_intent::Operation::Skill(skill)) = &mut intent.operation {
        skill.request = profile.skills[0].request.clone();
    }
    let request = store
        .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
        .await
        .unwrap();
    fixture::require_execution(&admin, f.definition.scope.tenant_id, &request).await;
    let execution = Uuid::from_slice(&request.execution_id).unwrap();
    let command = store
        .dispatch_command(&f.actor(ProcessRole::Driver), mission, execution, &gateway)
        .await
        .unwrap();
    let command_path = directory.join("command.pb");
    std::fs::write(&command_path, command.encode_to_vec()).unwrap();
    let captured = native.request("execute", Some(&command_path));
    assert_eq!(captured["phase"], "ADAPTER_PHASE_COMPLETED");
    assert_eq!(captured["checkpoint_sha256"].as_str().unwrap().len(), 64);
    let mut observations = Vec::new();
    for path in captured["observations"].as_array().unwrap() {
        let value = demo::RobotObservation::decode(
            std::fs::read(directory.join(path.as_str().unwrap()))
                .unwrap()
                .as_slice(),
        )
        .unwrap();
        store
            .admit_observation(
                &f.sensor_actor(),
                mission,
                &f.signed_observation(&value, &registry),
                &directory,
            )
            .await
            .unwrap();
        observations.push(Uuid::from_slice(&value.observation_id).unwrap());
    }
    let mut produced_start = None;
    let mut produced_end = None;
    for item in captured["reports"].as_array().unwrap() {
        let report = demo::AdapterReport::decode(
            std::fs::read(directory.join(item["path"].as_str().unwrap()))
                .unwrap()
                .as_slice(),
        )
        .unwrap();
        if report.phase == demo::AdapterPhase::Started as i32 {
            produced_start = report.produced_at;
        }
        produced_end = report.produced_at;
        let signed = f.signed_report_at(
            &report,
            &registry,
            item["observed_unix_ns"].as_i64().unwrap(),
        );
        store
            .record_adapter_report(&f.actor(ProcessRole::Driver), mission, &signed)
            .await
            .unwrap();
    }
    let now = GatewaySession::from_authenticated_driver(
        f.boot,
        1,
        captured["monotonic_ns"].as_u64().unwrap(),
        captured["tick"].as_u64().unwrap(),
        false,
    )
    .unwrap();
    let stale_clock = GatewaySession::from_authenticated_driver(
        f.boot,
        1,
        clock["monotonic_ns"].as_u64().unwrap(),
        captured["tick"].as_u64().unwrap(),
        false,
    )
    .unwrap();
    assert_eq!(
        store
            .verify_execution(
                &verifier,
                mission,
                execution,
                &observations,
                &stale_clock,
                &directory,
                "stale-report-clock"
            )
            .await,
        Err(MissionError::AdmissionDenied)
    );
    let checkpoint = directory.join("checkpoints").join(format!(
        "{}.bin",
        captured["checkpoint_sha256"].as_str().unwrap()
    ));
    let retained_cut = std::fs::read(&checkpoint).unwrap();
    std::fs::rename(&checkpoint, directory.join("held-cut.bin")).unwrap();
    let unknown = store
        .verify_execution(
            &verifier,
            mission,
            execution,
            &observations,
            &now,
            &directory,
            "missing-cut",
        )
        .await
        .unwrap();
    assert_eq!(unknown.verdict, demo::EffectVerdict::Unknown as i32);
    let unresolved = store
        .read_driver_work(&f.actor(ProcessRole::Driver), mission, 0, 0)
        .await
        .unwrap();
    assert_eq!(
        unresolved.items.len(),
        1,
        "adapter completion and missing cut retain driver reconciliation work"
    );
    assert_eq!(unresolved.items[0].execution_id, execution);
    assert!(unresolved.items[0].last_report_cursor > 0);

    assert!(store
        .read(&operator, mission)
        .await
        .unwrap()
        .resources
        .values()
        .all(|resource| resource.owner.is_some()));
    std::fs::rename(directory.join("held-cut.bin"), &checkpoint).unwrap();
    assert_eq!(
        store
            .verify_execution(
                &verifier,
                mission,
                execution,
                &observations,
                &now,
                &directory,
                "missing-cut"
            )
            .await
            .unwrap(),
        unknown
    );
    assert_eq!(
        store
            .verify_execution(
                &f.actor(ProcessRole::Worker),
                mission,
                execution,
                &observations,
                &now,
                &directory,
                "bad-role"
            )
            .await,
        Err(MissionError::ScopeDenied)
    );
    for (key, ids) in [
        ("no-observations", vec![]),
        ("insufficient-duration", vec![*observations.last().unwrap()]),
        (
            "observation-gap",
            vec![observations[0], *observations.last().unwrap()],
        ),
    ] {
        assert_eq!(
            store
                .verify_execution(&verifier, mission, execution, &ids, &now, &directory, key)
                .await
                .unwrap()
                .verdict,
            demo::EffectVerdict::Unknown as i32
        );
    }
    let stale = GatewaySession::from_authenticated_driver(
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
                &verifier,
                mission,
                execution,
                &observations,
                &stale,
                &directory,
                "stale"
            )
            .await
            .unwrap()
            .verdict,
        demo::EffectVerdict::Unknown as i32
    );
    std::fs::write(&checkpoint, b"CORRUPT").unwrap();
    assert_eq!(
        store
            .verify_execution(
                &verifier,
                mission,
                execution,
                &observations,
                &now,
                &directory,
                "corrupt-cut"
            )
            .await
            .unwrap()
            .verdict,
        demo::EffectVerdict::Unknown as i32
    );
    std::fs::write(&checkpoint, &retained_cut).unwrap();
    let before = store.read(&operator, mission).await.unwrap();
    let count: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.events WHERE tenant_id=$1",
            &[&s.tenant_id],
        )
        .await
        .unwrap()
        .get(0);
    let suffix = s.tenant_id.simple();
    admin.batch_execute(&format!("CREATE FUNCTION engram.fail_verification_{suffix}() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.tenant_id='{}'::uuid THEN RAISE EXCEPTION 'injected verification failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER fail_verification_{suffix} BEFORE INSERT ON engram.swarm_execution_verifications FOR EACH ROW EXECUTE FUNCTION engram.fail_verification_{suffix}();",s.tenant_id)).await.unwrap();
    assert_eq!(
        store
            .verify_execution(
                &verifier,
                mission,
                execution,
                &observations,
                &now,
                &directory,
                "verify-success"
            )
            .await,
        Err(MissionError::Database)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
    let after: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.events WHERE tenant_id=$1",
            &[&s.tenant_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(after, count);
    admin.batch_execute(&format!("DROP TRIGGER fail_verification_{suffix} ON engram.swarm_execution_verifications; DROP FUNCTION engram.fail_verification_{suffix}();")).await.unwrap();
    let before_outcome_cut = store
        .checkpoint_watermark(&operator, mission, None)
        .await
        .unwrap();
    // A native cut missing this already-admitted execution must not be sealed
    // with a fresh canonical watermark, even before the Outcome is finalized.
    assert_eq!(
        store
            .checkpoint_watermark_for_native(&operator, mission, f.boot, &[], None)
            .await,
        Err(MissionError::StaleRevision)
    );
    let last_native_report = demo::AdapterReport::decode(
        std::fs::read(
            directory.join(
                captured["reports"].as_array().unwrap().last().unwrap()["path"]
                    .as_str()
                    .unwrap(),
            ),
        )
        .unwrap()
        .as_slice(),
    )
    .unwrap();
    let native_reports = vec![demo::GatewayExecutionReconciliation {
        execution_id: last_native_report.execution_id.clone(),
        report_cursor: last_native_report.report_cursor,
        report_sha256: Sha256::digest(last_native_report.encode_to_vec()).to_vec(),
    }];
    assert_eq!(
        store
            .checkpoint_watermark_for_native(
                &operator,
                mission,
                f.boot,
                &native_reports,
                Some(&before_outcome_cut),
            )
            .await
            .unwrap(),
        before_outcome_cut,
    );
    assert_eq!(
        store
            .checkpoint_watermark_for_native(
                &operator,
                mission,
                Uuid::now_v7(),
                &native_reports,
                None,
            )
            .await,
        Err(MissionError::StaleRevision),
    );
    assert!(store
        .checkpoint_watermark_for_native(
            &f.actor(ProcessRole::Worker),
            mission,
            f.boot,
            &native_reports,
            None,
        )
        .await
        .is_err());
    let mut wrong_id = native_reports.clone();
    wrong_id[0].execution_id = Uuid::now_v7().as_bytes().to_vec();
    let mut wrong_cursor = native_reports.clone();
    wrong_cursor[0].report_cursor += 1;
    let mut wrong_sha = native_reports.clone();
    wrong_sha[0].report_sha256[0] ^= 1;
    let duplicate = vec![native_reports[0].clone(), native_reports[0].clone()];
    for invalid in [wrong_id, wrong_cursor, wrong_sha, duplicate] {
        assert_eq!(
            store
                .checkpoint_watermark_for_native(&operator, mission, f.boot, &invalid, None,)
                .await,
            Err(MissionError::StaleRevision),
        );
    }
    let outcome_result = store
        .verify_execution(
            &verifier,
            mission,
            execution,
            &observations,
            &now,
            &directory,
            "verify-success",
        )
        .await
        .unwrap();
    assert_eq!(outcome_result.verdict, demo::EffectVerdict::Verified as i32);
    assert_eq!(
        store
            .checkpoint_watermark(&operator, mission, Some(&before_outcome_cut))
            .await,
        Err(MissionError::StaleRevision)
    );
    assert_eq!(
        store
            .checkpoint_watermark_for_native(
                &operator,
                mission,
                f.boot,
                &native_reports,
                Some(&before_outcome_cut),
            )
            .await,
        Err(MissionError::StaleRevision),
    );
    let finalized_cut = store
        .checkpoint_watermark(&operator, mission, None)
        .await
        .unwrap();
    assert_ne!(finalized_cut.sha256, before_outcome_cut.sha256);
    assert_eq!(
        store
            .verify_execution(
                &verifier,
                mission,
                execution,
                &observations,
                &now,
                &directory,
                "verify-success"
            )
            .await
            .unwrap(),
        outcome_result
    );
    assert_eq!(
        store
            .checkpoint_watermark(&operator, mission, Some(&finalized_cut))
            .await
            .unwrap(),
        finalized_cut
    );
    assert_eq!(
        store
            .checkpoint_watermark_for_native(
                &operator,
                mission,
                f.boot,
                &native_reports,
                Some(&finalized_cut),
            )
            .await
            .unwrap(),
        finalized_cut,
    );
    let current = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        current.tasks["park-first"].status,
        engram_mission::TaskStatus::Verified
    );
    assert!(current
        .resources
        .values()
        .all(|resource| resource.owner.is_none() && resource.fence > 0));
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), current);
    assert_eq!(
        store
            .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
            .await
            .unwrap(),
        request
    );
    let successes: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.action_outcomes WHERE tenant_id=$1 AND status='SUCCEEDED'",
            &[&s.tenant_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(successes, 1);
    let canonical = admin.query(
        "SELECT a.protobuf FROM engram.event_admission_records a JOIN engram.events e USING(tenant_id,site_id,event_id) WHERE e.tenant_id=$1 AND e.event_type='engram.action.outcome.recorded'",
        &[&s.tenant_id],
    ).await.unwrap().into_iter().filter_map(|row| {
        let bytes: Vec<u8> = row.get(0);
        let envelope = engram_core::proto::EventEnvelope::decode(bytes.as_slice()).unwrap();
        let outcome = engram_core::proto::ActionOutcome::decode(envelope.payload.unwrap().value.as_slice()).unwrap();
        (outcome.status == engram_core::proto::ActionOutcomeStatus::Succeeded as i32).then_some(outcome)
    }).collect::<Vec<_>>();
    assert_eq!(canonical.len(), 1);
    assert!(produced_start.is_some() && produced_end.is_some());
    assert_eq!(canonical[0].started_at, produced_start);
    assert_eq!(canonical[0].ended_at, produced_end);
    // Completing the task clears assignment, not the original worker's scoped
    // recovery right. Public context cannot reopen an unassigned task.
    let public_query = demo::MissionContextRequest {
        mission_id: mission.as_bytes().to_vec(),
        ..Default::default()
    };
    let worker = f.actor(ProcessRole::Worker);
    assert!(store
        .read_context(&worker, &public_query)
        .await
        .unwrap()
        .tasks
        .is_empty());
    let public = store
        .read_context(&f.actor(ProcessRole::Supervisor), &public_query)
        .await
        .unwrap();
    assert_eq!(public.tasks[0].state, demo::TaskState::Verified as i32);
    let result_query = demo::MissionResultRequest {
        mission_id: mission.as_bytes().to_vec(),
        selector: Some(demo::mission_result_request::Selector::IdempotencyKey(
            intent.idempotency_key.clone(),
        )),
        max_items: 64,
        max_response_bytes: 65536,
        ..Default::default()
    };
    let result = store.read_result(&worker, &result_query).await.unwrap();
    assert_eq!(result.original_receipt.as_ref(), Some(&request));
    assert_eq!(result.original_intent.as_ref(), Some(&intent));
    let public_outcome = result
        .summary
        .as_ref()
        .unwrap()
        .latest_outcome
        .as_ref()
        .unwrap();
    assert_eq!(
        public_outcome.status,
        engram_core::proto::ActionOutcomeStatus::Succeeded as i32
    );
    assert_eq!(public_outcome.started_at, canonical[0].started_at);
    assert_eq!(public_outcome.ended_at, canonical[0].ended_at);
    assert_eq!(
        public_outcome.observation_ids,
        outcome_result.observation_ids
    );
    assert!(result.history.iter().any(|entry|matches!(&entry.operation,Some(demo::mission_execution_entry::Operation::Outcome(o)) if o.verdict==demo::EffectVerdict::Unknown as i32)));
    assert_eq!(
        public.tasks[0].latest_execution.as_ref(),
        result.summary.as_ref()
    );
    assert!(
        store
            .read_driver_work(&f.actor(ProcessRole::Driver), mission, 0, 0)
            .await
            .unwrap()
            .items
            .is_empty(),
        "only VERIFIED removes execution from driver discovery"
    );
    // Only the admitted public verifier's actual success clears the policy
    // transition barrier; adapter completion or an UNKNOWN report cannot.
    let mut next_policy = f.cedar_policy(&profile);
    next_policy.policy_epoch = 2;
    next_policy.policy_version = "2".into();
    store
        .configure_execution_policy(
            &operator,
            mission,
            &next_policy,
            1,
            "post-verification-policy",
        )
        .await
        .unwrap();
    let after_policy = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        store.rebuild(&operator, mission).await.unwrap(),
        after_policy
    );
    // A genuine canonical Outcome makes this lineage fixture FK-valid. An
    // empty-lineage candidate cannot reuse that immutable Procedure version.
    let procedure = profile.skills[0].procedure.as_ref().unwrap();
    let procedure_id = uuid::Uuid::from_slice(&procedure.procedure_id).unwrap();
    let outcome_id = uuid::Uuid::from_slice(&canonical[0].action_outcome_id).unwrap();
    admin.execute(
        "INSERT INTO engram.procedure_source_outcomes(tenant_id,site_id,procedure_id,procedure_version,action_outcome_id,purpose_scope) VALUES($1,$2,$3,$4,$5,ARRAY[$6])",
        &[&s.tenant_id,&s.site_id,&procedure_id,&procedure.version,&outcome_id,&s.purpose],
    ).await.unwrap();
    let mut later = f.definition.clone();
    later.scope.mission_id = uuid::Uuid::now_v7();
    later.scope.run_id = uuid::Uuid::now_v7();
    store.create(&operator, &later, "create").await.unwrap();
    let before = store.read(&operator, later.scope.mission_id).await.unwrap();
    assert_eq!(
        store
            .configure_execution(&operator, later.scope.mission_id, &profile, "profile")
            .await,
        Err(MissionError::IdempotencyConflict)
    );
    assert_eq!(
        store.read(&operator, later.scope.mission_id).await.unwrap(),
        before
    );
}
