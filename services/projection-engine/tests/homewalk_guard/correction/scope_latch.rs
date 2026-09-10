//! The existing correction owner may hold Entity locks before the new latch.

use super::*;
use tokio_postgres::error::SqlState;

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn scope_latch_real_correction_requires_reader_entity_nowait_restart() {
    let mut fixture = Fixture::new().await;
    fixture.append(false, 40, 15).await;
    let mut reader = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = reader.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    let pid: i32 = tx.query_one("SELECT pg_backend_pid(),pg_advisory_xact_lock(hashtextextended('engram.claim-edge-insertion-scope/v1' || chr(31) || engram.current_tenant_id()::text || chr(31) || engram.current_site_id()::text || chr(31) || engram.current_purpose(),0))",&[]).await.unwrap().get(0);
    let writer = tokio::spawn(async move {
        let wire = correction_wire();
        let candidate = CorrectionCandidate::decode(
            wire.clone(),
            ActorId::from_bytes(id(21).into_bytes()).unwrap(),
            CorrectionIds::new(
                ClaimId::from_bytes(id(41).into_bytes()).unwrap(),
                EdgeId::from_bytes(id(50).into_bytes()).unwrap(),
                None,
            )
            .unwrap(),
        )
        .unwrap();
        let registry = [correction_schema_registration()];
        let url = format!(
            "{}?application_name=engram-scope-correction-writer",
            std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap()
        );
        let mut store = CorrectionStore::open_local_candidate(
            &url,
            candidate.context().clone(),
            &registry,
            policy(),
        )
        .await
        .unwrap();
        let mut projector = ActualProjector {
            wire,
            observed: None,
        };
        let receipt = store
            .correct(candidate, &ScopedFixtureAuthority, &mut projector)
            .await
            .unwrap();
        assert_eq!(
            receipt.projection_status(),
            CorrectionProjectionStatus::Projected
        );
        assert_eq!(
            projector.observed,
            Some(Ok(CorrectionProjectionStatus::Projected))
        );
    });
    tokio::time::timeout(Duration::from_secs(10),async {
        loop {
            let waiting: bool = fixture.admin.query_one("SELECT EXISTS(SELECT 1 FROM pg_stat_activity a JOIN pg_locks w ON w.pid=a.pid AND w.locktype='advisory' AND NOT w.granted JOIN pg_locks h ON h.pid=$1 AND h.locktype='advisory' AND h.granted AND h.classid=w.classid AND h.objid=w.objid AND h.objsubid=w.objsubid WHERE a.application_name='engram-scope-correction-writer' AND $1=ANY(pg_blocking_pids(a.pid)))",&[&pid]).await.unwrap().get(0);
            if waiting { break; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.expect("actual correction must wait on the reader's live graph latch");
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
    // Waiting here instead would close a reader/correction lock-order cycle.
    let error = tx
        .query_one(
            "SELECT entity_id FROM engram.entities WHERE entity_id=$1 FOR UPDATE NOWAIT",
            &[&id(15)],
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some(&SqlState::LOCK_NOT_AVAILABLE));
    tx.rollback().await.unwrap();
    tokio::time::timeout(Duration::from_secs(10), writer)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(projection_counts(&fixture.admin).await, [1, 1, 1]);
}
