use chrono::{DateTime, Utc};
use engram_core::proto::{
    CapabilityStatus, CoordinateFrameDefinition, NetworkCapability, PrivacyClass, RobotManifest,
    SafetyProfile, SkillCapability,
};
use engram_core::robot_manifest::CompatibilityKind;
use engram_core::robot_manifest::ValidatedRobotManifest;
use engram_hub::append::TrustedEventScope;
use engram_hub::robots::{
    list_manifest_history_in_scoped_transaction, RegistrationApplication, RobotRegistry,
    RobotRegistryError,
};
use prost_types::{Struct, Timestamp};
use tokio_postgres::{NoTls, Transaction};
use uuid::Uuid;

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

fn scope() -> TrustedEventScope {
    TrustedEventScope::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(ACTOR_ID),
        uuid(ROBOT_ID),
        "fixture",
    )
    .unwrap()
}

fn manifest(version: &str, hash_byte: u8) -> ValidatedRobotManifest {
    ValidatedRobotManifest::try_from_proto(RobotManifest {
        robot_id: uuid(ROBOT_ID).as_bytes().to_vec(),
        manifest_version: version.to_owned(),
        embodiment_family: "mobile-base".to_owned(),
        software_versions: vec![],
        sensor_capabilities: vec![],
        effector_capabilities: vec![],
        skills: vec![SkillCapability {
            skill_name: "navigate".to_owned(),
            versions: vec!["1".to_owned()],
            procedure_ids: vec![],
            adapter_id: "nav".to_owned(),
            certificate_id: vec![],
            status: CapabilityStatus::Available as i32,
        }],
        coordinate_frames: vec![CoordinateFrameDefinition {
            frame_id: "base".to_owned(),
            parent_frame_id: String::new(),
            transform_from_parent: None,
            transform_evidence_id: vec![],
        }],
        payload_and_reach_limits: Some(Struct::default()),
        supported_privacy_classes: vec![PrivacyClass::SiteInternal as i32],
        local_model_capabilities: vec![],
        network_capabilities: Some(NetworkCapability {
            public_cloud_available: false,
            site_network_available: true,
            estimated_upstream_bytes_per_second: 1,
            estimated_downstream_bytes_per_second: 1,
            supported_transports: vec!["grpc".to_owned()],
        }),
        safety_profile: Some(SafetyProfile {
            profile_id: "fixture".to_owned(),
            version: "1".to_owned(),
            protected_effect_classes: vec![],
            hard_stop_conditions: vec!["estop".to_owned()],
            content_hash: vec![2; 32],
        }),
        issued_at: Some(Timestamp {
            seconds: 1_700_000_000,
            nanos: 0,
        }),
        signature: None,
        content_hash: vec![hash_byte; 32],
    })
    .unwrap()
}

async fn install_scope(transaction: &Transaction<'_>, purpose: &str) {
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await
        .unwrap();
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[&TENANT_ID, &SITE_ID, &ACTOR_ID, &purpose],
        )
        .await
        .unwrap();
}

