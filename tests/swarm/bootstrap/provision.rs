use crate::{bootstrap::G1BootstrapCandidate, candidate};
use engram_core::robot_manifest::ValidatedRobotManifest;
use engram_core::{demo, event::EventSchemaRegistration};
use engram_hub::mission::{
    execution_schema_registrations, mission_schema_registration, AuthenticatedActor,
};
use engram_hub::{
    append::TrustedEventScope,
    robots::{RobotRegistry, RobotRegistryError},
};
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

pub(super) async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}
pub(super) fn registry() -> Vec<EventSchemaRegistration<'static>> {
    let mut registry = vec![mission_schema_registration()];
    registry.extend(execution_schema_registrations());
    registry
}
pub(super) fn operator(candidate: &G1BootstrapCandidate) -> AuthenticatedActor {
    let d = candidate.definition();
    let s = &d.scope;
    AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        d.operator_actor_id,
        demo::ProcessRole::Operator,
        1,
    )
    .unwrap()
}
async fn counts(admin: &Client, tenant: Uuid) -> (i64, i64, i64) {
    let row=admin.query_one("SELECT (SELECT count(*) FROM engram.actors WHERE tenant_id=$1), (SELECT count(*) FROM engram.event_admission_records WHERE tenant_id=$1), (SELECT count(*) FROM engram.robot_manifest_activations WHERE tenant_id=$1)",&[&tenant]).await.unwrap();
    (row.get(0), row.get(1), row.get(2))
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn replaced_generation_reopens_only_exact_retained_candidate_without_writes() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let mut input = candidate::input();
    let candidate = G1BootstrapCandidate::build(&input).unwrap();
    let registry = registry();
    let mut first = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    let definition = candidate.definition();
    let scope = &definition.scope;
    first
        .store
        .replace_supervisor(
            &operator(&candidate),
            scope.mission_id,
            definition.supervisor_actor_id,
            "restart-exact",
        )
        .await
        .unwrap();
    drop(first);
    let before = counts(&admin, scope.tenant_id).await;
    let mut reopened = candidate.reopen(&url, &registry, 2, false).await.unwrap();
    let current = AuthenticatedActor::from_authenticated_session(
        scope.tenant_id,
        scope.site_id,
        scope.purpose.clone(),
        definition.operator_actor_id,
        demo::ProcessRole::Operator,
        2,
    )
    .unwrap();
    let snapshot = reopened.read(&current, scope.mission_id).await.unwrap();
    assert_eq!(snapshot.coordinator_generation, 2);
    assert_eq!(snapshot.mission_sequence, 3);
    assert!(snapshot.tasks.values().all(|task| task.robot_id.is_none()));
    assert_eq!(counts(&admin, scope.tenant_id).await, before);
    assert!(candidate.reopen(&url, &registry, 1, false).await.is_err());
    input.native.model_sha256[0] ^= 1;
    assert!(G1BootstrapCandidate::build(&input)
        .unwrap()
        .reopen(&url, &registry, 2, false)
        .await
        .is_err());
    assert_eq!(counts(&admin, scope.tenant_id).await, before);
    let missing = G1BootstrapCandidate::build(&candidate::input()).unwrap();
    assert!(missing.reopen(&url, &registry, 2, false).await.is_err());
    assert_eq!(
        counts(&admin, missing.definition().scope.tenant_id).await,
        (0, 0, 0)
    );
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn fenced_replacement_retries_exact_transition_without_advancing_again() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let candidate = G1BootstrapCandidate::build(&candidate::input()).unwrap();
    let registry = registry();
    let mut original = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    let d = candidate.definition();
    let s = &d.scope;
    let current = |generation| {
        AuthenticatedActor::from_authenticated_session(
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            d.operator_actor_id,
            demo::ProcessRole::Operator,
            generation,
        )
        .unwrap()
    };
    let receipt = original
        .store
        .replace_supervisor_at(
            &current(1),
            s.mission_id,
            d.supervisor_actor_id,
            1,
            "restart-one",
        )
        .await
        .unwrap();
    drop(original);
    let before = counts(&admin, s.tenant_id).await;
    let mut reopened = candidate.reopen(&url, &registry, 2, false).await.unwrap();
    assert_eq!(
        reopened
            .replace_supervisor_at(
                &current(2),
                s.mission_id,
                d.supervisor_actor_id,
                1,
                "restart-one"
            )
            .await
            .unwrap(),
        receipt
    );
    assert!(reopened
        .replace_supervisor_at(
            &current(2),
            s.mission_id,
            d.supervisor_actor_id,
            1,
            "unknown-key"
        )
        .await
        .is_err());
    assert!(reopened
        .replace_supervisor_at(
            &current(1),
            s.mission_id,
            d.supervisor_actor_id,
            1,
            "restart-one"
        )
        .await
        .is_err());
    assert!(reopened
        .replace_supervisor_at(
            &current(2),
            s.mission_id,
            d.supervisor_actor_id,
            2,
            "restart-one"
        )
        .await
        .is_err());
    assert!(reopened
        .replace_supervisor_at(&current(2), s.mission_id, Uuid::now_v7(), 1, "restart-one")
        .await
        .is_err());
    assert_eq!(counts(&admin, s.tenant_id).await, before);
    assert_eq!(
        reopened
            .read(&current(2), s.mission_id)
            .await
            .unwrap()
            .coordinator_generation,
        2
    );
    reopened
        .replace_supervisor_at(
            &current(2),
            s.mission_id,
            d.supervisor_actor_id,
            2,
            "restart-two",
        )
        .await
        .unwrap();
    let after = counts(&admin, s.tenant_id).await;
    assert!(reopened
        .replace_supervisor_at(
            &current(3),
            s.mission_id,
            d.supervisor_actor_id,
            1,
            "restart-one"
        )
        .await
        .is_err());
    assert!(reopened
        .replace_supervisor_at(
            &current(3),
            s.mission_id,
            d.supervisor_actor_id,
            0,
            "invalid-zero"
        )
        .await
        .is_err());
    assert!(reopened
        .replace_supervisor_at(
            &current(3),
            s.mission_id,
            d.supervisor_actor_id,
            u64::MAX,
            "invalid-max"
        )
        .await
        .is_err());
    assert_eq!(counts(&admin, s.tenant_id).await, after);
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn provisioning_is_repeatable_and_does_not_activate_cedar_or_assign_work() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let input = candidate::input();
    let candidate = G1BootstrapCandidate::build(&input).unwrap();
    let registry = registry();
    let mut first: crate::bootstrap::ProvisionedMission<'_> = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    let original = first
        .store
        .read(
            &operator(&candidate),
            candidate.definition().scope.mission_id,
        )
        .await
        .unwrap();
    assert_eq!(original.mission_sequence, 2);
    assert!(original.tasks.values().all(|t| t.robot_id.is_none()));
    assert!(first
        .registrations
        .iter()
        .all(|r| r.active.activation_generation == 1 && r.previous_version.is_none()));
    assert_eq!(first.registrations.len(), 7);
    let created = first.created.clone();
    let configured = first.configured.clone();
    drop(first);
    let mut reopened = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    assert_eq!(reopened.created, created);
    assert_eq!(reopened.configured, configured);
    assert!(reopened
        .registrations
        .iter()
        .all(|r| r.application == engram_hub::robots::RegistrationApplication::Idempotent));
    assert_eq!(
        reopened
            .store
            .rebuild(
                &operator(&candidate),
                candidate.definition().scope.mission_id
            )
            .await
            .unwrap(),
        original
    );
    // The setup contract explicitly requires an actual database audit proving
    // that no operative policy, grant, Decision or execution was admitted.
    let row=admin.query_one("SELECT (SELECT count(*) FROM engram.swarm_execution_policies WHERE tenant_id=$1), (SELECT count(*) FROM engram.swarm_execution_requests WHERE tenant_id=$1), (SELECT count(*) FROM engram.swarm_command_outbox WHERE tenant_id=$1)",&[&candidate.definition().scope.tenant_id]).await.unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i64>(2)
        ),
        (0, 0, 0)
    );
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn concurrent_different_initial_manifests_have_one_generation_one_winner() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let input = candidate::input();
    let s = input.native.scope.as_ref().unwrap();
    let tenant = Uuid::from_slice(&s.tenant_id).unwrap();
    let site = Uuid::from_slice(&s.site_id).unwrap();
    let robot = Uuid::from_slice(&input.robots[0].worker.robot_id).unwrap();
    admin.execute("INSERT INTO engram.tenants(tenant_id,display_name) VALUES($1,'Synthetic registration concurrency')",&[&tenant]).await.unwrap();
    admin.execute("INSERT INTO engram.sites(tenant_id,site_id,display_name,purpose_scope) VALUES($1,$2,'Synthetic registration concurrency',ARRAY[$3])",&[&tenant,&site,&s.purpose]).await.unwrap();
    for (actor, kind) in [(robot, "ROBOT"), (input.source.actor_id, "ADAPTER")] {
        admin.execute("INSERT INTO engram.actors(tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES($1,$2,$3,$4,ARRAY[$5])",&[&tenant,&site,&actor,&kind,&s.purpose]).await.unwrap();
    }
    let first = &input.robots[0].manifest;
    let mut changed = first.as_proto().clone();
    changed.manifest_version = "different-initial-2".into();
    let changed = ValidatedRobotManifest::try_from_proto(changed).unwrap();
    let trusted =
        TrustedEventScope::new(tenant, site, input.source.actor_id, robot, &s.purpose).unwrap();
    let a = RobotRegistry::open_local_candidate(&url, trusted.clone()).unwrap();
    let b = RobotRegistry::open_local_candidate(&url, trusted).unwrap();
    let (left, right) = tokio::join!(
        a.register_initial_manifest(first),
        b.register_initial_manifest(&changed)
    );
    assert_ne!(left.is_ok(), right.is_ok());
    let (receipt, loser, winner) = match (left, right) {
        (Ok(receipt), Err(RobotRegistryError::VersionConflict)) => (receipt, &changed, first),
        (Err(RobotRegistryError::VersionConflict), Ok(receipt)) => (receipt, first, &changed),
        other => panic!("unexpected initial race {other:?}"),
    };
    assert_eq!(receipt.active.activation_generation, 1);
    assert_eq!(
        a.register_initial_manifest(winner).await.unwrap().active,
        receipt.active
    );
    let rows=admin.query_one("SELECT (SELECT count(*) FROM engram.robot_manifest_versions WHERE tenant_id=$1), (SELECT count(*) FROM engram.robot_manifest_activations WHERE tenant_id=$1), (SELECT bool_or(integrity_verified) FROM engram.robot_manifest_versions WHERE tenant_id=$1)",&[&tenant]).await.unwrap();
    assert_eq!(
        (
            rows.get::<_, i64>(0),
            rows.get::<_, i64>(1),
            rows.get::<_, bool>(2)
        ),
        (1, 1, false)
    );
    // The existing general registration contract still permits an intentional
    // new-version activation. Only the new initial-only operation is narrower.
    assert_eq!(
        a.register_manifest(loser)
            .await
            .unwrap()
            .active
            .activation_generation,
        2
    );
    assert_eq!(
        a.register_initial_manifest(loser).await.unwrap_err(),
        RobotRegistryError::VersionConflict
    );
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn changed_native_material_cannot_reopen_the_original_setup_receipt() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let mut input = candidate::input();
    let original = G1BootstrapCandidate::build(&input).unwrap();
    let registry = registry();
    let first = original
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    drop(first);
    input.native.model_sha256[0] ^= 1;
    let changed = G1BootstrapCandidate::build(&input).unwrap();
    assert!(matches!(
        changed.provision(&mut admin, &url, &registry).await,
        Err(crate::bootstrap::BootstrapError::Mission(
            engram_mission::MissionError::IdempotencyConflict
        ))
    ));
    let mut retained = original
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    assert_eq!(
        retained
            .store
            .read(&operator(&original), original.definition().scope.mission_id)
            .await
            .unwrap()
            .mission_sequence,
        2
    );
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn initial_identity_must_be_admitted_before_any_manifest_activation() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let input = candidate::input();
    let candidate = G1BootstrapCandidate::build(&input).unwrap();
    // Actual source/schema admission failure, without disabling a trigger or
    // editing immutable rows: this caller omits the mission Event registration.
    let missing_mission = execution_schema_registrations();
    assert!(candidate
        .provision(&mut admin, &url, &missing_mission)
        .await
        .is_err());
    let before = counts(&admin, candidate.definition().scope.tenant_id).await;
    assert_eq!(
        before.2, 0,
        "failed initial identity admission activated manifests"
    );
    let registry = registry();
    let mut recovered = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    assert_eq!(
        recovered
            .store
            .read(
                &operator(&candidate),
                candidate.definition().scope.mission_id
            )
            .await
            .unwrap()
            .mission_sequence,
        2
    );
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn conflicting_source_policy_and_expired_setup_are_write_free() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let mut input = candidate::input();
    let registry = registry();
    let original = G1BootstrapCandidate::build(&input).unwrap();
    drop(
        original
            .provision(&mut admin, &url, &registry)
            .await
            .unwrap(),
    );
    let tenant = original.definition().scope.tenant_id;
    let before = counts(&admin, tenant).await;
    input.driver.signing_key = input.verifier.signing_key.clone();
    // Duplicate private role material is refused before any candidate exists.
    assert!(G1BootstrapCandidate::build(&input).is_err());
    let random = candidate::input();
    input.driver.signing_key = random.driver.signing_key;
    let changed = G1BootstrapCandidate::build(&input).unwrap();
    assert!(matches!(
        changed.provision(&mut admin, &url, &registry).await,
        Err(crate::bootstrap::BootstrapError::InvalidInput(
            "existing source policy"
        ))
    ));
    assert_eq!(counts(&admin, tenant).await, before);
    let mut expired = candidate::input();
    expired.not_after.seconds = chrono::Utc::now().timestamp() - 1;
    expired.not_before.seconds = expired.not_after.seconds - 60;
    let expired = G1BootstrapCandidate::build(&expired).unwrap();
    assert!(matches!(
        expired.provision(&mut admin, &url, &registry).await,
        Err(crate::bootstrap::BootstrapError::InvalidInput(
            "current key validity"
        ))
    ));
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram.tenants WHERE tenant_id=$1",
                &[&expired.definition().scope.tenant_id]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn cold_process_reads_original_admitted_setup_from_retained_signer_material() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let input = candidate::input();
    let candidate = G1BootstrapCandidate::build(&input).unwrap();
    let registry = registry();
    drop(
        candidate
            .provision(&mut admin, &url, &registry)
            .await
            .unwrap(),
    );
    let d = candidate.definition();
    let s = &d.scope;
    let value = serde_json::json!({"tenant":s.tenant_id,"site":s.site_id,"mission":s.mission_id,"purpose":s.purpose,"operator":d.operator_actor_id,"source":input.source.actor_id,"policy":candidate.source_policy().exact_bytes(),"signer":input.source.signing_key.to_bytes().to_vec(),"not_before":input.not_before.seconds,"not_after":input.not_after.seconds});
    let output = crate::cold_process::run(
        &crate::cold_process::directory(),
        &serde_json::to_vec(&value).unwrap(),
        std::process::Command::new(std::env::current_exe().unwrap()).args([
            "--exact",
            "provision::cold_read_process",
            "--ignored",
            "--nocapture",
        ]),
        std::time::Duration::from_secs(10),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "cold read failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("cold canonical setup sequence=2"));
    println!("{stdout}");
}

