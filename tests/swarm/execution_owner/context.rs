//! Current scoped public reads through the actual mission owner.
use super::fixture;
use engram_core::demo::{self, ProcessRole};
use engram_hub::mission::{mission_schema_registration, AuthenticatedActor, GatewaySession};
use engram_mission::MissionError;
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn public_reads_run_in_a_send_required_service_task() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    // The service owns a process-lifetime schema registry, as this task does.
    let registry = Box::leak(Box::new([mission_schema_registration()]));
    let mut store = f.open(&url, registry).await;
    store
        .create(&f.actor(ProcessRole::Operator), &f.definition, "create")
        .await
        .unwrap();
    let actor = f.actor(ProcessRole::Supervisor);
    let context = demo::MissionContextRequest {
        mission_id: f.definition.scope.mission_id.as_bytes().to_vec(),
        ..Default::default()
    };
    let result = demo::MissionResultRequest {
        mission_id: context.mission_id.clone(),
        selector: Some(demo::mission_result_request::Selector::IdempotencyKey(
            "missing".into(),
        )),
        ..Default::default()
    };
    let (context, result) = tokio::spawn(async move {
        let context = store.read_context(&actor, &context).await.unwrap();
        let result = store.read_result(&actor, &result).await.unwrap();
        (context, result)
    })
    .await
    .unwrap();
    assert_eq!(context.tasks.len(), 1);
    assert_eq!(context.tasks[0].state, demo::TaskState::Ready as i32);
    assert!(!result.found);
    assert_eq!(context.mission_sequence, result.mission_sequence);
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one real current-scope read covers assignment, paging and trusted session isolation"
)]
async fn public_context_is_current_bounded_and_assigned_worker_scoped() {
    let mut f = fixture::Fixture::new();
    f.definition.tasks.push(engram_mission::TaskDefinition {
        task_name: "park-later".into(),
        resources: vec!["corridor.alpha".into(), "zone.work-c1".into()],
    });
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut profile = f.execution_profile(&url).await;
    let mut second_binding = profile.skills[0].clone();
    second_binding.task_name = "park-later".into();
    second_binding.binding_sha256.clear();
    second_binding.binding_sha256 = Sha256::digest(second_binding.encode_to_vec()).to_vec();
    profile.skills.push(second_binding);
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator);
    let supervisor = f.actor(ProcessRole::Supervisor);
    let worker = f.actor(ProcessRole::Worker);
    let s = &f.definition.scope;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .configure_execution(&operator, s.mission_id, &profile, "profile")
        .await
        .unwrap();
    let query = demo::MissionContextRequest {
        mission_id: s.mission_id.as_bytes().to_vec(),
        max_tasks: 1,
        max_response_bytes: 8192,
        ..Default::default()
    };
    let unassigned = store.read_context(&worker, &query).await.unwrap();
    assert!(unassigned.tasks.is_empty());
    assert!(!unassigned.has_more);
    let first = store.read_context(&supervisor, &query).await.unwrap();
    assert_eq!(first.schema_version, "engram.swarm-demo/context.v1");
    assert_eq!(first.tasks.len(), 1);
    assert_eq!(first.tasks[0].task_name, "park-first");
    assert_eq!(first.tasks[0].state, demo::TaskState::Ready as i32);
    assert_eq!(first.tasks[0].skills[0].robot_revision, 1);
    assert!(first.tasks[0].skills[0].robot_available);
    assert!(first.tasks[0]
        .resources
        .iter()
        .all(|r| r.available && !r.held_by_task));
    assert!(first.has_more);
    assert_eq!(first.next_task_name, "park-first");
    store
        .assign(&supervisor, &f.intent("assign", true))
        .await
        .unwrap();
    let stale = demo::MissionContextRequest {
        expected_mission_sequence: first.mission_sequence,
        ..query.clone()
    };
    assert_eq!(
        store.read_context(&supervisor, &stale).await,
        Err(MissionError::StaleRevision)
    );
    let assigned = store.read_context(&worker, &query).await.unwrap();
    assert_eq!(assigned.tasks.len(), 1);
    assert_eq!(assigned.tasks[0].task_revision, 2);
    assert_eq!(
        assigned.tasks[0].assigned_robot_id,
        f.definition.robot_ids[0].as_bytes()
    );
    assert_eq!(assigned.tasks[0].skills[0].robot_revision, 2);
    assert_eq!(
        assigned.tasks[0].skills[0].request,
        profile.skills[0].request
    );
    assert!(!assigned.tasks[0].skills[0].robot_available);
    assert!(assigned.tasks[0]
        .resources
        .iter()
        .all(|r| !r.available && r.held_by_task));
    assert!(!assigned.has_more);
    assert!(assigned.encoded_len() <= 8192);
    let after = demo::MissionContextRequest {
        after_task_name: "park-first".into(),
        expected_mission_sequence: assigned.mission_sequence,
        ..query.clone()
    };
    let second = store.read_context(&supervisor, &after).await.unwrap();
    assert_eq!(second.tasks[0].task_name, "park-later");
    assert!(!second.has_more);
    assert!(second.tasks[0]
        .resources
        .iter()
        .any(|r| !r.available && !r.held_by_task));
    assert!(store
        .read_context(&worker, &after)
        .await
        .unwrap()
        .tasks
        .is_empty());
    for (actor, role, generation, want) in [
        (
            f.worker,
            ProcessRole::Worker,
            2,
            MissionError::StaleGeneration,
        ),
        (
            Uuid::now_v7(),
            ProcessRole::Worker,
            1,
            MissionError::ScopeDenied,
        ),
        (
            f.worker,
            ProcessRole::Supervisor,
            1,
            MissionError::ScopeDenied,
        ),
        (f.driver, ProcessRole::Driver, 1, MissionError::ScopeDenied),
        (
            f.verifier,
            ProcessRole::Verifier,
            1,
            MissionError::ScopeDenied,
        ),
        (
            f.definition.operator_actor_id,
            ProcessRole::Operator,
            1,
            MissionError::ScopeDenied,
        ),
    ] {
        let actor = AuthenticatedActor::from_authenticated_session(
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            actor,
            role,
            generation,
        )
        .unwrap();
        assert_eq!(store.read_context(&actor, &query).await, Err(want));
    }
    let foreign = AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        Uuid::now_v7(),
        s.purpose.clone(),
        f.worker,
        ProcessRole::Worker,
        1,
    )
    .unwrap();
    assert_eq!(
        store.read_context(&foreign, &query).await,
        Err(MissionError::ScopeDenied)
    );
    for invalid in [
        demo::MissionContextRequest {
            max_tasks: 33,
            ..query.clone()
        },
        demo::MissionContextRequest {
            max_response_bytes: 4095,
            ..query.clone()
        },
        demo::MissionContextRequest {
            max_response_bytes: 65537,
            ..query.clone()
        },
        demo::MissionContextRequest {
            after_task_name: "not/a/name".into(),
            ..query.clone()
        },
    ] {
        assert_eq!(
            store.read_context(&supervisor, &invalid).await,
            Err(MissionError::InvalidArgument)
        );
    }
    let before = store.read(&operator, s.mission_id).await.unwrap();
    drop(store);
    let mut reopened = f.open(&url, &registry).await;
    assert_eq!(
        reopened.read_context(&worker, &query).await.unwrap(),
        assigned
    );
    assert_eq!(
        reopened.read(&operator, s.mission_id).await.unwrap(),
        before
    );
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
async fn context_byte_budget_counts_the_complete_actual_page() {
    let mut f = fixture::Fixture::new();
    f.definition.tasks[0]
        .resources
        .extend((0..40).map(|index| format!("resource.{index:02}.{}", "x".repeat(110))));
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let registry = [mission_schema_registration()];
    let mut store = f.open(&url, &registry).await;
    store
        .create(&f.actor(ProcessRole::Operator), &f.definition, "create")
        .await
        .unwrap();
    let actor = f.actor(ProcessRole::Supervisor);
    let mut query = demo::MissionContextRequest {
        mission_id: f.definition.scope.mission_id.as_bytes().to_vec(),
        max_response_bytes: 65536,
        ..Default::default()
    };
    let full = store.read_context(&actor, &query).await.unwrap();
    assert!(full.encoded_len() > 4096);
    assert!(!full.has_more && full.next_task_name.is_empty());
    query.max_response_bytes = u32::try_from(full.encoded_len()).unwrap();
    assert_eq!(store.read_context(&actor, &query).await.unwrap(), full);
    query.max_response_bytes -= 1;
    assert_eq!(
        store.read_context(&actor, &query).await,
        Err(MissionError::ResponseBudgetExceeded)
    );
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one retained original request proves scoped recovery, live delivery state and admitted history paging"
)]
async fn original_result_survives_dispatch_denial_and_cold_recovery() {
    use demo::mission_result_request::Selector;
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
    let supervisor = f.actor(ProcessRole::Supervisor);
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
        .assign(&supervisor, &f.intent("assign", true))
        .await
        .unwrap();
    let query = demo::MissionResultRequest {
        mission_id: mission.as_bytes().to_vec(),
        selector: Some(Selector::IdempotencyKey("skill".into())),
        max_items: 1,
        max_response_bytes: 8192,
        ..Default::default()
    };
    let missing = store.read_result(&worker, &query).await.unwrap();
    assert!(!missing.found && missing.original_receipt.is_none());
    let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
    let intent = f.intent("skill", false);
    let receipt = store
        .request_skill(&worker, &intent, &gateway)
        .await
        .unwrap();
    let execution = Uuid::from_slice(&receipt.execution_id).unwrap();
    let first = store.read_result(&worker, &query).await.unwrap();
    assert_eq!(first.schema_version, "engram.swarm-demo/result.v1");
    assert_eq!(first.original_receipt.as_ref(), Some(&receipt));
    assert_eq!(first.original_intent.as_ref(), Some(&intent));
    assert_eq!(
        first.summary.as_ref().unwrap().command_delivery,
        demo::CommandDeliveryState::Pending as i32
    );
    assert_eq!(first.history.len(), 1);
    assert!(!first.has_more);
    let by_execution = demo::MissionResultRequest {
        selector: Some(Selector::ExecutionId(receipt.execution_id.clone())),
        ..query.clone()
    };
    let public = store.read_result(&supervisor, &by_execution).await.unwrap();
    assert!(public.original_receipt.is_none() && public.original_intent.is_none());
    assert_eq!(public.summary, first.summary);
    assert!(
        !store.read_result(&supervisor, &query).await.unwrap().found,
        "keys are scoped to original authenticated requester"
    );
    store
        .dispatch_command(&f.actor(ProcessRole::Driver), mission, execution, &gateway)
        .await
        .unwrap();
    let dispatched = store.read_result(&worker, &query).await.unwrap();
    assert_eq!(dispatched.mission_sequence, first.mission_sequence);
    assert_eq!(
        dispatched.summary.unwrap().command_delivery,
        demo::CommandDeliveryState::Dispatched as i32
    );
    let denied = store
        .request_skill(&worker, &f.intent("denied-second", false), &gateway)
        .await
        .unwrap();
    assert!(denied.execution_id.is_empty());
    let denied_query = demo::MissionResultRequest {
        selector: Some(Selector::IdempotencyKey("denied-second".into())),
        ..query.clone()
    };
    let denied_result = store.read_result(&worker, &denied_query).await.unwrap();
    assert_eq!(denied_result.original_receipt, Some(denied));
    assert!(denied_result
        .summary
        .unwrap()
        .decision
        .unwrap()
        .execution_id
        .is_empty());
    let mut report = demo::AdapterReport {
        schema_version: "engram.swarm-demo/adapter-report.v1".into(),
        execution_id: receipt.execution_id.clone(),
        gateway_boot_id: f.boot.as_bytes().to_vec(),
        report_cursor: 1,
        phase: demo::AdapterPhase::Started as i32,
        time: Some(demo::SimulationTime {
            run_id: f.definition.scope.run_id.as_bytes().to_vec(),
            epoch: 1,
            tick: 100,
            dt_numerator: 1,
            dt_denominator: 500,
        }),
        produced_at: Some(prost_types::Timestamp {
            seconds: 1_800_000_000,
            nanos: 0,
        }),
        produced_monotonic_ns: 1000,
        ..Default::default()
    };
    let phases = std::iter::once(demo::AdapterPhase::Started)
        .chain(std::iter::repeat_n(demo::AdapterPhase::Checkpointed, 48))
        .chain(std::iter::once(demo::AdapterPhase::Unknown));
    for phase in phases {
        report.phase = phase as i32;
        let bytes = f.signed_report(&report, &registry);
        store
            .record_adapter_report(&f.actor(ProcessRole::Driver), mission, &bytes)
            .await
            .unwrap();
        report.report_cursor += 1;
        report.produced_monotonic_ns += 1;
        report.produced_at.as_mut().unwrap().nanos += 1;
        report.time.as_mut().unwrap().tick += 1;
    }
    let mut page_query = query.clone();
    let mut history = vec![];
    loop {
        let page = store.read_result(&worker, &page_query).await.unwrap();
        assert_eq!(page.original_receipt.as_ref(), Some(&receipt));
        assert_eq!(
            page.summary.as_ref().unwrap().command_delivery,
            demo::CommandDeliveryState::Unknown as i32
        );
        assert_eq!(
            page.summary
                .as_ref()
                .unwrap()
                .latest_report
                .as_ref()
                .unwrap()
                .phase,
            demo::AdapterPhase::Unknown as i32
        );
        assert!(page
            .history
            .iter()
            .all(|item| item.mission_sequence > page_query.after_mission_sequence));
        page_query.after_mission_sequence = page.next_after_mission_sequence;
        history.extend(page.history);
        if !page.has_more {
            break;
        }
    }
    assert_eq!(history.len(), 51);
    assert!(store
        .read_result(&worker, &page_query)
        .await
        .unwrap()
        .history
        .is_empty());
    let large_query = demo::MissionResultRequest {
        max_items: 64,
        max_response_bytes: 65536,
        ..query.clone()
    };
    let full = store.read_result(&worker, &large_query).await.unwrap();
    assert!(full.encoded_len() > 4096 && !full.has_more);
    let exact = demo::MissionResultRequest {
        max_response_bytes: u32::try_from(full.encoded_len()).unwrap(),
        ..large_query
    };
    assert_eq!(store.read_result(&worker, &exact).await.unwrap(), full);
    let mut bounded = demo::MissionResultRequest {
        max_items: 64,
        max_response_bytes: 4096,
        ..query.clone()
    };
    let mut bounded_history = vec![];
    loop {
        let page = store.read_result(&worker, &bounded).await.unwrap();
        assert!(page.encoded_len() <= 4096);
        assert!(!page.history.is_empty());
        bounded.after_mission_sequence = page.next_after_mission_sequence;
        bounded_history.extend(page.history);
        if !page.has_more {
            break;
        }
    }
    assert_eq!(
        bounded_history, history,
        "byte-limited pages neither omit nor duplicate admitted Events"
    );
    let context_query = demo::MissionContextRequest {
        mission_id: query.mission_id.clone(),
        ..Default::default()
    };
    let current = store.read_context(&worker, &context_query).await.unwrap();
    assert_eq!(
        current.tasks[0]
            .latest_execution
            .as_ref()
            .unwrap()
            .decision
            .as_ref()
            .unwrap()
            .execution_id,
        receipt.execution_id,
        "denied attempts cannot hide the original execution"
    );
    for invalid in [
        demo::MissionResultRequest {
            selector: None,
            ..query.clone()
        },
        demo::MissionResultRequest {
            max_items: 65,
            ..query.clone()
        },
        demo::MissionResultRequest {
            after_mission_sequence: u64::MAX,
            ..query.clone()
        },
        demo::MissionResultRequest {
            max_response_bytes: 4095,
            ..query.clone()
        },
    ] {
        assert_eq!(
            store.read_result(&worker, &invalid).await,
            Err(MissionError::InvalidArgument)
        );
    }
    let foreign = demo::MissionResultRequest {
        selector: Some(Selector::ExecutionId(Uuid::now_v7().as_bytes().to_vec())),
        ..query.clone()
    };
    assert_eq!(
        store.read_result(&worker, &foreign).await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store.read_result(&operator, &query).await,
        Err(MissionError::ScopeDenied)
    );
    let s = &f.definition.scope;
    let stale = AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        f.worker,
        ProcessRole::Worker,
        2,
    )
    .unwrap();
    assert_eq!(
        store.read_result(&stale, &query).await,
        Err(MissionError::StaleGeneration)
    );
    let before = store.read_result(&worker, &query).await.unwrap();
    store.rebuild(&operator, mission).await.unwrap();
    assert_eq!(store.read_result(&worker, &query).await.unwrap(), before);
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.cache/swarm-evidence/execution-owner")
        .join(format!("context-cold-{mission}"));
    std::fs::create_dir_all(&directory).unwrap();
    for (name, wire, expected) in [
        ("read-result", query.encode_to_vec(), before.encode_to_vec()),
        (
            "read-context",
            context_query.encode_to_vec(),
            current.encode_to_vec(),
        ),
    ] {
        let spec = serde_json::json!({"fixture":f.json(),"operation":name,"query_wire":wire});
        let mut child = super::process::spawn(&directory, &spec, name);
        let started = std::time::Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            if started.elapsed() > std::time::Duration::from_secs(15) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("cold public read exceeded deadline");
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let actual: Vec<u8> =
            serde_json::from_value(super::process::result(&directory, name)["wire"].clone())
                .unwrap();
        assert_eq!(actual, expected);
    }
    let replacement = Uuid::now_v7();
    admin.execute("INSERT INTO engram.actors(tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES($1,$2,$3,'ADAPTER',ARRAY[$4])",&[&s.tenant_id,&s.site_id,&replacement,&s.purpose]).await.unwrap();
    store
        .replace_supervisor(&operator, mission, replacement, "replacement")
        .await
        .unwrap();
    assert_eq!(
        store.read_result(&worker, &query).await,
        Err(MissionError::StaleGeneration)
    );
    assert_eq!(
        store.read_context(&supervisor, &context_query).await,
        Err(MissionError::ScopeDenied)
    );
    let current_worker = AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        f.worker,
        ProcessRole::Worker,
        2,
    )
    .unwrap();
    let recovered = store.read_result(&current_worker, &query).await.unwrap();
    assert_eq!(recovered.original_receipt, Some(receipt));
    assert_eq!(recovered.original_intent, Some(intent));
    let wrong_supervisor = AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        f.definition.supervisor_actor_id,
        ProcessRole::Supervisor,
        2,
    )
    .unwrap();
    assert_eq!(
        store.read_result(&wrong_supervisor, &by_execution).await,
        Err(MissionError::ScopeDenied)
    );
}