async fn scoped_update_error(database_url: &str, statement: &str) -> String {
    let (mut client, connection) = tokio_postgres::connect(database_url, NoTls).await.unwrap();
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let transaction = client.transaction().await.unwrap();
    install_scope(&transaction, "fixture").await;
    transaction
        .execute(statement, &[&uuid(ROBOT_ID)])
        .await
        .unwrap_err()
        .code()
        .expect("PostgreSQL failure has SQLSTATE")
        .code()
        .to_owned()
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one disposable lifecycle proves registration, retained history, and Scope hiding"
)]
async fn registration_is_idempotent_and_versions_activate_monotonically() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let registry = RobotRegistry::open_local_candidate(&database_url, scope()).unwrap();

    let first_candidate = manifest("1", 1);
    let replay_candidate = manifest("1", 1);
    let (left, right) = tokio::join!(
        registry.register_manifest(&first_candidate),
        registry.register_manifest(&replay_candidate)
    );
    let receipts = [left.unwrap(), right.unwrap()];
    let first = receipts
        .iter()
        .find(|receipt| receipt.application == RegistrationApplication::Inserted)
        .expect("one concurrent caller inserts");
    let replay = receipts
        .iter()
        .find(|receipt| receipt.application == RegistrationApplication::Idempotent)
        .expect("the concurrent exact replay is idempotent");
    assert_eq!(first.application, RegistrationApplication::Inserted);
    assert_eq!(first.active.activation_generation, 1);
    assert_eq!(replay.application, RegistrationApplication::Idempotent);
    assert_eq!(replay.active, first.active);

    assert_eq!(
        registry
            .register_manifest(&manifest("1", 9))
            .await
            .unwrap_err(),
        RobotRegistryError::VersionConflict
    );

    let second = registry.register_manifest(&manifest("2", 2)).await.unwrap();
    assert_eq!(second.application, RegistrationApplication::Inserted);
    assert_eq!(second.previous_version.as_deref(), Some("1"));
    assert_eq!(second.active.activation_generation, 2);
    assert!(second.compatibility.is_some());
    assert_ne!(second.active, first.active);
    assert_eq!(
        registry
            .register_manifest(&manifest("1", 1))
            .await
            .unwrap_err(),
        RobotRegistryError::HistoricalVersion
    );
    assert_eq!(
        scoped_update_error(
            &database_url,
            "UPDATE engram.robot_manifest_active
             SET activated_at = activated_at + interval '1 second'
             WHERE robot_id = $1",
        )
        .await,
        "42501"
    );
    assert_eq!(
        scoped_update_error(
            &database_url,
            "UPDATE engram.robot_manifest_active
             SET active_manifest_version = '1', activation_generation = 3
             WHERE robot_id = $1",
        )
        .await,
        "23514"
    );

    let inactive = manifest("never-activated", 3);
    let (mut writer, writer_connection) =
        tokio_postgres::connect(&database_url, NoTls).await.unwrap();
    tokio::spawn(async move {
        let _ = writer_connection.await;
    });
    let writer_transaction = writer.transaction().await.unwrap();
    install_scope(&writer_transaction, "fixture").await;
    writer_transaction
        .execute(
            "INSERT INTO engram.robot_manifest_versions (
                tenant_id, site_id, robot_id, manifest_version, manifest_wire,
                manifest_storage_sha256, declared_content_hash, issued_at,
                registered_by_actor_id, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, ARRAY['fixture'])",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(ROBOT_ID),
                &inactive.identity().manifest_version(),
                &inactive.storage_bytes(),
                &inactive.identity().storage_digest().as_slice(),
                &inactive.identity().declared_content_hash().as_slice(),
                &DateTime::<Utc>::from_timestamp(1_700_000_003, 0).unwrap(),
                &uuid(ACTOR_ID),
            ],
        )
        .await
        .unwrap();
    writer_transaction.commit().await.unwrap();

    let (mut client, connection) = tokio_postgres::connect(&database_url, NoTls).await.unwrap();
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let transaction = client.transaction().await.unwrap();
    install_scope(&transaction, "fixture").await;
    let history = list_manifest_history_in_scoped_transaction(&transaction, uuid(ROBOT_ID))
        .await
        .unwrap()
        .expect("the scoped robot history is visible");
    transaction.commit().await.unwrap();

    assert_eq!(history.robot_id, uuid(ROBOT_ID));
    assert_eq!(history.active_manifest_version, "2");
    assert_eq!(history.active_activation_generation, 2);
    assert_eq!(history.versions.len(), 3);
    assert_eq!(
        history.versions[0].manifest.identity().manifest_version(),
        "1"
    );
    assert_eq!(
        history.versions[0].activation.as_ref().unwrap().generation,
        1
    );
    assert_eq!(history.versions[0].compatibility_from_previous, None);
    assert_eq!(
        history.versions[1].manifest.identity().manifest_version(),
        "2"
    );
    assert_eq!(
        history.versions[1].activation.as_ref().unwrap().generation,
        2
    );
    assert_eq!(
        history.versions[1]
            .compatibility_from_previous
            .as_ref()
            .unwrap()
            .kind(),
        CompatibilityKind::Indeterminate
    );
    assert!(history.versions[1]
        .compatibility_from_previous
        .as_ref()
        .unwrap()
        .invalidates_bindings());
    assert_eq!(
        history.versions[2].manifest.identity().manifest_version(),
        "never-activated"
    );
    assert_eq!(history.versions[2].activation, None);
    assert_eq!(history.versions[2].compatibility_from_previous, None);

    let (mut hidden_client, hidden_connection) =
        tokio_postgres::connect(&database_url, NoTls).await.unwrap();
    tokio::spawn(async move {
        let _ = hidden_connection.await;
    });
    let hidden_transaction = hidden_client.transaction().await.unwrap();
    install_scope(&hidden_transaction, "other-purpose").await;
    assert!(
        list_manifest_history_in_scoped_transaction(&hidden_transaction, uuid(ROBOT_ID))
            .await
            .unwrap()
            .is_none()
    );
    hidden_transaction.commit().await.unwrap();

    let count_boundary_transaction = writer.transaction().await.unwrap();
    install_scope(&count_boundary_transaction, "fixture").await;
    for index in 0..253 {
        let retained = manifest(format!("retained-{index:03}").as_str(), 4);
        count_boundary_transaction
            .execute(
                "INSERT INTO engram.robot_manifest_versions (
                    tenant_id, site_id, robot_id, manifest_version, manifest_wire,
                    manifest_storage_sha256, declared_content_hash, issued_at,
                    registered_by_actor_id, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, ARRAY['fixture'])",
                &[
                    &uuid(TENANT_ID),
                    &uuid(SITE_ID),
                    &uuid(ROBOT_ID),
                    &retained.identity().manifest_version(),
                    &retained.storage_bytes(),
                    &retained.identity().storage_digest().as_slice(),
                    &retained.identity().declared_content_hash().as_slice(),
                    &DateTime::<Utc>::from_timestamp(1_700_000_004, 0).unwrap(),
                    &uuid(ACTOR_ID),
                ],
            )
            .await
            .unwrap();
    }
    count_boundary_transaction.commit().await.unwrap();

    let exact_count_transaction = client.transaction().await.unwrap();
    install_scope(&exact_count_transaction, "fixture").await;
    assert_eq!(
        list_manifest_history_in_scoped_transaction(&exact_count_transaction, uuid(ROBOT_ID))
            .await
            .unwrap()
            .expect("256 retained versions remain readable")
            .versions
            .len(),
        256
    );
    exact_count_transaction.commit().await.unwrap();

    let count_overflow_transaction = writer.transaction().await.unwrap();
    install_scope(&count_overflow_transaction, "fixture").await;
    let overflow = manifest("retained-253", 4);
    count_overflow_transaction
        .execute(
            "INSERT INTO engram.robot_manifest_versions (
                tenant_id, site_id, robot_id, manifest_version, manifest_wire,
                manifest_storage_sha256, declared_content_hash, issued_at,
                registered_by_actor_id, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, ARRAY['fixture'])",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(ROBOT_ID),
                &overflow.identity().manifest_version(),
                &overflow.storage_bytes(),
                &overflow.identity().storage_digest().as_slice(),
                &overflow.identity().declared_content_hash().as_slice(),
                &DateTime::<Utc>::from_timestamp(1_700_000_004, 0).unwrap(),
                &uuid(ACTOR_ID),
            ],
        )
        .await
        .unwrap();
    count_overflow_transaction.commit().await.unwrap();

    let rejected_count_transaction = client.transaction().await.unwrap();
    install_scope(&rejected_count_transaction, "fixture").await;
    assert_eq!(
        list_manifest_history_in_scoped_transaction(&rejected_count_transaction, uuid(ROBOT_ID))
            .await
            .err(),
        Some(RobotRegistryError::ResourceLimit)
    );
    rejected_count_transaction.commit().await.unwrap();

    let byte_limit_robot_id = uuid("01989abc-0000-7000-8000-000000000006");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    let (admin, admin_connection) = tokio_postgres::connect(&admin_url, NoTls).await.unwrap();
    tokio::spawn(async move {
        let _ = admin_connection.await;
    });
    admin
        .execute(
            "INSERT INTO engram.actors (
                actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
             ) VALUES ($1, $2, $3, 'ROBOT', 'Byte-limit fixture robot', ARRAY['fixture'])",
            &[&byte_limit_robot_id, &uuid(TENANT_ID), &uuid(SITE_ID)],
        )
        .await
        .unwrap();

    let maximum_manifest_wire = vec![0_u8; 4 * 1024 * 1024];
    let storage_digest = [1_u8; 32];
    let declared_content_hash = [2_u8; 32];
    let exact_byte_transaction = writer.transaction().await.unwrap();
    install_scope(&exact_byte_transaction, "fixture").await;
    for index in 1..=4 {
        exact_byte_transaction
            .execute(
                "INSERT INTO engram.robot_manifest_versions (
                    tenant_id, site_id, robot_id, manifest_version, manifest_wire,
                    manifest_storage_sha256, declared_content_hash, issued_at,
                    registered_by_actor_id, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, ARRAY['fixture'])",
                &[
                    &uuid(TENANT_ID),
                    &uuid(SITE_ID),
                    &byte_limit_robot_id,
                    &format!("byte-limit-{index}"),
                    &maximum_manifest_wire,
                    &storage_digest.as_slice(),
                    &declared_content_hash.as_slice(),
                    &DateTime::<Utc>::from_timestamp(1_700_000_004, 0).unwrap(),
                    &uuid(ACTOR_ID),
                ],
            )
            .await
            .unwrap();
    }
    exact_byte_transaction.commit().await.unwrap();

    let exact_byte_read = client.transaction().await.unwrap();
    install_scope(&exact_byte_read, "fixture").await;
    assert_eq!(
        list_manifest_history_in_scoped_transaction(&exact_byte_read, byte_limit_robot_id)
            .await
            .err(),
        Some(RobotRegistryError::InvalidStoredState)
    );
    exact_byte_read.commit().await.unwrap();

    let byte_overflow_transaction = writer.transaction().await.unwrap();
    install_scope(&byte_overflow_transaction, "fixture").await;
    byte_overflow_transaction
        .execute(
            "INSERT INTO engram.robot_manifest_versions (
                tenant_id, site_id, robot_id, manifest_version, manifest_wire,
                manifest_storage_sha256, declared_content_hash, issued_at,
                registered_by_actor_id, purpose_scope
             ) VALUES ($1, $2, $3, 'byte-limit-5', $4, $5, $6, $7, $8,
                       ARRAY['fixture'])",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &byte_limit_robot_id,
                &maximum_manifest_wire,
                &storage_digest.as_slice(),
                &declared_content_hash.as_slice(),
                &DateTime::<Utc>::from_timestamp(1_700_000_004, 0).unwrap(),
                &uuid(ACTOR_ID),
            ],
        )
        .await
        .unwrap();
    byte_overflow_transaction.commit().await.unwrap();

    let rejected_byte_transaction = client.transaction().await.unwrap();
    install_scope(&rejected_byte_transaction, "fixture").await;
    assert_eq!(
        list_manifest_history_in_scoped_transaction(
            &rejected_byte_transaction,
            byte_limit_robot_id,
        )
        .await
        .err(),
        Some(RobotRegistryError::ResourceLimit)
    );
    rejected_byte_transaction.commit().await.unwrap();
}
