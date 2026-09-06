//! Public qualification commits typed failures without a normalization prefix.

use super::*;
use engram_hub::evidence::{
    EvidenceAccessContext, LocalMcapSource, McapIndexSource, ReadCapability, SiteMcapCatalog,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn unavailable_later_selector_commits_unknown_without_fresh_prefix() {
    check_later_failure(false).await;
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn corrupt_later_selector_commits_contradict_without_fresh_prefix() {
    check_later_failure(true).await;
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn native_member_mismatch_rolls_back_fresh_normalization_before_commit() {
    let (database, admin, actors, mut store, grants) = owner_fixture().await;
    let (request, payloads, _, _) = prepared_inputs("inside");
    let evidence = admit_sources(&mut store, &actors, &grants, &request, &payloads).await;
    let (catalog, path) = catalog(&database, evidence).await;
    store = store.with_mcap_catalog(catalog).unwrap();
    assert_row_count(&admin, 0).await;
    let mut native = HomewalkSourceVerification::decode(
        payloads[&request.source_verification_event_id].as_slice(),
    )
    .unwrap();
    native.members[0].exact_sha256[0] ^= 1;
    let changed_id = probes::append(
        &mut store,
        actors[2],
        &grants[2],
        source_verification_schema_registration().event_type,
        native.encode_to_vec(),
        CapabilityKind::Import,
    )
    .await
    .unwrap();
    let mut changed = request.clone();
    let ids = &mut changed.import_request.as_mut().unwrap().source_event_ids;
    ids.retain(|id| id != &request.source_verification_event_id);
    ids.push(changed_id.clone());
    ids.sort();
    changed.source_verification_event_id = changed_id;
    let report = qualify(&mut store, &grants[2], &changed).await;
    assert_failed_report(&report, true);
    assert_row_count(&admin, 0).await;
    let report = qualify(&mut store, &grants[2], &request).await;
    assert!(report.normalized_evidence().is_some());
    assert_eq!(report.candidates()[0].dependency_roots().len(), 1);
    assert_row_count(&admin, 1).await;
    std::fs::remove_dir_all(path).unwrap();
}

async fn check_later_failure(corrupt: bool) {
    let (database, admin, actors, mut store, grants) = owner_fixture().await;
    let (request, payloads) = two_selector_inputs();
    let id =
        admit_sources_with_second_selector(&mut store, &actors, &grants, &request, &payloads, true)
            .await;
    let (original, path) = catalog(&database, id).await;
    install_write_observers(&admin).await;
    assert_row_count(&admin, 0).await;
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let paused = paused_catalog(&database, &path, id, entered.clone(), release.clone());
    store = store.with_mcap_catalog(Arc::new(paused)).unwrap();
    let wire = request.encode_to_vec();
    let operation = tokio::spawn(async move {
        let result = store
            .qualify_reviews(
                grants[2].secret(),
                &wire,
                &review_profile(),
                engram_core::claim::ExactTimestamp::new(1_700_000_000, 101).unwrap(),
            )
            .await;
        (store, grants, result)
    });
    tokio::time::timeout(Duration::from_secs(5), entered.notified())
        .await
        .expect("second source read reached after genuine first normalization");
    let writes: i64 = admin.query_one("SELECT count(DISTINCT objid) FROM pg_locks WHERE locktype='advisory' AND classid=85205 AND objid BETWEEN 1 AND 3 AND granted", &[]).await.unwrap().get(0);
    assert_eq!(writes, 3, "each first-selector AFTER INSERT observer ran");
    let source = path.join("source.mcap");
    let offline = path.join("offline.mcap");
    std::fs::rename(&source, &offline).unwrap();
    if corrupt {
        std::fs::write(&source, [MCAP, b"changed"].concat()).unwrap();
    }
    release.notify_one();
    let (store, grants, result) = operation.await.unwrap();
    if corrupt {
        std::fs::remove_file(&source).unwrap();
    }
    std::fs::rename(&offline, &source).unwrap(); // restore before result assertions
    let report = result.expect("typed source failure still commits the public owner call");
    assert_failed_report(&report, corrupt);
    assert_row_count(&admin, 0).await;
    let mut store = store.with_mcap_catalog(original).unwrap();
    let report = qualify(&mut store, &grants[2], &request).await;
    assert!(report.normalized_evidence().is_some());
    assert_eq!(report.candidates()[0].dependency_roots().len(), 2);
    assert_row_count(&admin, 2).await;
    std::fs::remove_dir_all(path).unwrap();
}

fn assert_failed_report(
    report: &engram_hub::homewalk::admission::ReviewQualification,
    corrupt: bool,
) {
    let (reason, verdict) = if corrupt {
        (
            Reason::SourceEvidenceCorrupt,
            engram_validators::homewalk_demo::Verdict::Contradict,
        )
    } else {
        (
            Reason::SourceEvidenceUnavailable,
            engram_validators::homewalk_demo::Verdict::Unknown,
        )
    };
    assert!(report.candidates()[0].reasons().contains(&reason));
    assert_eq!(report.candidates()[0].verdict(), verdict);
    assert!(report.normalized_evidence().is_none());
    assert!(report.candidates()[0].dependency_roots().is_empty());
}

async fn qualify(
    store: &mut HomewalkAdmissionStore<'_>,
    grant: &engram_hub::homewalk::admission::IssuedCapability,
    request: &HomewalkVerifiedImportRequest,
) -> engram_hub::homewalk::admission::ReviewQualification {
    store
        .qualify_reviews(
            grant.secret(),
            &request.encode_to_vec(),
            &review_profile(),
            engram_core::claim::ExactTimestamp::new(1_700_000_000, 101).unwrap(),
        )
        .await
        .unwrap()
}

async fn assert_row_count(admin: &tokio_postgres::Client, expected: i64) {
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
        assert_eq!(count, expected, "newly committed {table} rows");
    }
}

async fn install_write_observers(admin: &tokio_postgres::Client) {
    // Test-owned AFTER INSERT markers expose real pending writes through locks,
    // not dirty reads or fabricated verified evidence. All canonical triggers
    // and RLS remain enabled. The disposable harness owns this database.
    admin.batch_execute("CREATE FUNCTION engram.e05_observe_pending_write() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(85205, TG_ARGV[0]::integer); RETURN NEW; END $$").await.unwrap();
    for (table, marker) in [
        ("evidence_segments", 1),
        ("event_evidence_segments", 2),
        ("homewalk_identity_evidence", 3),
    ] {
        admin.batch_execute(&format!("CREATE TRIGGER e05_observe_pending_write AFTER INSERT ON engram.{table} FOR EACH ROW EXECUTE FUNCTION engram.e05_observe_pending_write('{marker}')")).await.unwrap();
    }
}

#[derive(Clone)]
struct PauseSecondRead {
    source: LocalMcapSource,
    reads: Arc<AtomicUsize>,
    entered: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
}

impl McapIndexSource for PauseSecondRead {
    async fn index(
        &self,
        locator: &engram_evidence::StableLocator,
        capability: &ReadCapability,
        expected: engram_hub::evidence::ExpectedMcapObject,
    ) -> Result<engram_mcap_adapter::RawMcapIndex, engram_hub::evidence::EvidenceCatalogError> {
        if self.reads.fetch_add(1, Ordering::SeqCst) == 1 {
            self.entered.notify_one();
            self.release.notified().await;
        }
        self.source.index(locator, capability, expected).await
    }
}

fn paused_catalog(
    database: &str,
    path: &std::path::Path,
    evidence: Uuid,
    entered: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
) -> SiteMcapCatalog<PauseSecondRead, SingleEvidencePolicy> {
    let access = EvidenceAccessContext::new(
        *uuid("01989abc-0000-7000-8000-000000000002").as_bytes(),
        *uuid("01989abc-0000-7000-8000-000000000003").as_bytes(),
        *uuid("01989abc-0000-7000-8000-000000000004").as_bytes(),
        "fixture",
    )
    .unwrap();
    SiteMcapCatalog::with_source(
        database,
        access.clone(),
        PauseSecondRead {
            source: LocalMcapSource::new("synthetic-qualification", path, index_limits()).unwrap(),
            reads: Arc::new(AtomicUsize::new(0)),
            entered,
            release,
        },
        ReadCapability::CatalogLocator,
        SingleEvidencePolicy {
            context: access,
            evidence: engram_evidence::EvidenceId::new(*evidence.as_bytes()),
            locator: engram_evidence::StableLocator::Local(
                engram_evidence::LocalLocator::new("synthetic-qualification", "source.mcap")
                    .unwrap(),
            ),
        },
    )
    .unwrap()
}

fn two_selector_inputs() -> (
    HomewalkVerifiedImportRequest,
    std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
) {
    let (mut request, mut payloads, _, _) = prepared_inputs("inside");
    let inner = request.import_request.as_mut().unwrap();
    let mut second = inner.source_evidence[0].clone();
    second.evidence_ref_ordinal = Some(1);
    inner.source_evidence.push(second.clone());
    let mut batch =
        HomewalkCandidateBatch::decode(payloads[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    batch.candidates[0]
        .source_evidence
        .clone_from(&inner.source_evidence);
    let candidate_hash = Sha256::digest(batch.candidates[0].encode_to_vec()).to_vec();
    let batch_hash = Sha256::digest(batch.encode_to_vec()).to_vec();
    inner
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    payloads.insert(
        request.candidate_batch_event_id.clone(),
        batch.encode_to_vec(),
    );
    let assessment_id = &request.candidate_assessment_event_ids[0];
    let mut assessment =
        HomewalkCandidateAssessment::decode(payloads[assessment_id].as_slice()).unwrap();
    assessment.candidate_batch_sha256.clone_from(&batch_hash);
    assessment.candidate_sha256.clone_from(&candidate_hash);
    payloads.insert(assessment_id.clone(), assessment.encode_to_vec());
    let review_id = &inner.review_receipt_event_ids[0];
    let mut review = HomewalkReviewReceipt::decode(payloads[review_id].as_slice()).unwrap();
    review.reviewed_candidate_batch_sha256 = batch_hash;
    review.candidate_sha256 = candidate_hash;
    review.source_evidence.clone_from(&inner.source_evidence);
    payloads.insert(review_id.clone(), review.encode_to_vec());
    let mut native = HomewalkSourceVerification::decode(
        payloads[&request.source_verification_event_id].as_slice(),
    )
    .unwrap();
    let mut member = native.members[0].clone();
    member.source = Some(second);
    native.members.push(member);
    payloads.insert(
        request.source_verification_event_id.clone(),
        native.encode_to_vec(),
    );
    (request, payloads)
}
