//! Direct application SQL cannot bypass the insertion latch or existing guards.

use super::*;
use tokio_postgres::error::SqlState;

const INSERT: &str =
    "INSERT INTO engram.claim_edges SELECT (jsonb_populate_record(NULL::engram.claim_edges,$1)).*";

#[path = "sql/compatibility.rs"]
mod compatibility;

async fn row(fixture: &mut Fixture, kind: ClaimRelationKind) -> serde_json::Value {
    let first = fixture.append(false, 40, 15).await;
    let second = fixture.append(true, 41, 17).await;
    fixture
        .claims
        .append_claim_relation(&relation(&first, &second, 50, kind))
        .await
        .unwrap();
    let mut value: serde_json::Value = fixture
        .admin
        .query_one(
            "SELECT to_jsonb(edge) FROM engram.claim_edges edge WHERE edge_id=$1",
            &[&id(50)],
        )
        .await
        .unwrap()
        .get(0);
    let candidate = relation(&first, &second, 51, kind);
    value["edge_id"] = id(51).to_string().into();
    value["canonical_v1_bytes"] = bytea(&candidate.canonical_v1_bytes()).into();
    let digest = bytea(candidate.append_fingerprint().as_bytes());
    value["canonical_v1_sha256"] = digest.clone().into();
    value["append_request_sha256"] = digest.into();
    value
}

fn bytea(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::from("\\x");
    for byte in bytes {
        write!(text, "{byte:02x}").unwrap();
    }
    text
}

async fn named_client() -> Client {
    let url = format!(
        "{}?application_name={WRITER_NAME}",
        std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap()
    );
    let (client, connection) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
        .await
        .unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn scope_latch_direct_sql_savepoint_and_session_unlock_cannot_bypass() {
    let mut fixture = Fixture::new().await;
    let value = row(&mut fixture, ClaimRelationKind::Contradicts).await;
    let mut reader = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = reader.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    tx.batch_execute("SAVEPOINT protected").await.unwrap();
    let pid = hold_scope_latch(&tx).await;
    let unlocked: bool = tx.query_one("SELECT pg_advisory_unlock(hashtextextended($1 || chr(31) || engram.current_tenant_id()::text || chr(31) || engram.current_site_id()::text || chr(31) || engram.current_purpose(),0))",&[&DOMAIN]).await.unwrap().get(0);
    assert!(!unlocked, "session unlock must not drop a transaction lock");
    tx.batch_execute("SELECT pg_advisory_unlock_all()")
        .await
        .unwrap();
    let writer = tokio::spawn(async move {
        let mut client = named_client().await;
        let tx = client.transaction().await.unwrap();
        scope_claim_transaction(&tx, &context()).await.unwrap();
        assert_eq!(tx.execute(INSERT, &[&value]).await.unwrap(), 1);
        tx.commit().await.unwrap();
    });
    observe_advisory_wait(&fixture.admin, pid).await;
    assert_eq!(edge_count(&tx).await, 1);
    // Only rollback of the owning subtransaction releases this xact lock.
    tx.batch_execute("ROLLBACK TO SAVEPOINT protected")
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), writer)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(edge_count(&tx).await, 2);
    tx.commit().await.unwrap();
    assert_eq!(
        fixture
            .claims
            .list_canonical_v1_lineage(
                ClaimId::from_bytes(id(40).into_bytes()).unwrap(),
                None,
                PageLimit::new(16).unwrap()
            )
            .await
            .unwrap()
            .entries()
            .len(),
        2
    );
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn scope_latch_preserves_noncycle_isolation_and_exact_retry() {
    let mut fixture = Fixture::new().await;
    let value = row(&mut fixture, ClaimRelationKind::Contradicts).await;
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    for isolation in [IsolationLevel::RepeatableRead, IsolationLevel::Serializable] {
        let tx = client
            .build_transaction()
            .isolation_level(isolation)
            .start()
            .await
            .unwrap();
        scope_claim_transaction(&tx, &context()).await.unwrap();
        assert_eq!(tx.execute(INSERT, &[&value]).await.unwrap(), 1);
        tx.rollback().await.unwrap();
    }
    let first = fixture
        .claims
        .get_canonical_claim(ClaimId::from_bytes(id(40).into_bytes()).unwrap())
        .await
        .unwrap()
        .unwrap();
    let second = fixture
        .claims
        .get_canonical_claim(ClaimId::from_bytes(id(41).into_bytes()).unwrap())
        .await
        .unwrap()
        .unwrap();
    let candidate = relation(&first, &second, 50, ClaimRelationKind::Contradicts);
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    hold_scope_latch(&tx).await;
    let receipt = tokio::time::timeout(
        Duration::from_secs(10),
        fixture.claims.append_claim_relation(&candidate),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(receipt.status(), LineageAppendStatus::Duplicate);
    assert_eq!(
        receipt.relation().canonical_v1_bytes(),
        candidate.canonical_v1_bytes()
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn scope_latch_privilege_and_catalog_boundaries() {
    let mut fixture = Fixture::new().await;
    row(&mut fixture, ClaimRelationKind::Contradicts).await;
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    for command in [
        "ALTER TABLE engram.claim_edges DISABLE TRIGGER guard_claim_edge_00_scope_latch",
        "SET session_replication_role = replica",
        "SELECT engram.lock_claim_edge_insertion_scope()",
    ] {
        let tx = client.transaction().await.unwrap();
        scope_claim_transaction(&tx, &context()).await.unwrap();
        assert_eq!(
            tx.batch_execute(command).await.unwrap_err().code(),
            Some(&SqlState::INSUFFICIENT_PRIVILEGE)
        );
        tx.rollback().await.unwrap();
    }
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    let error = tx
        .batch_execute("COPY engram.claim_edges FROM STDIN")
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some(&SqlState::FEATURE_NOT_SUPPORTED));
    tx.rollback().await.unwrap();
    let row = fixture.admin.query_one("SELECT p.prosecdef,p.proconfig,p.proowner::regrole::text,has_function_privilege('engram_app',p.oid,'EXECUTE'),has_function_privilege('engram_readonly',p.oid,'EXECUTE') FROM pg_proc p WHERE p.oid='engram.lock_claim_edge_insertion_scope()'::regprocedure",&[]).await.unwrap();
    assert!(!row.get::<_, bool>(0));
    assert_eq!(row.get::<_, Vec<String>>(1), ["search_path=pg_catalog"]);
    assert_eq!(row.get::<_, String>(2), "engram_owner");
    assert!(!row.get::<_, bool>(3));
    assert!(!row.get::<_, bool>(4));
    let names: Vec<String> = fixture.admin.query("SELECT tgname FROM pg_trigger WHERE tgrelid='engram.claim_edges'::regclass AND NOT tgisinternal AND (tgtype::int & 2)=2 AND (tgtype::int & 4)=4 ORDER BY tgname",&[]).await.unwrap().iter().map(|r|r.get(0)).collect();
    assert_eq!(names.first().unwrap(), "guard_claim_edge_00_scope_latch");
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
}
