//! New commands after an operator-fenced replacement; no physical success is invented.
use crate::bootstrap::G1BootstrapCandidate;
use engram_core::demo::{self, ProcessRole};
use engram_hub::mission::{self, AuthenticatedActor, GatewaySession};
use engram_mission::MissionError;
use uuid::Uuid;

fn actor(c: &G1BootstrapCandidate, role: ProcessRole, generation: u64) -> AuthenticatedActor {
    let d = c.definition();
    let id = match role {
        ProcessRole::Operator => d.operator_actor_id,
        ProcessRole::Supervisor => d.supervisor_actor_id,
        ProcessRole::Worker => {
            Uuid::from_slice(&c.execution_profile().workers[0].actor_id).unwrap()
        }
        ProcessRole::Driver => Uuid::from_slice(&c.execution_profile().driver_actor_id).unwrap(),
        _ => unreachable!(),
    };
    AuthenticatedActor::from_authenticated_session(
        d.scope.tenant_id,
        d.scope.site_id,
        d.scope.purpose.clone(),
        id,
        role,
        generation,
    )
    .unwrap()
}

fn intent(c: &G1BootstrapCandidate, assignment: bool) -> demo::WorkerIntent {
    let binding = &c.execution_profile().skills[0];
    let robot = &binding.robot_id;
    demo::WorkerIntent {
        schema_version: "engram.swarm-demo/intent.v1".into(),
        mission_id: c.definition().scope.mission_id.as_bytes().to_vec(),
        idempotency_key: if assignment {
            "assign-after-replacement"
        } else {
            "new-command-after-replacement"
        }
        .into(),
        expected_revisions: vec![
            demo::AggregateRevision {
                aggregate: format!("task.{}", binding.task_name),
                revision: if assignment { 1 } else { 2 },
            },
            demo::AggregateRevision {
                aggregate: format!("robot.{}", Uuid::from_slice(robot).unwrap()),
                revision: if assignment { 1 } else { 2 },
            },
        ],
        operation: Some(if assignment {
            demo::worker_intent::Operation::Assignment(demo::AssignmentIntent {
                task_name: binding.task_name.clone(),
                robot_id: robot.clone(),
            })
        } else {
            demo::worker_intent::Operation::Skill(demo::SkillIntent {
                task_name: binding.task_name.clone(),
                robot_id: robot.clone(),
                stage_name: String::new(),
                request: binding.request.clone(),
            })
        }),
    }
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn full_fleet_new_dispatch_after_replacement_keeps_current_generation_guards() {
    for version in [
        "engram.swarm-demo/execution-profile.v4",
        "engram.swarm-demo/execution-profile.v6",
        "engram.swarm-demo/execution-profile.v7",
    ] {
        Box::pin(qualify(version)).await;
    }
}

async fn qualify(version: &str) {
    let mut input = crate::fleet::input();
    input.source.native.execution_profile_version = version.into();
    let candidate = G1BootstrapCandidate::build_installed(&input).unwrap();
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin =
        crate::provision::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let mut registry = crate::provision::registry();
    registry.extend(mission::mixed_execution_schema_registrations());
    registry.extend(mission::construction_execution_schema_registrations());
    registry.extend(mission::service_execution_schema_registrations());
    registry.extend(mission::carrier_execution_schema_registrations());
    let mut provisioned = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    let store = &mut provisioned.store;
    let mission = candidate.definition().scope.mission_id;
    let policy = candidate.policy_candidate().clone();
    let admitted_policy = store
        .configure_execution_policy(
            &actor(&candidate, ProcessRole::Operator, 1),
            mission,
            &policy,
            0,
            "offline-generation-policy",
        )
        .await
        .unwrap();
    store
        .replace_supervisor_at(
            &actor(&candidate, ProcessRole::Operator, 1),
            mission,
            candidate.definition().supervisor_actor_id,
            1,
            "replace-once",
        )
        .await
        .unwrap();
    // An exact retry only succeeds if the currently retained bundle is unchanged.
    assert_eq!(
        store
            .configure_execution_policy(
                &actor(&candidate, ProcessRole::Operator, 2),
                mission,
                &policy,
                0,
                "offline-generation-policy",
            )
            .await
            .unwrap(),
        admitted_policy,
    );
    store
        .assign(
            &actor(&candidate, ProcessRole::Supervisor, 2),
            &intent(&candidate, true),
        )
        .await
        .unwrap();
    let gateway =
        GatewaySession::from_authenticated_driver(input.source.boot_id, 1, 100, 0, false).unwrap();
    let execution = request_current(
        store,
        &candidate,
        &gateway,
        version == "engram.swarm-demo/execution-profile.v4",
    )
    .await;
    if let Some(execution) = execution {
        dispatch_current(store, &candidate, execution, &gateway, input.source.boot_id).await;
    }
}

async fn request_current(
    store: &mut mission::MissionStore<'_>,
    candidate: &G1BootstrapCandidate,
    gateway: &GatewaySession,
    legacy: bool,
) -> Option<Uuid> {
    let request = intent(candidate, false);
    refuse_changed_request(store, candidate, gateway, &request).await;
    assert_eq!(
        store
            .request_skill(&actor(candidate, ProcessRole::Worker, 1), &request, gateway)
            .await,
        Err(MissionError::StaleGeneration)
    );
    let receipt = store
        .request_skill(&actor(candidate, ProcessRole::Worker, 2), &request, gateway)
        .await
        .unwrap();
    if legacy {
        assert!(receipt.execution_id.is_empty());
        assert_eq!(
            receipt.error.unwrap().reason,
            "SIMULATION_DECISION_NOT_EXECUTABLE"
        );
        return None;
    }
    assert_eq!(
        receipt.execution_id.len(),
        16,
        "operator-fenced replacement must admit a fresh command: {:?}",
        receipt.error
    );
    let execution = Uuid::from_slice(&receipt.execution_id).unwrap();
    assert_eq!(
        store
            .request_skill(&actor(candidate, ProcessRole::Worker, 2), &request, gateway)
            .await
            .unwrap(),
        receipt
    );
    Some(execution)
}

async fn dispatch_current(
    store: &mut mission::MissionStore<'_>,
    candidate: &G1BootstrapCandidate,
    execution: Uuid,
    gateway: &GatewaySession,
    boot: Uuid,
) {
    let mission = candidate.definition().scope.mission_id;
    assert_eq!(
        store
            .dispatch_command(
                &actor(candidate, ProcessRole::Driver, 1),
                mission,
                execution,
                gateway
            )
            .await,
        Err(MissionError::StaleGeneration)
    );
    for changed in [
        GatewaySession::from_authenticated_driver(Uuid::now_v7(), 1, 100, 0, false).unwrap(),
        GatewaySession::from_authenticated_driver(boot, 2, 100, 0, false).unwrap(),
        GatewaySession::from_authenticated_driver(boot, 1, 100, 0, true).unwrap(),
        GatewaySession::from_authenticated_driver(boot, 1, 60_000_000_101, 0, false).unwrap(),
    ] {
        assert!(store
            .dispatch_command(
                &actor(candidate, ProcessRole::Driver, 2),
                mission,
                execution,
                &changed
            )
            .await
            .is_err());
    }
    let dispatched = store
        .dispatch_command(
            &actor(candidate, ProcessRole::Driver, 2),
            mission,
            execution,
            gateway,
        )
        .await
        .unwrap();
    assert_eq!(dispatched.lease.as_ref().unwrap().coordinator_generation, 2);
    assert_eq!(
        dispatched.binding_sha256,
        candidate.execution_profile().skills[0].binding_sha256
    );
    store
        .replace_supervisor_at(
            &actor(candidate, ProcessRole::Operator, 2),
            mission,
            candidate.definition().supervisor_actor_id,
            2,
            "replace-again",
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .dispatch_command(
                &actor(candidate, ProcessRole::Driver, 2),
                mission,
                execution,
                gateway
            )
            .await,
        Err(MissionError::StaleGeneration)
    );
    assert!(
        store
            .dispatch_command(
                &actor(candidate, ProcessRole::Driver, 3),
                mission,
                execution,
                gateway
            )
            .await
            .is_err(),
        "old lease cannot pass the new current generation"
    );
}

async fn refuse_changed_request(
    store: &mut mission::MissionStore<'_>,
    candidate: &G1BootstrapCandidate,
    gateway: &GatewaySession,
    request: &demo::WorkerIntent,
) {
    let worker = actor(candidate, ProcessRole::Worker, 2);
    for change in ["scope", "revision", "binding"] {
        let mut altered = request.clone();
        altered.idempotency_key = format!("refuse-{change}");
        match change {
            "scope" => altered.mission_id = Uuid::now_v7().as_bytes().to_vec(),
            "revision" => altered.expected_revisions[0].revision = 1,
            "binding" => {
                let Some(demo::worker_intent::Operation::Skill(skill)) = &mut altered.operation
                else {
                    unreachable!()
                };
                let Some(demo::skill_request::Operation::Navigate(target)) =
                    &mut skill.request.as_mut().unwrap().operation
                else {
                    unreachable!()
                };
                target.destination_zone = "unlisted-zone".into();
            }
            _ => unreachable!(),
        }
        if let Ok(refused) = store.request_skill(&worker, &altered, gateway).await {
            assert!(refused.execution_id.is_empty(), "{change}");
            assert!(refused.error.is_some(), "{change}");
        }
    }
    let mut changed = candidate.execution_profile().clone();
    changed.authority_epoch += 1;
    assert!(store
        .configure_execution(
            &actor(candidate, ProcessRole::Operator, 2),
            candidate.definition().scope.mission_id,
            &changed,
            "changed-profile"
        )
        .await
        .is_err());
}
