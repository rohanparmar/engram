//! Actual pinned Cedar evaluation through the public `PostgreSQL` owner seam.
use super::fixture;
use engram_core::{
    demo::{self, ProcessRole},
    proto,
};
use engram_hub::mission::{mission_schema_registration, GatewaySession};
use engram_mission::MissionError;
use prost::Message;
use sha2::{Digest, Sha256};

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one exact candidate and retained canonical results cover the Cedar diagnostic boundary"
)]
async fn actual_cedar_deny_forbid_error_and_exact_permit_are_retained() {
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
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let original = f.cedar_policy(&profile);
    let before = store.read(&operator, mission).await.unwrap();
    let mut bad = original.clone();
    bad.engine_version = "cedar-policy/unsupported".into();
    assert_eq!(
        store
            .configure_execution_policy(&operator, mission, &bad, 0, "bad")
            .await,
        Err(MissionError::InvalidArgument)
    );
    let mut bad = original.clone();
    bad.cedar_policy_text = "permit (principal, action, resource) when { context.unknown };".into();
    assert_eq!(
        store
            .configure_execution_policy(&operator, mission, &bad, 0, "bad-policy")
            .await,
        Err(MissionError::InvalidArgument)
    );
    bad = original.clone();
    bad.cedar_schema_json = b"{}".to_vec();
    assert_eq!(
        store
            .configure_execution_policy(&operator, mission, &bad, 0, "bad-schema")
            .await,
        Err(MissionError::InvalidArgument)
    );
    bad = original.clone();
    bad.execution_profile_sha256 = vec![9; 32];
    assert_eq!(
        store
            .configure_execution_policy(&operator, mission, &bad, 0, "bad-profile")
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .configure_execution_policy(&worker, mission, &original, 0, "worker-policy")
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
    let forbid = format!("forbid (principal == EngramSwarm::Worker::\"{}\", action == EngramSwarm::Action::\"park\", resource == EngramSwarm::Robot::\"{}\")",f.worker,f.definition.robot_ids[0]);
    let cases = [
        ("deny", String::new(), proto::EvaluationResult::Deny),
        (
            "forbid",
            format!("{}\n{forbid};", original.cedar_policy_text),
            proto::EvaluationResult::Deny,
        ),
        (
            "error",
            format!(
                "{}\n{forbid} when {{ context.max_duration_ticks + 9223372036854775807 > 0 }};",
                original.cedar_policy_text
            ),
            proto::EvaluationResult::Error,
        ),
        (
            "permit",
            original.cedar_policy_text.clone(),
            proto::EvaluationResult::Allow,
        ),
    ];
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.cache/swarm-evidence/execution-owner")
        .join(format!("cedar-{mission}"));
    std::fs::create_dir_all(&directory).unwrap();
    for (index, (key, text, result)) in cases.into_iter().enumerate() {
        let mut bundle = original.clone();
        bundle.policy_epoch = u64::try_from(index).unwrap() + 1;
        bundle.policy_version = bundle.policy_epoch.to_string();
        bundle.cedar_policy_text = text;
        let configured = store
            .configure_execution_policy(&operator, mission, &bundle, bundle.policy_epoch - 1, key)
            .await
            .unwrap();
        assert_eq!(
            store
                .configure_execution_policy(
                    &operator,
                    mission,
                    &bundle,
                    bundle.policy_epoch - 1,
                    key
                )
                .await
                .unwrap(),
            configured
        );
        let request_key = format!("skill-{key}");
        let intent = f.intent(&request_key, false);
        let receipt = store
            .request_skill(&worker, &intent, &gateway)
            .await
            .unwrap();
        assert_eq!(
            receipt.execution_id.is_empty(),
            result != proto::EvaluationResult::Allow
        );
        assert_eq!(
            store
                .request_skill(&worker, &intent, &gateway)
                .await
                .unwrap(),
            receipt
        );
        let row=admin.query_one("SELECT a.protobuf FROM engram.swarm_execution_requests r JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE r.tenant_id=$1 AND r.decision_id=$2", &[&f.definition.scope.tenant_id,&uuid::Uuid::from_slice(&receipt.decision_id).unwrap()]).await.unwrap();
        let bytes: Vec<u8> = row.get(0);
        let event = proto::EventEnvelope::decode(bytes.as_slice()).unwrap();
        let history =
            demo::MissionExecutionEvent::decode(event.payload.unwrap().value.as_slice()).unwrap();
        let mut malformed = history.clone();
        if let Some(demo::mission_execution_event::Operation::Requested(record)) =
            &mut malformed.operation
        {
            let evaluation = record
                .input
                .as_mut()
                .unwrap()
                .policy_evaluation
                .as_mut()
                .unwrap();
            evaluation.request_json = b"null".to_vec();
            evaluation.request_sha256 = Sha256::digest(&evaluation.request_json).to_vec();
        }
        let registration = registry
            .iter()
            .find(|schema| schema.event_type == "engram.swarm.execution.changed")
            .unwrap();
        assert!(
            (registration.validator)(
                &malformed.encode_to_vec(),
                engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS
            )
            .is_err(),
            "a digest-consistent null is not a typed server-built Cedar request"
        );
        let Some(demo::mission_execution_event::Operation::Requested(record)) = history.operation
        else {
            panic!("requested Event")
        };
        let evaluation = record.input.unwrap().policy_evaluation.unwrap();
        assert_eq!(evaluation.result, result as i32);
        assert_eq!(
            evaluation.policy_bundle_sha256,
            Sha256::digest(bundle.encode_to_vec()).as_slice()
        );
        assert_eq!(
            evaluation.request_sha256,
            Sha256::digest(&evaluation.request_json).as_slice()
        );
        assert_eq!(
            record.decision.as_ref().unwrap().policy_result,
            result as i32
        );
        assert_eq!(
            record
                .decision
                .as_ref()
                .unwrap()
                .policy_version
                .as_ref()
                .unwrap()
                .content_hash,
            evaluation.policy_bundle_sha256
        );
        let count: i64 = admin
            .query_one(
                "SELECT count(*) FROM engram.swarm_command_outbox WHERE tenant_id=$1",
                &[&f.definition.scope.tenant_id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, i64::from(result == proto::EvaluationResult::Allow));
        if result == proto::EvaluationResult::Error {
            // Establish Cedar's actual skip-on-error behavior independently:
            // the permissive policy wins while the erroring forbid is skipped.
            let value: serde_json::Value =
                serde_json::from_slice(&evaluation.request_json).unwrap();
            let schema = cedar_policy::Schema::from_json_value(
                serde_json::from_slice(&bundle.cedar_schema_json).unwrap(),
            )
            .unwrap();
            let action: cedar_policy::EntityUid = "EngramSwarm::Action::\"park\"".parse().unwrap();
            let context = cedar_policy::Context::from_json_value(
                value["context"].clone(),
                Some((&schema, &action)),
            )
            .unwrap();
            let request = cedar_policy::Request::new(
                format!("EngramSwarm::Worker::\"{}\"", f.worker)
                    .parse()
                    .unwrap(),
                action,
                format!("EngramSwarm::Robot::\"{}\"", f.definition.robot_ids[0])
                    .parse()
                    .unwrap(),
                context,
                Some(&schema),
            )
            .unwrap();
            let response = cedar_policy::Authorizer::new().is_authorized(
                &request,
                &bundle.cedar_policy_text.parse().unwrap(),
                &cedar_policy::Entities::empty(),
            );
            assert_eq!(response.decision(), cedar_policy::Decision::Allow);
            assert!(response.diagnostics().errors().next().is_some());
        }
        std::fs::write(
            directory.join(format!("{key}.bundle.pb")),
            bundle.encode_to_vec(),
        )
        .unwrap();
        std::fs::write(
            directory.join(format!("{key}.cedar")),
            &bundle.cedar_policy_text,
        )
        .unwrap();
        std::fs::write(
            directory.join(format!("{key}.request.json")),
            &evaluation.request_json,
        )
        .unwrap();
        std::fs::write(
            directory.join(format!("{key}.evaluation.pb")),
            evaluation.encode_to_vec(),
        )
        .unwrap();
    }
    let current = store.read(&operator, mission).await.unwrap();
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), current);
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "pending versus released command dispositions share the same real policy-transition scenario"
)]
async fn policy_epoch_fences_pending_commands_and_holds_released_or_unknown_grants() {
    for mode in ["pending", "released", "acknowledged", "unknown"] {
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
        let intent = f.intent("skill", false);
        let receipt = store
            .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
            .await
            .unwrap();
        let execution = uuid::Uuid::from_slice(&receipt.execution_id).unwrap();
        if mode != "pending" {
            store
                .dispatch_command(&driver, mission, execution, &gateway)
                .await
                .unwrap();
        }
        if ["acknowledged", "unknown"].contains(&mode) {
            let mut report = demo::AdapterReport {
                schema_version: "engram.swarm-demo/adapter-report.v1".into(),
                execution_id: receipt.execution_id.clone(),
                gateway_boot_id: f.boot.as_bytes().to_vec(),
                time: Some(demo::SimulationTime {
                    run_id: f.definition.scope.run_id.as_bytes().to_vec(),
                    epoch: 1,
                    tick: 1,
                    dt_numerator: 1,
                    dt_denominator: 500,
                }),
                report_cursor: 1,
                phase: demo::AdapterPhase::Started as i32,
                produced_at: Some(prost_types::Timestamp {
                    seconds: 1_700_000_000,
                    nanos: 0,
                }),
                produced_monotonic_ns: 101,
                ..Default::default()
            };
            store
                .record_adapter_report(&driver, mission, &f.signed_report(&report, &registry))
                .await
                .unwrap();
            if mode == "unknown" {
                report.report_cursor = 2;
                report.phase = demo::AdapterPhase::Unknown as i32;
                report.time.as_mut().unwrap().tick = 2;
                report.produced_monotonic_ns = 102;
                store
                    .record_adapter_report(&driver, mission, &f.signed_report(&report, &registry))
                    .await
                    .unwrap();
            }
        }
        let before = store.read(&operator, mission).await.unwrap();
        let mut next = f.cedar_policy(&profile);
        next.policy_epoch = 2;
        next.policy_version = "2".into();
        if mode == "pending" {
            let changed = store
                .configure_execution_policy(&operator, mission, &next, 1, "replace-policy")
                .await
                .unwrap();
            assert_eq!(
                store
                    .configure_execution_policy(&operator, mission, &next, 1, "replace-policy")
                    .await
                    .unwrap(),
                changed
            );
            assert_eq!(
                store
                    .dispatch_command(&driver, mission, execution, &gateway)
                    .await,
                Err(MissionError::ScopeDenied)
            );
            assert_eq!(
                store
                    .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
                    .await,
                Err(MissionError::ScopeDenied)
            );
            assert_eq!(
                store
                    .configure_execution_policy(
                        &operator,
                        mission,
                        &f.cedar_policy(&profile),
                        0,
                        "cedar-policy"
                    )
                    .await,
                Err(MissionError::ScopeDenied)
            );
            let mut altered = next.clone();
            altered.policy_name = "changed".into();
            assert_eq!(
                store
                    .configure_execution_policy(&operator, mission, &altered, 1, "replace-policy")
                    .await,
                Err(MissionError::IdempotencyConflict)
            );
        } else {
            assert_eq!(
                store
                    .configure_execution_policy(&operator, mission, &next, 1, "replace-policy")
                    .await,
                Err(MissionError::ResourceBusy),
                "{mode}"
            );
            assert_eq!(store.read(&operator, mission).await.unwrap(), before);
        }
        let work = store
            .read_driver_work(&driver, mission, 0, 0)
            .await
            .unwrap();
        assert_eq!(
            work.items.len(),
            1,
            "policy/dispatch barriers cannot conceal unresolved work: {mode}"
        );
        assert_eq!(work.items[0].execution_id, execution);
        assert_eq!(
            work.items[0].delivery,
            match mode {
                "pending" => demo::CommandDeliveryState::Pending,
                "released" => demo::CommandDeliveryState::Dispatched,
                "acknowledged" => demo::CommandDeliveryState::Acknowledged,
                "unknown" => demo::CommandDeliveryState::Unknown,
                _ => panic!("unsupported case"),
            }
        );
        let current = store.read(&operator, mission).await.unwrap();
        assert!(current
            .resources
            .values()
            .all(|resource| resource.owner.is_some()));
        assert_eq!(store.rebuild(&operator, mission).await.unwrap(), current);
        let count:i64=admin.query_one("SELECT count(*) FROM engram.swarm_execution_requests WHERE tenant_id=$1 AND execution_id IS NOT NULL",&[&f.definition.scope.tenant_id]).await.unwrap().get(0);
        assert_eq!(count, 1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn independent_policy_update_and_dispatch_processes_cannot_both_win() {
    for _ in 0..3 {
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
        drop(store);
        let mut next = f.cedar_policy(&profile);
        next.policy_epoch = 2;
        next.policy_version = "2".into();
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.cache/swarm-evidence/execution-owner")
            .join(format!("policy-race-{mission}"));
        std::fs::create_dir_all(&directory).unwrap();
        let bundle_path = directory.join("candidate.pb");
        std::fs::write(&bundle_path, next.encode_to_vec()).unwrap();
        let results=super::process::concurrent(&directory,[
            serde_json::json!({"fixture":f.json(),"operation":"policy-update","bundle_path":bundle_path}),
            serde_json::json!({"fixture":f.json(),"operation":"dispatch","execution_id":execution.to_string()}),
        ]).await;
        assert_eq!(
            results.iter().filter(|r| r["accepted"] == true).count(),
            1,
            "{results:?}"
        );
        let row=admin.query_one("SELECT state,(SELECT max(policy_epoch)::text FROM engram.swarm_execution_policies WHERE tenant_id=$1) FROM engram.swarm_command_outbox WHERE tenant_id=$1 AND execution_id=$2",&[&f.definition.scope.tenant_id,&execution]).await.unwrap();
        if results[0]["accepted"] == true {
            assert_eq!(row.get::<_, String>(0), "PENDING");
            assert_eq!(row.get::<_, String>(1), "2");
            assert_eq!(results[1]["error"], "ScopeDenied");
        } else {
            assert_eq!(row.get::<_, String>(0), "DISPATCHED");
            assert_eq!(row.get::<_, String>(1), "1");
            assert_eq!(results[0]["error"], "ResourceBusy");
        }
    }
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one actual bundle admission establishes atomicity and the dispatch-time current-context recheck"
)]
async fn policy_admission_is_atomic_and_dispatch_re_evaluates_current_context() {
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
    let mut bundle = f.cedar_policy(&profile);
    bundle.cedar_policy_text = bundle.cedar_policy_text.replace(
        "context.assignment_fence != \"0\"",
        "context.assignment_fence != \"0\" && context.gateway_monotonic_ns == \"100\"",
    );
    let s = &f.definition.scope;
    for (actor, generation, want) in [
        (f.worker, 1, MissionError::ScopeDenied),
        (
            f.definition.operator_actor_id,
            2,
            MissionError::StaleGeneration,
        ),
    ] {
        let denied = engram_hub::mission::AuthenticatedActor::from_authenticated_session(
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            actor,
            ProcessRole::Operator,
            generation,
        )
        .unwrap();
        assert_eq!(
            store
                .configure_execution_policy(&denied, mission, &bundle, 0, "policy")
                .await,
            Err(want)
        );
    }
    let before = store.read(&operator, mission).await.unwrap();
    let suffix = s.tenant_id.simple();
    admin.batch_execute(&format!("CREATE FUNCTION engram.fail_policy_{suffix}() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.tenant_id='{}'::uuid THEN RAISE EXCEPTION 'injected policy index failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER fail_policy_{suffix} BEFORE INSERT ON engram.swarm_execution_policies FOR EACH ROW EXECUTE FUNCTION engram.fail_policy_{suffix}();",s.tenant_id)).await.unwrap();
    assert_eq!(
        store
            .configure_execution_policy(&operator, mission, &bundle, 0, "policy")
            .await,
        Err(MissionError::Database)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
    let events: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.events WHERE tenant_id=$1",
            &[&s.tenant_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(events, 2);
    admin.batch_execute(&format!("DROP TRIGGER fail_policy_{suffix} ON engram.swarm_execution_policies; DROP FUNCTION engram.fail_policy_{suffix}();")).await.unwrap();
    store
        .configure_execution_policy(&operator, mission, &bundle, 0, "policy")
        .await
        .unwrap();
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    let intent = f.intent("skill", false);
    let receipt = store
        .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
        .await
        .unwrap();
    fixture::require_execution(&admin, s.tenant_id, &receipt).await;
    let execution = uuid::Uuid::from_slice(&receipt.execution_id).unwrap();
    let later = GatewaySession::from_authenticated_driver(f.boot, 1, 101, 1, false).unwrap();
    assert_eq!(
        store
            .dispatch_command(&f.actor(ProcessRole::Driver), mission, execution, &later)
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .request_skill(&f.actor(ProcessRole::Worker), &intent, &later)
            .await,
        Err(MissionError::ScopeDenied)
    );
    let state: String = admin
        .query_one(
            "SELECT state FROM engram.swarm_command_outbox WHERE tenant_id=$1 AND execution_id=$2",
            &[&s.tenant_id, &execution],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(state, "PENDING");
    let current = store.read(&operator, mission).await.unwrap();
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), current);
}
