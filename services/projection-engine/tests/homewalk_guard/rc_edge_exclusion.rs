//! Exclusion prerequisites for a proposed RC owner, not the existing SERIALIZABLE projector.

use super::*;
use engram_core::claim_edge::{
    EventEvidenceReferenceKey, EvidenceRelationKind, NewClaimEvidenceRelation,
};
use engram_hub::claims::{LineageAppendStatus, PageLimit};
use tokio::sync::oneshot;
use tokio_postgres::{IsolationLevel, Transaction};

const WRITER_NAME: &str = "engram-rc-edge-exclusion-writer";

#[path = "rc_edge_exclusion/evidence.rs"]
mod evidence;

#[path = "rc_edge_exclusion/scope_latch.rs"]
mod scope_latch;

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn existing_reader_locks_do_not_exclude_canonical_contradiction() {
    check_relation(ClaimRelationKind::Contradicts, false).await;
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn existing_family_latch_excludes_canonical_support_until_reader_releases() {
    check_relation(ClaimRelationKind::Supports, true).await;
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn existing_reader_locks_do_not_exclude_exact_event_derivation() {
    let mut fixture = Fixture::new().await;
    let claim = fixture.append(false, 40, 15).await;
    evidence::admit_and_open().await;
    let candidate = NewClaimEvidenceRelation::new(
        EdgeId::from_bytes(id(50).into_bytes()).unwrap(),
        claim.claim_id(),
        EventEvidenceReferenceKey::new(EventId::from_bytes(id(32).into_bytes()).unwrap(), 0)
            .unwrap(),
        EvidenceRelationKind::DerivedFrom,
        EdgeProvenance::new(claim.provenance().clone(), None),
        EdgeScope::new(
            scope().tenant_id(),
            scope().site_id(),
            ScopeValue::new("fixture").unwrap(),
        ),
        StructuredValue::empty(),
    );
    check_candidate(
        &mut fixture,
        claim.claim_id(),
        Candidate::Evidence(candidate),
        false,
    )
    .await;
}

async fn check_relation(kind: ClaimRelationKind, expect_wait: bool) {
    let mut fixture = Fixture::new().await;
    let first = fixture.append(false, 40, 15).await;
    let second = fixture.append(true, 41, 17).await;
    let candidate = NewClaimRelation::new(
        EdgeId::from_bytes(id(50).into_bytes()).unwrap(),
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
    .unwrap();
    check_candidate(
        &mut fixture,
        first.claim_id(),
        Candidate::Claim(candidate),
        expect_wait,
    )
    .await;
}

enum Candidate {
    Claim(NewClaimRelation),
    Evidence(NewClaimEvidenceRelation),
}

async fn check_candidate(
    fixture: &mut Fixture,
    claim: ClaimId,
    candidate: Candidate,
    expect_wait: bool,
) {
    let mut reader = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = reader
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    let reader_pid = hold_existing_locks(&tx).await;
    let (ready_sender, ready_receiver) = oneshot::channel();
    let mut writer = tokio::spawn(async move {
        let url = format!(
            "{}?application_name={WRITER_NAME}",
            std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap()
        );
        let mut store = ClaimStore::open_local_candidate(&url, context())
            .await
            .unwrap();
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
    println!("canonical Edge: writer_blocked={blocked}, reader_still_holds_four_family_locks=true");
    assert_eq!(
        blocked, expect_wait,
        "existing lock exclusion must match this relation's observed prerequisite"
    );
    assert_eq!(edge_count(&tx).await, i64::from(!blocked));
    tx.rollback().await.unwrap();
    if blocked {
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(10), writer)
                .await
                .unwrap()
                .unwrap(),
            LineageAppendStatus::Accepted
        );
    }
    let page = fixture
        .claims
        .list_canonical_v1_lineage(claim, None, PageLimit::new(16).unwrap())
        .await
        .unwrap();
    assert_eq!(page.entries().len(), 1);
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
}

async fn hold_existing_locks(tx: &Transaction<'_>) -> i32 {
    scope_claim_transaction(tx, &context()).await.unwrap();
    tx.query_one("SELECT entity_id FROM engram.entities WHERE tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id() AND entity_id=$1 AND status <> 'MERGED' FOR UPDATE NOWAIT", &[&id(15)]).await.unwrap();
    for family in ["REPLACEMENT", "DEPENDENCY", "SUPPORT", "SCOPE"] {
        tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended(engram.current_tenant_id()::text || chr(31) || engram.current_site_id()::text || chr(31) || engram.current_purpose() || chr(31) || $1, 0))", &[&family]).await.unwrap();
    }
    let row = tx.query_one("SELECT pg_backend_pid(), (SELECT count(*) FROM pg_locks WHERE pid=pg_backend_pid() AND locktype='advisory' AND granted), current_setting('transaction_isolation'), current_user::text", &[]).await.unwrap();
    assert_eq!(row.get::<_, i64>(1), 4);
    assert_eq!(row.get::<_, String>(2), "read committed");
    assert_eq!(row.get::<_, String>(3), "engram_app");
    assert_eq!(edge_count(tx).await, 0);
    row.get(0)
}

async fn edge_count(tx: &Transaction<'_>) -> i64 {
    tx.query_one("SELECT count(*) FROM engram.claim_edges", &[])
        .await
        .unwrap()
        .get(0)
}

async fn observe_advisory_wait(admin: &Client, reader_pid: i32) {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let blocked: bool = admin.query_one("SELECT EXISTS (SELECT 1 FROM pg_stat_activity a JOIN pg_locks waiting ON waiting.pid=a.pid AND waiting.locktype='advisory' AND NOT waiting.granted JOIN pg_locks held ON held.pid=$1 AND held.locktype='advisory' AND held.granted AND held.classid=waiting.classid AND held.objid=waiting.objid AND held.objsubid=waiting.objsubid WHERE a.application_name=$2 AND $1=ANY(pg_blocking_pids(a.pid)))", &[&reader_pid, &WRITER_NAME]).await.unwrap().get(0);
            if blocked { return; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.expect("writer must either commit or be observed waiting on the reader's actual advisory lock");
}
