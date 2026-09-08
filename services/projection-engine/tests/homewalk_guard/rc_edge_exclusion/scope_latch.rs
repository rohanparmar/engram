//! Mandatory all-Edge latch tests through canonical writers and the SQL role seam.

use super::*;

const DOMAIN: &str = "engram.claim-edge-insertion-scope/v1";

#[path = "scope_latch/sql.rs"]
mod sql;

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn scope_latch_excludes_all_canonical_claim_and_evidence_kinds() {
    let mut fixture = Fixture::new().await;
    let first = fixture.append(false, 40, 15).await;
    let second = fixture.append(true, 41, 17).await;
    evidence::admit_and_open().await;
    for (index, kind) in [
        ClaimRelationKind::Supports,
        ClaimRelationKind::Contradicts,
        ClaimRelationKind::Supersedes,
        ClaimRelationKind::Corrects,
        ClaimRelationKind::DerivedFrom,
        ClaimRelationKind::DependsOn,
        ClaimRelationKind::SamePropositionAs,
        ClaimRelationKind::NarrowsScopeOf,
    ]
    .into_iter()
    .enumerate()
    {
        let number = u8::try_from(index).unwrap();
        let candidate = Candidate::Claim(relation(&first, &second, 50 + number, kind));
        check_scope_candidate(&mut fixture, candidate, i64::from(number)).await;
    }
    for (index, kind) in [
        EvidenceRelationKind::Supports,
        EvidenceRelationKind::Contradicts,
        EvidenceRelationKind::DerivedFrom,
        EvidenceRelationKind::DependsOn,
    ]
    .into_iter()
    .enumerate()
    {
        let number = u8::try_from(index).unwrap();
        let candidate = Candidate::Evidence(NewClaimEvidenceRelation::new(
            EdgeId::from_bytes(id(60 + number).into_bytes()).unwrap(),
            first.claim_id(),
            EventEvidenceReferenceKey::new(EventId::from_bytes(id(32).into_bytes()).unwrap(), 0)
                .unwrap(),
            kind,
            EdgeProvenance::new(first.provenance().clone(), None),
            EdgeScope::new(
                scope().tenant_id(),
                scope().site_id(),
                ScopeValue::new("fixture").unwrap(),
            ),
            StructuredValue::empty(),
        ));
        check_scope_candidate(&mut fixture, candidate, 8 + i64::from(number)).await;
    }
    assert_eq!(
        fixture
            .claims
            .list_canonical_v1_lineage(first.claim_id(), None, PageLimit::new(16).unwrap())
            .await
            .unwrap()
            .entries()
            .len(),
        12
    );
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn scope_latch_excludes_public_canonical_contradiction() {
    let mut fixture = Fixture::new().await;
    let first = fixture.append(false, 40, 15).await;
    let second = fixture.append(true, 41, 17).await;
    let edge = relation(&first, &second, 50, ClaimRelationKind::Contradicts);
    check_scope_candidate(&mut fixture, Candidate::Claim(edge), 0).await;
}

async fn check_scope_candidate(fixture: &mut Fixture, candidate: Candidate, existing: i64) {
    let mut reader = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = reader.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    let reader_pid = hold_scope_latch(&tx).await;
    let (ready_sender, ready_receiver) = oneshot::channel();
    let mut writer = tokio::spawn(async move {
        let mut store = writer_store().await;
        ready_sender.send(()).unwrap();
        match candidate {
            Candidate::Claim(edge) => store.append_claim_relation(&edge).await.unwrap().status(),
            Candidate::Evidence(edge) => store
                .append_claim_evidence_relation(&edge)
                .await
                .unwrap()
                .status(),
        }
    });
    ready_receiver.await.unwrap();
    let blocked = tokio::select! {
        status = &mut writer => {
            assert_eq!(status.unwrap(), LineageAppendStatus::Accepted);
            false
        }
        () = observe_advisory_wait(&fixture.admin, reader_pid) => true,
    };
    assert!(
        blocked,
        "all-Edge scope latch must exclude actual canonical insertion"
    );
    assert_eq!(edge_count(&tx).await, existing);
    let released_after: String = tx
        .query_one("SELECT clock_timestamp()::text", &[])
        .await
        .unwrap()
        .get(0);
    tx.rollback().await.unwrap();
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(10), writer)
            .await
            .unwrap()
            .unwrap(),
        LineageAppendStatus::Accepted
    );
    let row = fixture
        .admin
        .query_one(
            "SELECT count(*),max(recorded_at) >= $1::text::timestamptz FROM engram.claim_edges",
            &[&released_after],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, i64>(0), existing + 1);
    assert!(row.get::<_, bool>(1), "record time must follow lock wait");
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
}

fn relation(
    first: &Claim,
    second: &Claim,
    number: u8,
    kind: ClaimRelationKind,
) -> NewClaimRelation {
    NewClaimRelation::new(
        EdgeId::from_bytes(id(number).into_bytes()).unwrap(),
        first.claim_id(),
        second.claim_id(),
        kind,
        EdgeProvenance::new(first.provenance().clone(), None),
        EdgeScope::new(
            scope().tenant_id(),
            scope().site_id(),
            ScopeValue::new("fixture").unwrap(),
        ),
        StructuredValue::empty(),
    )
    .unwrap()
}

async fn writer_store() -> ClaimStore {
    let url = format!(
        "{}?application_name={WRITER_NAME}",
        std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap()
    );
    ClaimStore::open_local_candidate(&url, context())
        .await
        .unwrap()
}

async fn hold_scope_latch(tx: &Transaction<'_>) -> i32 {
    tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended($1 || chr(31) || engram.current_tenant_id()::text || chr(31) || engram.current_site_id()::text || chr(31) || engram.current_purpose(),0))", &[&DOMAIN]).await.unwrap();
    let row = tx.query_one("SELECT pg_backend_pid(), (SELECT count(*) FROM pg_locks WHERE pid=pg_backend_pid() AND locktype='advisory' AND granted)",&[]).await.unwrap();
    assert_eq!(row.get::<_, i64>(1), 1);
    row.get(0)
}
