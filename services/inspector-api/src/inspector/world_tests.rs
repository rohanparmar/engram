//! Actual current-read owner through the existing Inspector data interface.
//! An empty canonical projection is not a qualified native/Homewalk belief.
#[path = "world_tests/native.rs"]
mod native;
#[path = "world_tests/populated.rs"]
mod populated;

use super::world::{
    InspectorWorldError, InspectorWorldKey, InspectorWorldMode, InspectorWorldRequest,
    InstalledWorldReadOwner, WorldObservationStatus,
};
use super::{InspectorData, PostgresInspectorData};
use crate::ownership::OwnershipStore;
use engram_core::claim::{ClaimScope, ExactTimestamp, PrivacyClass, ScopeDimensions, ScopeId};
use engram_core::entity::{EntityId, ScopeValue, SiteId};
use engram_core::homewalk_admission::source_schema_registrations;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::homewalk::admission::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionStore, LocalHomewalkContext, SourceRole,
};
use engram_state::starter::StarterProfile;
use std::sync::Arc;
use std::time::Duration;
use tokio_postgres::NoTls;
use uuid::Uuid;

fn id(value: u64) -> Uuid {
    Uuid::from_u128(0x01989abc_0000_7000_8000_000000000000 | u128::from(value))
}

fn policy() -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(
        include_bytes!(
            "../../../../config/event-source-admission/draft-m1-002-source-profile.json"
        )
        .to_vec()
        .into_boxed_slice(),
    )
    .unwrap()
}

fn missing_request() -> InspectorWorldRequest {
    InspectorWorldRequest::new(
        vec![InspectorWorldKey::new(
            EntityId::from_bytes(*id(77).as_bytes()).unwrap(),
            StarterProfile::TraversableV1,
        )],
        ExactTimestamp::new(1_700_000_005, 1).unwrap(),
        InspectorWorldMode::Current,
        32,
        1_048_576,
        vec![],
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn inspector_world_missing_projection_still_requires_current_memory_owner() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let (admin, connection) = tokio_postgres::connect(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap(),
        NoTls,
    )
    .await
    .unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    // Actor identity is ordinary fixture setup. The real public grant owner
    // issues and revokes the capability; no grant or positive view is fabricated.
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'SERVICE',ARRAY['fixture'])", &[&id(2), &id(3), &id(80)]).await.unwrap();
    let context = LocalHomewalkContext::new(
        id(2),
        id(3),
        id(80),
        "fixture",
        "inspector-world-fixture",
        engram_core::proto::PrivacyClass::SiteInternal,
        &[],
    )
    .unwrap();
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &url,
        context.clone(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            id(80),
            SourceRole::Bridge,
            CapabilityKind::MemoryRead,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let secret = CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap();
    let profile = WorldMemoryProfile::decode_exact(
        include_bytes!("../../../../config/demo/world-memory-profile.json").to_vec(),
    )
    .unwrap();
    let ownership = Arc::new(OwnershipStore::test_candidate(
        &url,
        id(2),
        id(3),
        id(80),
        "fixture",
    ));
    let uninstalled = PostgresInspectorData::new(Arc::clone(&ownership));
    assert!(matches!(
        uninstalled.read_world(missing_request()).await,
        Err(InspectorWorldError::OwnerUnavailable)
    ));
    let server_scope = ClaimScope::new(
        SiteId::from_bytes(*id(3).as_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(*id(2).as_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new("fixture").unwrap(),
        None,
        vec![],
        PrivacyClass::SiteInternal,
    )
    .unwrap();
    let owner = InstalledWorldReadOwner::new(store, secret, id(80), profile, None);
    let inspector =
        PostgresInspectorData::with_world_owner(ownership, server_scope, owner).unwrap();
    let result = inspector.read_world(missing_request()).await.unwrap();
    assert_eq!(result.entries().len(), 1);
    assert!(result.entries()[0].revision().is_none());
    assert_eq!(
        result.observation_status(),
        WorldObservationStatus::OwnerUnavailable
    );
    let mut revoker = HomewalkAdmissionStore::open_local_candidate(
        &url,
        context,
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    revoker.revoke(grant.grant_id()).await.unwrap();
    assert!(matches!(
        inspector.read_world(missing_request()).await,
        Err(InspectorWorldError::AccessDenied)
    ));
    assert_eq!(
        admin
            .query_one("SELECT count(*) FROM engram.beliefs_current", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}
