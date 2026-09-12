//! Synthetic original native bytes and signed consent through real owners.
//! Missing canonical memory stays missing; no native Belief is fabricated.
use super::*;
use engram_core::proto::{HomewalkImportPhase, HomewalkImportReceipt};
use engram_hub::homewalk::admission::NativeImportOwner;
use prost::Message;

#[path = "measured.rs"]
mod measured;
#[path = "shared_session.rs"]
mod shared_session;

#[allow(
    dead_code,
    reason = "reuse the canonical native fixture without copying its unrelated scenario helpers"
)]
#[path = "../../../../hub/tests/homewalk/native_import_fixture.rs"]
mod fixture;
#[allow(
    dead_code,
    reason = "canonical shared fixture setup includes helpers for other consent scenarios"
)]
#[path = "../../../../hub/tests/homewalk/current_consent_setup.rs"]
mod setup;

// Inventory every canonical/import table, including empty ones. Read requests
// are the sole permitted operational audit write; consent changes are sampled
// separately, after the real withdrawal owner commits and before the denied read.
async fn canonical_and_import_rows(admin: &tokio_postgres::Client) -> Vec<(String, Vec<String>)> {
    let tables = admin.query(
        "SELECT tablename FROM pg_tables WHERE schemaname='engram' AND tablename<>'homewalk_consent_read_requests' ORDER BY tablename",
        &[],
    ).await.unwrap();
    let mut inventory = Vec::new();
    for row in tables {
        let table: String = row.get(0);
        assert!(table
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'));
        let rows = admin.query(
            &format!("SELECT encode(public.digest(row_to_json(t)::text,'sha256'),'hex') FROM engram.{table} t ORDER BY 1"),
            &[],
        ).await.unwrap();
        inventory.push((table, rows.into_iter().map(|row| row.get(0)).collect()));
    }
    inventory
}

#[allow(
    clippy::too_many_lines,
    reason = "preserve the ordered actual import, read, withdrawal, and no-write oracle"
)]
#[tokio::test]
#[ignore = "run through disposable PostgreSQL with the canonical consent roles"]
async fn inspector_world_native_candidate_requires_current_consent_for_missing_projection() {
    let all = fixture::fixture();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare(&all).await;
    let context = fixture::context(&all);
    let installed: serde_json::Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let tenant = fixture::id(&installed["tenant_id"]);
    let site = fixture::id(&installed["site_id"]);
    let operator = fixture::id(&installed["operator_actor_id"]);
    let purpose = installed["purpose"].as_str().unwrap();
    let mut native = NativeImportOwner::from_local_sources(
        &context,
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let exact = store
        .reconcile_native_import(
            grants[2].secret(),
            "inspector-native-read-tracer",
            &request.encode_to_vec(),
            &fixture::profile(),
            &mut native,
        )
        .await
        .unwrap();
    let receipt = HomewalkImportReceipt::decode(exact.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert!(receipt.claim_ids.is_empty());
    let import = Uuid::from_slice(&receipt.import_id).unwrap();
    let subject = fixture::id(&all["source_actors"]["model"]);
    let grant = store
        .issue(
            subject,
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    let secret = CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap();
    let url = std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap();
    let ownership = Arc::new(OwnershipStore::test_candidate(
        &url, tenant, site, operator, purpose,
    ));
    let scope = ClaimScope::new(
        SiteId::from_bytes(site.into_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(tenant.into_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new(purpose).unwrap(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap();
    let owner =
        InstalledWorldReadOwner::new(store, secret, subject, fixture::profile(), Some(native));
    let inspector = PostgresInspectorData::with_world_owner(ownership, scope, owner).unwrap();
    let request = || {
        InspectorWorldRequest::new(
            vec![InspectorWorldKey::new(
                EntityId::from_bytes(id(77).into_bytes()).unwrap(),
                StarterProfile::TraversableV1,
            )],
            ExactTimestamp::new(1_700_000_005, 1).unwrap(),
            InspectorWorldMode::Current,
            32,
            1_048_576,
            vec![import],
        )
        .unwrap()
    };
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let before_success = canonical_and_import_rows(&admin).await;
    let view = inspector.read_world(request()).await
        .expect("actual native candidate current-use check permits only the genuinely missing canonical result");
    assert_eq!(view.entries().len(), 1);
    assert!(view.entries()[0].revision().is_none());
    assert_eq!(
        view.observation_status(),
        WorldObservationStatus::OwnerUnavailable
    );
    assert_eq!(canonical_and_import_rows(&admin).await, before_success);
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    withdrawal
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let before_denied = canonical_and_import_rows(&admin).await;
    assert!(matches!(
        inspector.read_world(request()).await,
        Err(InspectorWorldError::AccessDenied)
    ));
    assert_eq!(canonical_and_import_rows(&admin).await, before_denied);
    drop(directory);
}

#[path = "identity.rs"]
mod identity;
#[allow(
    dead_code,
    reason = "reuse actual native mapping setup without copying unrelated acceptance helpers"
)]
#[path = "../../../../hub/tests/homewalk/native_mapping.rs"]
mod native_mapping;

#[path = "native_identity_startup.rs"]
mod native_identity_startup;
#[path = "native_teaching.rs"]
mod native_teaching;
