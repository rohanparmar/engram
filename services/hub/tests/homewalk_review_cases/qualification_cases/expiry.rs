use super::*;
use engram_hub::evidence::{
    EvidenceAccessContext, LocalMcapSource, ReadCapability, SiteMcapCatalog,
};

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn expiry_during_real_normalization_rolls_back_all_new_segments() {
    let (database, admin, actors, mut store, grants) = owner_fixture().await;
    let (request, payloads, _, _) = prepared_inputs("inside");
    let id = admit_sources(&mut store, &actors, &grants, &request, &payloads).await;
    let (original, path) = catalog(&database, id).await;
    let entered = std::sync::Arc::new(tokio::sync::Notify::new());
    let release = std::sync::Arc::new(tokio::sync::Notify::new());
    let access = EvidenceAccessContext::new(
        *uuid("01989abc-0000-7000-8000-000000000002").as_bytes(),
        *uuid("01989abc-0000-7000-8000-000000000003").as_bytes(),
        *uuid("01989abc-0000-7000-8000-000000000004").as_bytes(),
        "fixture",
    )
    .unwrap();
    let paused = SiteMcapCatalog::with_source(
        &database,
        access.clone(),
        PausedMcapSource {
            inner: LocalMcapSource::new("synthetic-qualification", &path, index_limits()).unwrap(),
            entered: entered.clone(),
            release: release.clone(),
        },
        ReadCapability::CatalogLocator,
        SingleEvidencePolicy {
            context: access,
            evidence: engram_evidence::EvidenceId::new(*id.as_bytes()),
            locator: engram_evidence::StableLocator::Local(
                engram_evidence::LocalLocator::new("synthetic-qualification", "source.mcap")
                    .unwrap(),
            ),
        },
    )
    .unwrap();
    store = store
        .with_mcap_catalog(std::sync::Arc::new(paused))
        .unwrap();
    let expiring = store
        .issue(
            actors[2],
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_secs(1),
        )
        .await
        .unwrap();
    let grant_id = expiring.grant_id();
    let wire = request.encode_to_vec();
    let operation = tokio::spawn(async move {
        let result = store
            .qualify_reviews(
                expiring.secret(),
                &wire,
                &review_profile(),
                engram_core::claim::ExactTimestamp::new(1_700_000_000, 101).unwrap(),
            )
            .await;
        (store, result)
    });
    tokio::time::timeout(Duration::from_secs(5), entered.notified())
        .await
        .expect("actual catalog read reached");
    tokio::time::timeout(Duration::from_secs(5),async {
        loop {
            let expired: bool = admin.query_one("SELECT clock_timestamp() >= expires_at FROM engram.homewalk_capability_grants WHERE grant_id=$1",&[&grant_id]).await.unwrap().get(0);
            if expired {break;}
            tokio::task::yield_now().await;
        }
    }).await.expect("database clock confirms current grant expiry");
    release.notify_one();
    let (store, result) = operation.await.unwrap();
    assert_eq!(result.err(), Some(HomewalkAdmissionError::AccessDenied));
    for table in [
        "evidence_segments",
        "event_evidence_segments",
        "homewalk_identity_evidence",
    ] {
        let count: i64 = admin
            .query_one(&format!("SELECT count(*) FROM engram.{table}"), &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 0, "expired caller must not commit {table}");
    }
    let mut store = store.with_mcap_catalog(original).unwrap();
    let report = store
        .qualify_reviews(
            grants[2].secret(),
            &request.encode_to_vec(),
            &review_profile(),
            engram_core::claim::ExactTimestamp::new(1_700_000_000, 101).unwrap(),
        )
        .await
        .unwrap();
    assert!(
        report.normalized_evidence().is_some(),
        "live independent controller proves valid source setup"
    );
    std::fs::remove_dir_all(path).unwrap();
}