#[test]
#[ignore = "invoked only by its actual parent-process fixture"]
fn cold_read_process() {
    let Ok(path) = std::env::var("ENGRAM_BOOTSTRAP_PRIVATE_INPUT") else {
        return;
    };
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let id = |name: &str| Uuid::parse_str(value[name].as_str().unwrap()).unwrap();
    let bytes = |name: &str| serde_json::from_value::<Vec<u8>>(value[name].clone()).unwrap();
    let tenant = id("tenant");
    let site = id("site");
    let mission = id("mission");
    let actor = id("operator");
    let purpose = value["purpose"].as_str().unwrap().to_owned();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let registry = registry();
        let mut store = engram_hub::mission::MissionStore::open_local_candidate(
            &std::env::var("ENGRAM_SWARM_TEST_URL").unwrap(),
            engram_hub::mission::OwnerConfiguration {
                tenant_id: tenant,
                site_id: site,
                purpose: purpose.clone(),
                source_actor_id: id("source"),
                operator_actor_id: actor,
            },
            &registry,
            engram_core::source_admission::SourceAdmissionPolicySnapshot::compile(
                bytes("policy").into_boxed_slice(),
            )
            .unwrap(),
            ed25519_dalek::SigningKey::from_bytes(&bytes("signer").try_into().unwrap()),
            engram_core::signature::KeyValidity::new(
                value["not_before"].as_i64().unwrap(),
                0,
                value["not_after"].as_i64().unwrap(),
                0,
            )
            .unwrap(),
        )
        .await
        .unwrap();
        let operator = AuthenticatedActor::from_authenticated_session(
            tenant,
            site,
            purpose,
            actor,
            demo::ProcessRole::Operator,
            1,
        )
        .unwrap();
        let state = store.read(&operator, mission).await.unwrap();
        assert_eq!(state.mission_sequence, 2);
        assert_eq!(state.robots.len(), 7);
        assert_eq!(store.rebuild(&operator, mission).await.unwrap(), state);
        println!("cold canonical setup sequence=2");
    });
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn reopen_refuses_missing_retained_source_policy_without_reseeding() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let candidate = G1BootstrapCandidate::build(&candidate::input()).unwrap();
    let registry = registry();
    drop(
        candidate
            .provision(&mut admin, &url, &registry)
            .await
            .unwrap(),
    );
    let scope = &candidate.definition().scope;
    let before = counts(&admin, scope.tenant_id).await;
    // Explicit corruption of this test's owned database models a missing cut.
    // No ordinary recovery operation may reconstruct the lost policy row.
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute("SET LOCAL session_replication_role = replica")
        .await
        .unwrap();
    assert_eq!(
        tx.execute(
            "DELETE FROM engram.site_event_local_policy WHERE tenant_id=$1 AND site_id=$2",
            &[&scope.tenant_id, &scope.site_id],
        )
        .await
        .unwrap(),
        1
    );
    tx.commit().await.unwrap();
    let refused = candidate.reopen(&url, &registry, 1, false).await.is_err();
    let remaining: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.site_event_local_policy WHERE tenant_id=$1 AND site_id=$2",
            &[&scope.tenant_id, &scope.site_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        remaining, 0,
        "reopen must leave the missing policy row missing"
    );
    assert!(refused);
    assert_eq!(counts(&admin, scope.tenant_id).await, before);
}

#[tokio::test]
#[ignore = "requires the owned PostgreSQL harness"]
async fn reopening_requires_already_admitted_policy_when_requested() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let candidate = G1BootstrapCandidate::build(&candidate::input()).unwrap();
    let registry = registry();
    let mut original = candidate
        .provision(&mut admin, &url, &registry)
        .await
        .unwrap();
    let mission = candidate.definition().scope.mission_id;
    let tenant = candidate.definition().scope.tenant_id;
    let before = counts(&admin, tenant).await;
    assert!(candidate.reopen(&url, &registry, 1, true).await.is_err());
    assert_eq!(counts(&admin, tenant).await, before);
    let row = admin
        .query_one(
            "SELECT count(*) FROM engram.swarm_execution_policies WHERE tenant_id=$1",
            &[&tenant],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, i64>(0), 0);
    original
        .store
        .configure_execution_policy(
            &operator(&candidate),
            mission,
            candidate.policy_candidate(),
            0,
            "synthetic-test-policy",
        )
        .await
        .unwrap();
    let admitted = counts(&admin, tenant).await;
    candidate.reopen(&url, &registry, 1, true).await.unwrap();
    assert_eq!(counts(&admin, tenant).await, admitted);
}
