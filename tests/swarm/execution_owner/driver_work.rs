//! Trusted driver discovery through the canonical owner, never a model route.
use super::fixture;
use engram_core::demo::{self, ProcessRole};
use engram_hub::mission::{
    mission_schema_registration, AuthenticatedActor, DriverWorkPage, GatewaySession,
};
use engram_mission::MissionError;
use prost::Message;
use serde_json::{json, Value};
use uuid::Uuid;

pub fn page_json(page: &DriverWorkPage) -> Value {
    json!({
        "mission_sequence":page.mission_sequence,
        "next_after_request_sequence":page.next_after_request_sequence,
        "has_more":page.has_more,
        "items":page.items.iter().map(|item|json!({
            "execution_id":item.execution_id.to_string(),
            "robot_id":item.robot_id.to_string(),
            "requested_sequence":item.requested_sequence,
            "delivery":item.delivery as i32,
            "last_report_cursor":item.last_report_cursor,
        })).collect::<Vec<_>>()
    })
}

fn report(f: &fixture::Fixture, execution: Uuid) -> demo::AdapterReport {
    demo::AdapterReport {
        schema_version: "engram.swarm-demo/adapter-report.v1".into(),
        execution_id: execution.as_bytes().to_vec(),
        gateway_boot_id: f.boot.as_bytes().to_vec(),
        report_cursor: 1,
        phase: demo::AdapterPhase::Started as i32,
        time: Some(demo::SimulationTime {
            run_id: f.definition.scope.run_id.as_bytes().to_vec(),
            epoch: 1,
            tick: 1,
            dt_numerator: 1,
            dt_denominator: 500,
        }),
        produced_at: Some(prost_types::Timestamp {
            seconds: 1_800_000_000,
            nanos: 0,
        }),
        produced_monotonic_ns: 101,
        ..Default::default()
    }
}

