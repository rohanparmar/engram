//! Real owned-DB authority/replay checks; no synthetic physical Outcome is emitted.
use crate::bootstrap::G1BootstrapCandidate;
use engram_core::demo;
use engram_hub::mission::{self, AuthenticatedActor};
use engram_mission::MissionError;
use uuid::Uuid;

#[test]
fn complete_carrier_candidate_uses_exact_v7_mapping_and_peer_provenance() {
    let input = crate::carrier_material::input();
    let candidate = G1BootstrapCandidate::build_installed(&input).unwrap();
    assert_eq!(
        candidate.policy_candidate().context_mapping_version,
        "engram-simulation-cedar-context-v7"
    );
    assert!(candidate
        .execution_profile()
        .skills
        .iter()
        .filter(|b| b.carrier.is_some())
        .all(|b| !b.stage.as_ref().unwrap().completes_task));
    let q = candidate.execution_profile().skills[0]
        .carrier
        .as_ref()
        .unwrap();
    assert_eq!(
        q.carrier_manifest_sha256,
        input.source.robots[1].manifest.identity().storage_digest()
    );
}

fn actor(
    c: &G1BootstrapCandidate,
    id: &[u8],
    role: demo::ProcessRole,
    generation: u64,
) -> AuthenticatedActor {
    let s = &c.definition().scope;
    AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        Uuid::from_slice(id).unwrap(),
        role,
        generation,
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn carrier_peer_consent_rechecks_current_manifest_and_never_fabricates_custody() {
    let input = crate::carrier_material::input();
    let candidate = G1BootstrapCandidate::build_installed(&input).unwrap();
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin =
        crate::provision::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let mut registry = crate::provision::registry();
    registry.extend(mission::construction_execution_schema_registrations());
    registry.extend(mission::service_execution_schema_registrations());
    registry.extend(mission::carrier_execution_schema_registrations());
    let mut provisioned = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    let d = candidate.definition();
    let s = &d.scope;
    let operator = crate::provision::operator(&candidate);
    let primary = &input.source.robots[3].worker;
    let peer = &input.source.robots[1].worker;
    let worker = actor(&candidate, &primary.actor_id, demo::ProcessRole::Worker, 1);
    let peer_actor = actor(&candidate, &peer.actor_id, demo::ProcessRole::Worker, 1);
    prepare_authority(&mut provisioned.store, &candidate, primary).await;
    let mut consent = intent(
        s.mission_id,
        "consent",
        &peer.robot_id,
        2,
        demo::worker_intent::Operation::CooperativeConsent(demo::CooperativeConsentIntent {
            task_name: "solar-04.base".into(),
            stage_name: "handoff".into(),
            primary_robot_id: primary.robot_id.clone(),
            partner_robot_id: peer.robot_id.clone(),
        }),
    );
    consent.schema_version = "engram.swarm-demo/intent.v2".into();
    assert_eq!(
        provisioned
            .store
            .consent_cooperative(&worker, &consent)
            .await,
        Err(MissionError::ScopeDenied)
    );
    let receipt = provisioned
        .store
        .consent_cooperative(&peer_actor, &consent)
        .await
        .unwrap();
    assert_eq!(
        provisioned
            .store
            .consent_cooperative(&peer_actor, &consent)
            .await
            .unwrap(),
        receipt
    );
    missing_custody(
        &mut provisioned.store,
        &candidate,
        primary,
        &worker,
        input.source.boot_id,
    )
    .await;
    let before = provisioned
        .store
        .read(&operator, s.mission_id)
        .await
        .unwrap();
    revoke(&input.source, s, &url).await;
    assert_eq!(
        provisioned
            .store
            .consent_cooperative(&peer_actor, &consent)
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        provisioned
            .store
            .read(&operator, s.mission_id)
            .await
            .unwrap(),
        before
    );
    let row=admin.query_one("SELECT (SELECT count(*) FROM engram.swarm_command_outbox WHERE tenant_id=$1), (SELECT count(*) FROM engram.swarm_execution_requests WHERE tenant_id=$1)",&[&s.tenant_id]).await.unwrap();
    assert_eq!((row.get::<_, i64>(0), row.get::<_, i64>(1)), (0, 0));
}

fn intent(
    mission: Uuid,
    key: &str,
    robot: &[u8],
    revision: u64,
    operation: demo::worker_intent::Operation,
) -> demo::WorkerIntent {
    demo::WorkerIntent {
        schema_version: "engram.swarm-demo/intent.v1".into(),
        mission_id: mission.as_bytes().to_vec(),
        idempotency_key: key.into(),
        expected_revisions: vec![
            demo::AggregateRevision {
                aggregate: "task.solar-04.base".into(),
                revision,
            },
            demo::AggregateRevision {
                aggregate: format!("robot.{}", Uuid::from_slice(robot).unwrap()),
                revision: 1,
            },
        ],
        operation: Some(operation),
    }
}

async fn missing_custody(
    store: &mut mission::MissionStore<'_>,
    candidate: &G1BootstrapCandidate,
    primary: &demo::SimulationWorkerBinding,
    worker: &AuthenticatedActor,
    boot: Uuid,
) {
    let mut command = intent(
        candidate.definition().scope.mission_id,
        "no-held-custody",
        &primary.robot_id,
        3,
        demo::worker_intent::Operation::Skill(demo::SkillIntent {
            task_name: "solar-04.base".into(),
            robot_id: primary.robot_id.clone(),
            stage_name: "handoff".into(),
            request: candidate.execution_profile().skills[0].request.clone(),
        }),
    );
    command.schema_version = "engram.swarm-demo/intent.v2".into();
    command.expected_revisions[1].revision = 2;
    let gateway =
        mission::GatewaySession::from_authenticated_driver(boot, 1, 100, 0, false).unwrap();
    assert_eq!(
        store.request_skill(worker, &command, &gateway).await,
        Err(MissionError::ResourceBusy)
    );
}

async fn revoke(
    input: &crate::bootstrap::BootstrapSourceInput,
    scope: &engram_mission::Scope,
    url: &str,
) {
    let peer_id = Uuid::from_slice(&input.robots[1].worker.robot_id).unwrap();
    let trusted = engram_hub::append::TrustedEventScope::new(
        scope.tenant_id,
        scope.site_id,
        input.source.actor_id,
        peer_id,
        &scope.purpose,
    )
    .unwrap();
    let robots = engram_hub::robots::RobotRegistry::open_local_candidate(url, trusted).unwrap();
    let mut changed = input.robots[1].manifest.as_proto().clone();
    changed.manifest_version = "revoked-carrier-2".into();
    changed
        .sensor_capabilities
        .retain(|sensor| sensor.capability_id != "C2.carrier");
    robots
        .register_manifest(
            &engram_core::robot_manifest::ValidatedRobotManifest::try_from_proto(changed).unwrap(),
        )
        .await
        .unwrap();
}

async fn prepare_authority(
    store: &mut mission::MissionStore<'_>,
    candidate: &G1BootstrapCandidate,
    primary: &demo::SimulationWorkerBinding,
) {
    store
        .configure_execution_policy(
            &crate::provision::operator(candidate),
            candidate.definition().scope.mission_id,
            candidate.policy_candidate(),
            0,
            "synthetic-carrier-policy",
        )
        .await
        .unwrap();
    let supervisor = actor(
        candidate,
        candidate.definition().supervisor_actor_id.as_bytes(),
        demo::ProcessRole::Supervisor,
        1,
    );
    let assign = intent(
        candidate.definition().scope.mission_id,
        "assign",
        &primary.robot_id,
        1,
        demo::worker_intent::Operation::Assignment(demo::AssignmentIntent {
            task_name: "solar-04.base".into(),
            robot_id: primary.robot_id.clone(),
        }),
    );
    store.assign(&supervisor, &assign).await.unwrap();
}