async fn stored_rows(admin: &tokio_postgres::Client, tenant: Uuid) -> Vec<Value> {
    let mut result = vec![];
    for table in [
        "events",
        "event_admission_records",
        "site_event_local_policy",
        "swarm_missions",
        "swarm_mission_history",
        "swarm_operations",
        "swarm_tasks",
        "swarm_robots",
        "swarm_resources",
        "swarm_execution_requests",
        "swarm_command_outbox",
        "swarm_execution_reports",
    ] {
        // xmin detects an otherwise byte-identical rewrite by a read.
        let sql = format!("SELECT coalesce(jsonb_agg(value ORDER BY value::text),'[]'::jsonb) FROM (SELECT to_jsonb(t) || jsonb_build_object('row_version',xmin::text) AS value FROM engram.{table} t WHERE tenant_id=$1) rows");
        result.push(admin.query_one(&sql, &[&tenant]).await.unwrap().get(0));
    }
    result
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one retained execution proves lifecycle visibility, current authorization and cold read recovery"
)]
async fn driver_work_tracks_original_execution_without_writes_or_dispatch() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut schemas = vec![mission_schema_registration()];
    schemas.extend(engram_hub::mission::execution_schema_registrations());
    let registry = Box::leak(schemas.into_boxed_slice());
    let mut store = f.open(&url, registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let driver = f.actor(ProcessRole::Driver);
    let worker = f.actor(ProcessRole::Worker);
    let s = &f.definition.scope;
    let mission = s.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    assert_eq!(
        store.read_driver_work(&driver, mission, 0, 0).await,
        Err(MissionError::ScopeDenied)
    );
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    assert!(store
        .read_driver_work(&driver, mission, 0, 0)
        .await
        .unwrap()
        .items
        .is_empty());
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    let receipt = store
        .request_skill(&worker, &f.intent("skill", false), &gateway)
        .await
        .unwrap();
    let execution = Uuid::from_slice(&receipt.execution_id).unwrap();
    let before = stored_rows(&admin, s.tenant_id).await;
    let pending = store
        .read_driver_work(&driver, mission, 0, 0)
        .await
        .unwrap();
    assert_eq!(pending.items.len(), 1);
    assert_eq!(pending.items[0].execution_id, execution);
    assert_eq!(pending.items[0].robot_id, f.definition.robot_ids[0]);
    assert_eq!(pending.items[0].requested_sequence, receipt.event_cursor);
    assert_eq!(
        pending.items[0].delivery,
        demo::CommandDeliveryState::Pending
    );
    assert_eq!(pending.items[0].last_report_cursor, 0);
    assert_eq!(
        pending.items[0].participant_robot_ids,
        vec![pending.items[0].robot_id]
    );
    assert_eq!(pending.next_after_request_sequence, receipt.event_cursor);
    assert!(!pending.has_more);
    assert_eq!(
        store
            .read_driver_work(&driver, mission, 0, 64)
            .await
            .unwrap(),
        pending
    );
    let end = store
        .read_driver_work(&driver, mission, pending.next_after_request_sequence, 1)
        .await
        .unwrap();
    assert!(end.items.is_empty() && !end.has_more);
    assert_eq!(
        end.next_after_request_sequence,
        pending.next_after_request_sequence
    );
    for (after, count) in [(pending.mission_sequence + 1, 1), (0, 65), (0, u32::MAX)] {
        assert_eq!(
            store.read_driver_work(&driver, mission, after, count).await,
            Err(MissionError::InvalidArgument)
        );
    }
    for role in [
        ProcessRole::Operator,
        ProcessRole::Supervisor,
        ProcessRole::Worker,
        ProcessRole::Verifier,
    ] {
        assert_eq!(
            store.read_driver_work(&f.actor(role), mission, 0, 0).await,
            Err(MissionError::ScopeDenied)
        );
    }
    for (tenant, site, purpose, actor, generation, expected) in [
        (
            Uuid::now_v7(),
            s.site_id,
            s.purpose.clone(),
            f.driver,
            1,
            MissionError::ScopeDenied,
        ),
        (
            s.tenant_id,
            Uuid::now_v7(),
            s.purpose.clone(),
            f.driver,
            1,
            MissionError::ScopeDenied,
        ),
        (
            s.tenant_id,
            s.site_id,
            "other-purpose".into(),
            f.driver,
            1,
            MissionError::ScopeDenied,
        ),
        (
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            f.worker,
            1,
            MissionError::ScopeDenied,
        ),
        (
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            f.driver,
            2,
            MissionError::StaleGeneration,
        ),
    ] {
        let actor = AuthenticatedActor::from_authenticated_session(
            tenant,
            site,
            purpose,
            actor,
            ProcessRole::Driver,
            generation,
        )
        .unwrap();
        assert_eq!(
            store.read_driver_work(&actor, mission, 0, 0).await,
            Err(expected)
        );
    }
    assert_eq!(
        store.read_driver_work(&driver, Uuid::now_v7(), 0, 0).await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(stored_rows(&admin, s.tenant_id).await, before);

    let expired = GatewaySession::from_authenticated_driver(
        f.boot,
        1,
        100 + profile.max_lease_duration_ns,
        1,
        false,
    )
    .unwrap();
    assert_eq!(
        store
            .dispatch_command(&driver, mission, execution, &expired)
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .read_driver_work(&driver, mission, 0, 0)
            .await
            .unwrap(),
        pending,
        "expired lease blocks dispatch, not original-ID discovery"
    );
    store
        .dispatch_command(&driver, mission, execution, &gateway)
        .await
        .unwrap();
    let dispatched = store
        .read_driver_work(&driver, mission, 0, 0)
        .await
        .unwrap();
    assert_eq!(
        dispatched.items[0].delivery,
        demo::CommandDeliveryState::Dispatched
    );
    assert_eq!(dispatched.mission_sequence, pending.mission_sequence);
    assert_eq!(
        dispatched.next_after_request_sequence,
        pending.next_after_request_sequence
    );
    let denied = store
        .request_skill(&worker, &f.intent("denied", false), &gateway)
        .await
        .unwrap();
    assert!(denied.execution_id.is_empty());
    let mut original = report(&f, execution);
    for (phase, delivery) in [
        (
            demo::AdapterPhase::Started,
            demo::CommandDeliveryState::Acknowledged,
        ),
        (
            demo::AdapterPhase::Unknown,
            demo::CommandDeliveryState::Unknown,
        ),
    ] {
        original.phase = phase as i32;
        store
            .record_adapter_report(&driver, mission, &f.signed_report(&original, registry))
            .await
            .unwrap();
        let before = stored_rows(&admin, s.tenant_id).await;
        let page = store
            .read_driver_work(&driver, mission, 0, 1)
            .await
            .unwrap();
        assert_eq!(page.items.len(), 1, "denied attempts are never driver work");
        assert_eq!(page.items[0].delivery, delivery);
        assert_eq!(page.items[0].last_report_cursor, original.report_cursor);
        assert_eq!(page.items[0].requested_sequence, receipt.event_cursor);
        assert_eq!(stored_rows(&admin, s.tenant_id).await, before);
        original.report_cursor += 1;
        original.produced_monotonic_ns += 1;
        original.time.as_mut().unwrap().tick += 1;
    }
    let unknown = store
        .read_driver_work(&driver, mission, 0, 0)
        .await
        .unwrap();
    store.rebuild(&operator, mission).await.unwrap();
    assert_eq!(
        store
            .read_driver_work(&driver, mission, 0, 0)
            .await
            .unwrap(),
        unknown
    );
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.cache/swarm-evidence/execution-owner")
        .join(format!("driver-work-{mission}"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut child = super::process::spawn(
        &directory,
        &json!({"fixture":f.json(),"operation":"read-driver-work"}),
        "cold-driver",
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        if std::time::Instant::now() > deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("cold driver read exceeded its owned deadline");
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(
        super::process::result(&directory, "cold-driver"),
        page_json(&unknown)
    );
    let replacement = Uuid::now_v7();
    admin.execute("INSERT INTO engram.actors(tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES($1,$2,$3,'ADAPTER',ARRAY[$4])", &[&s.tenant_id,&s.site_id,&replacement,&s.purpose]).await.unwrap();
    store
        .replace_supervisor(&operator, mission, replacement, "replace")
        .await
        .unwrap();
    assert_eq!(
        store.read_driver_work(&driver, mission, 0, 0).await,
        Err(MissionError::StaleGeneration)
    );
    let driver = AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        f.driver,
        ProcessRole::Driver,
        2,
    )
    .unwrap();
    let current = store
        .read_driver_work(&driver, mission, 0, 0)
        .await
        .unwrap();
    assert_eq!(
        current.items, unknown.items,
        "new generation reconciles original IDs without changing them"
    );
    let response =
        tokio::spawn(async move { store.read_driver_work(&driver, mission, 0, 0).await })
            .await
            .unwrap()
            .unwrap();
    assert_eq!(
        response, current,
        "the launcher requires a Send owner future"
    );
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn driver_work_refuses_expired_current_source_without_mutating_policy() {
    use engram_core::source_admission::SourceAdmissionPolicySnapshot;
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut document: Value = serde_json::from_slice(f.policy().exact_bytes()).unwrap();
    let end = chrono::Utc::now().timestamp() + 5;
    for source in document["sources"].as_array_mut().unwrap() {
        if source["source_actor_id"] == fixture::hex(f.driver.as_bytes()) {
            source["keys"][0]["not_after"]["seconds"] = json!(end);
        }
    }
    let candidate = SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&document).unwrap().into_boxed_slice(),
    )
    .unwrap();
    let mut store = f.open_with_policy(&url, &registry, candidate).await;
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
    assert!(store
        .read_driver_work(&driver, mission, 0, 0)
        .await
        .unwrap()
        .items
        .is_empty());
    let before = stored_rows(&admin, f.definition.scope.tenant_id).await;
    // The source policy remains append-once. Actual UTC expiry revokes this
    // synthetic driver naturally; no protected policy row is rewritten.
    tokio::time::timeout(std::time::Duration::from_secs(8), async {
        while chrono::Utc::now().timestamp() < end {
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(
        store.read_driver_work(&driver, mission, 0, 0).await,
        Err(MissionError::AdmissionDenied)
    );
    assert_eq!(
        stored_rows(&admin, f.definition.scope.tenant_id).await,
        before
    );
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn driver_work_survives_unrelated_sensor_source_expiry() {
    let f = fixture::Fixture::new();
    let expiring = f.sensor;
    Box::pin(unrelated_source_expiry(f, expiring)).await;
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn driver_work_survives_unrelated_verifier_source_expiry() {
    let f = fixture::Fixture::new();
    let expiring = f.verifier;
    Box::pin(unrelated_source_expiry(f, expiring)).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "actual source expiry preserves read-only recovery while existing dispatch and verification remain denied"
)]
async fn unrelated_source_expiry(f: fixture::Fixture, expiring: Uuid) {
    use engram_core::source_admission::SourceAdmissionPolicySnapshot;
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut document: Value = serde_json::from_slice(f.policy().exact_bytes()).unwrap();
    let end = chrono::Utc::now().timestamp() + 5;
    for source in document["sources"].as_array_mut().unwrap() {
        if source["source_actor_id"] == fixture::hex(expiring.as_bytes()) {
            source["keys"][0]["not_after"]["seconds"] = json!(end);
        }
    }
    let candidate = SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&document).unwrap().into_boxed_slice(),
    )
    .unwrap();
    let mut store = f.open_with_policy(&url, &registry, candidate).await;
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
    let execution = Uuid::from_slice(&receipt.execution_id).unwrap();
    store
        .dispatch_command(&driver, mission, execution, &gateway)
        .await
        .unwrap();
    store
        .record_adapter_report(
            &driver,
            mission,
            &f.signed_report(&report(&f, execution), &registry),
        )
        .await
        .unwrap();
    let before = store
        .read_driver_work(&driver, mission, 0, 0)
        .await
        .unwrap();
    assert_eq!(before.items.len(), 1);
    assert_eq!(before.items[0].execution_id, execution);
    assert_eq!(
        before.items[0].delivery,
        demo::CommandDeliveryState::Acknowledged
    );
    assert_eq!(before.items[0].last_report_cursor, 1);
    let rows = stored_rows(&admin, f.definition.scope.tenant_id).await;
    // Expiry is frozen at dedicated site setup and reached through the actual
    // clock. No source policy/old Event/trigger is modified for this regression.
    tokio::time::timeout(std::time::Duration::from_secs(8), async {
        while chrono::Utc::now().timestamp() < end {
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    let recovered = store.read_driver_work(&driver, mission, 0, 0).await;
    assert_eq!(
        recovered,
        Ok(before),
        "an unrelated expired reporting key cannot hide original driver reconciliation work"
    );
    assert_eq!(
        store
            .dispatch_command(&driver, mission, execution, &gateway)
            .await,
        Err(MissionError::AdmissionDenied),
        "dispatch keeps its complete current-source check"
    );
    assert_eq!(
        store
            .verify_execution(
                &f.actor(ProcessRole::Verifier),
                mission,
                execution,
                &[],
                &gateway,
                std::path::Path::new(".cache"),
                "expired-source-verify"
            )
            .await,
        Err(MissionError::AdmissionDenied),
        "verification keeps its complete current-source check"
    );
    assert_eq!(
        stored_rows(&admin, f.definition.scope.tenant_id).await,
        rows
    );
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "two independently admitted report/index mismatches exercise the actual trusted read seam"
)]
async fn driver_work_validates_original_last_report_lineage() {
    use engram_core::proto::EventEnvelope;
    use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    for mismatch in ["execution", "clock"] {
        let f = fixture::Fixture::new();
        f.setup(&admin).await;
        let profile = f.execution_profile(&url).await;
        let mut store = f.open(&url, &registry).await;
        let operator = f.actor(ProcessRole::Operator);
        let driver = f.actor(ProcessRole::Driver);
        let s = &f.definition.scope;
        store
            .create(&operator, &f.definition, "create")
            .await
            .unwrap();
        store
            .configure_execution(&operator, s.mission_id, &profile, "profile")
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
        let execution = Uuid::from_slice(&receipt.execution_id).unwrap();
        let mut last = report(&f, execution);
        store
            .record_adapter_report(&driver, s.mission_id, &f.signed_report(&last, &registry))
            .await
            .unwrap();
        assert_eq!(
            store
                .read_driver_work(&driver, s.mission_id, 0, 0)
                .await
                .unwrap()
                .items[0]
                .last_report_cursor,
            1
        );
        last.report_cursor = 2;
        last.phase = demo::AdapterPhase::Checkpointed as i32;
        if mismatch == "execution" {
            last.execution_id = Uuid::now_v7().as_bytes().to_vec();
        } else {
            last.produced_monotonic_ns = 99;
        }
        let signed = f.signed_report(&last, &registry);
        let event =
            Uuid::from_slice(&EventEnvelope::decode(signed.as_slice()).unwrap().event_id).unwrap();
        let mut ledger = SiteEventLedger::open_local_candidate(
            &url,
            SiteEventContext::new(s.tenant_id, s.site_id, f.driver, &s.purpose).unwrap(),
            &registry,
            f.policy(),
        )
        .await
        .unwrap();
        let accepted = ledger
            .append_local_candidate_batch(&[&signed])
            .await
            .unwrap();
        assert!(
            matches!(accepted.results.as_slice(), [result] if matches!(result.disposition, EventAppendDisposition::Accepted(durable) if durable.event_id==event))
        );
        // Install only a new, FK-valid but inconsistent projection index under
        // normal app scope. Immutable rows, triggers and source policy remain.
        let tx = admin.transaction().await.unwrap();
        tx.batch_execute("SET LOCAL ROLE engram_app").await.unwrap();
        tx.query_one("SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose',$4,true)", &[&s.tenant_id.to_string(),&s.site_id.to_string(),&f.source.to_string(),&s.purpose]).await.unwrap();
        tx.execute("INSERT INTO engram.swarm_execution_reports(tenant_id,site_id,purpose,purpose_scope,mission_id,execution_id,report_cursor,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,2,$6)", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution,&event]).await.unwrap();
        tx.commit().await.unwrap();
        let before = stored_rows(&admin, s.tenant_id).await;
        let expected = if mismatch == "execution" {
            MissionError::InvalidStoredState
        } else {
            MissionError::ScopeDenied
        };
        assert_eq!(
            store.read_driver_work(&driver, s.mission_id, 0, 0).await,
            Err(expected)
        );
        assert_eq!(stored_rows(&admin, s.tenant_id).await, before);
        println!("driver last report {mismatch} mismatch: admitted Event, typed refusal, no owner writes");
    }
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "two independently registered workers create real simultaneous commands for mission-local pagination"
)]
async fn driver_work_pages_two_real_commands_by_original_request_sequence() {
    use engram_core::source_admission::SourceAdmissionPolicySnapshot;
    use sha2::{Digest, Sha256};
    let mut f = fixture::Fixture::new();
    let mut second = fixture::Fixture::new();
    second.definition.scope = f.definition.scope.clone();
    second.definition.operator_actor_id = f.definition.operator_actor_id;
    second.definition.supervisor_actor_id = f.definition.supervisor_actor_id;
    second.source = f.source;
    second.driver = f.driver;
    second.verifier = f.verifier;
    second.boot = f.boot;
    second.definition.tasks[0].task_name = "park-second".into();
    second.definition.tasks[0].resources = vec!["corridor.beta".into(), "zone.work-c2".into()];
    f.definition.tasks.push(second.definition.tasks[0].clone());
    f.definition.robot_ids.push(second.definition.robot_ids[0]);
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let s = &f.definition.scope;
    for (actor, kind) in [
        (second.worker, "ADAPTER"),
        (second.sensor, "ADAPTER"),
        (second.definition.robot_ids[0], "ROBOT"),
    ] {
        admin.execute("INSERT INTO engram.actors(tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES($1,$2,$3,$4,ARRAY[$5])", &[&s.tenant_id,&s.site_id,&actor,&kind,&s.purpose]).await.unwrap();
    }
    // Provision one complete immutable synthetic source policy before opening
    // this dedicated two-robot site; do not rotate an existing site's policy.
    let mut document: Value = serde_json::from_slice(f.policy().exact_bytes()).unwrap();
    let second_document: Value = serde_json::from_slice(second.policy().exact_bytes()).unwrap();
    let sources = document["sources"].as_array_mut().unwrap();
    let mut sensor = second_document["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|source| source["source_actor_id"] == fixture::hex(second.sensor.as_bytes()))
        .unwrap()
        .clone();
    sensor["keys"][0]["public_key"] = json!(fixture::hex(
        &ed25519_dalek::SigningKey::from_bytes(&[33; 32])
            .verifying_key()
            .to_bytes()
    ));
    sources.push(sensor);
    sources.sort_by_key(|source| source["source_actor_id"].as_str().unwrap().to_string());
    let candidate = SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&document).unwrap().into_boxed_slice(),
    )
    .unwrap();
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut profile = f.execution_profile(&url).await;
    let other_profile = second.execution_profile(&url).await;
    profile.workers.extend(other_profile.workers);
    let mut binding = other_profile.skills[0].clone();
    binding.task_name = "park-second".into();
    binding.request.as_mut().unwrap().operation =
        Some(demo::skill_request::Operation::Park(demo::Park {
            parking_zone: "work-c2".into(),
        }));
    binding.binding_sha256.clear();
    binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
    profile.skills.push(binding);
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open_with_policy(&url, &registry, candidate).await;
    let operator = f.actor(ProcessRole::Operator);
    let driver = f.actor(ProcessRole::Driver);
    let supervisor = f.actor(ProcessRole::Supervisor);
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, s.mission_id, &profile, "profile")
        .await
        .unwrap();
    let mut bundle = f.cedar_policy(&profile);
    let first_principal = format!("principal == EngramSwarm::Worker::\"{}\", action == EngramSwarm::Action::\"park\", resource == EngramSwarm::Robot::\"{}\"", f.worker, second.definition.robot_ids[0]);
    bundle.cedar_policy_text = bundle.cedar_policy_text.replace(
        &first_principal,
        &first_principal.replace(&f.worker.to_string(), &second.worker.to_string()),
    );
    store
        .configure_execution_policy(&operator, s.mission_id, &bundle, 0, "policy")
        .await
        .unwrap();
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    let mut receipts = vec![];
    // Request the lexically later task first. Pagination follows admitted
    // request order, independent of task names or current delivery changes.
    for (f, task, zone) in [
        (&second, "park-second", "work-c2"),
        (&f, "park-first", "work-c1"),
    ] {
        let mut assign = f.intent(&format!("assign-{task}"), true);
        assign.expected_revisions[0].aggregate = format!("task.{task}");
        let Some(demo::worker_intent::Operation::Assignment(a)) = &mut assign.operation else {
            panic!("assignment fixture");
        };
        a.task_name = task.into();
        store.assign(&supervisor, &assign).await.unwrap();
        let mut intent = f.intent(&format!("skill-{task}"), false);
        intent.expected_revisions[0].aggregate = format!("task.{task}");
        let Some(demo::worker_intent::Operation::Skill(skill)) = &mut intent.operation else {
            panic!("skill fixture");
        };
        skill.task_name = task.into();
        skill.request = Some(demo::SkillRequest {
            operation: Some(demo::skill_request::Operation::Park(demo::Park {
                parking_zone: zone.into(),
            })),
        });
        let receipt = store
            .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
            .await
            .unwrap();
        fixture::require_execution(&admin, s.tenant_id, &receipt).await;
        receipts.push(receipt);
    }
    let one = store
        .read_driver_work(&driver, s.mission_id, 0, 1)
        .await
        .unwrap();
    assert!(one.has_more && one.items.len() == 1);
    assert_eq!(
        one.items[0].execution_id.as_bytes(),
        receipts[0].execution_id.as_slice()
    );
    assert_eq!(one.items[0].robot_id, second.definition.robot_ids[0]);
    assert_eq!(one.next_after_request_sequence, receipts[0].event_cursor);
    store
        .dispatch_command(&driver, s.mission_id, one.items[0].execution_id, &gateway)
        .await
        .unwrap();
    let two = store
        .read_driver_work(&driver, s.mission_id, one.next_after_request_sequence, 1)
        .await
        .unwrap();
    assert!(!two.has_more && two.items.len() == 1);
    assert_eq!(
        two.items[0].execution_id.as_bytes(),
        receipts[1].execution_id.as_slice()
    );
    assert_eq!(two.next_after_request_sequence, receipts[1].event_cursor);
    let all = store
        .read_driver_work(&driver, s.mission_id, 0, 0)
        .await
        .unwrap();
    assert_eq!(all.items.len(), 2);
    assert!(!all.has_more);
    assert_eq!(
        all.items[0].delivery,
        demo::CommandDeliveryState::Dispatched
    );
    assert_eq!(all.items[1].delivery, demo::CommandDeliveryState::Pending);
    let tail = store
        .read_driver_work(&driver, s.mission_id, two.next_after_request_sequence, 1)
        .await
        .unwrap();
    assert!(tail.items.is_empty() && !tail.has_more);
    assert_eq!(
        tail.next_after_request_sequence,
        two.next_after_request_sequence
    );
}
