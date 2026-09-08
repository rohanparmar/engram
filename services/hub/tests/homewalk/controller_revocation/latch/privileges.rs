//! Mandatory trigger protection, immutable grants and compatibility controls.

use super::*;

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn revocation_latch_keeps_invoker_privileges_and_copy_denial() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let grant = prepared.grants[2].grant_id();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    for command in [
        "ALTER TABLE engram.homewalk_capability_revocations DISABLE TRIGGER guard_homewalk_capability_revocation_00_latch",
        "SET session_replication_role=replica",
        "SELECT engram.lock_homewalk_capability_revocation()",
        "SET LOCAL ROLE engram_owner",
        "SET LOCAL ROLE engram_consent_receiver",
        "UPDATE engram.homewalk_capability_grants SET token_sha256=decode(repeat('00',32),'hex')",
        "DELETE FROM engram.homewalk_capability_grants",
        "TRUNCATE engram.homewalk_capability_grants",
        "UPDATE engram.homewalk_capability_revocations SET recorded_at=clock_timestamp()",
        "DELETE FROM engram.homewalk_capability_revocations",
        "TRUNCATE engram.homewalk_capability_revocations",
    ] {
        let tx = client.transaction().await.unwrap();
        scope_claim_transaction(&tx, &context(&all)).await.unwrap();
        let error = tx.batch_execute(command).await.unwrap_err();
        assert_eq!(error.code(), Some(&SqlState::INSUFFICIENT_PRIVILEGE), "{command}");
        tx.rollback().await.unwrap();
    }
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context(&all)).await.unwrap();
    let error = tx
        .batch_execute("COPY engram.homewalk_capability_revocations FROM STDIN")
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some(&SqlState::FEATURE_NOT_SUPPORTED));
    tx.rollback().await.unwrap();
    let row = admin
        .query_one(
            "SELECT p.prosecdef,p.proconfig,p.proowner::regrole::text,
        has_function_privilege('engram_app',p.oid,'EXECUTE'),
        has_function_privilege('engram_readonly',p.oid,'EXECUTE'),
        NOT EXISTS (SELECT 1 FROM aclexplode(p.proacl) a WHERE a.grantee=0)
        FROM pg_proc p WHERE p.oid='engram.lock_homewalk_capability_revocation()'::regprocedure",
            &[],
        )
        .await
        .unwrap();
    assert!(!row.get::<_, bool>(0));
    assert_eq!(row.get::<_, Vec<String>>(1), ["search_path=pg_catalog"]);
    assert_eq!(row.get::<_, String>(2), "engram_owner");
    assert!(!row.get::<_, bool>(3) && !row.get::<_, bool>(4) && row.get::<_, bool>(5));
    let trigger = admin
        .query_one(
            "SELECT tgtype::int,tgenabled::text,tgisinternal FROM pg_trigger
        WHERE tgrelid='engram.homewalk_capability_revocations'::regclass
        AND tgname='guard_homewalk_capability_revocation_00_latch'",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(trigger.get::<_, i32>(0), 7); // ROW + BEFORE + INSERT
    assert_eq!(trigger.get::<_, String>(1), "O");
    assert!(!trigger.get::<_, bool>(2));
    assert_eq!(
        direct_revoke(&mut client, &all, grant, "fixture")
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn revocation_latch_keeps_existing_isolation_retry_and_db_record_time() {
    let all = fixture::fixture();
    let mut prepared = fixture::prepare(&all).await;
    let grant = prepared.grants[2].grant_id();
    let value = revocation(&all, grant);
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    for isolation in [IsolationLevel::RepeatableRead, IsolationLevel::Serializable] {
        let tx = client
            .build_transaction()
            .isolation_level(isolation)
            .start()
            .await
            .unwrap();
        scope_claim_transaction(&tx, &context(&all)).await.unwrap();
        let before: chrono::DateTime<chrono::Utc> = tx
            .query_one("SELECT clock_timestamp()", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(tx.execute(INSERT, &[&value]).await.unwrap(), 1);
        let first: chrono::DateTime<chrono::Utc> = tx
            .query_one(
                "SELECT recorded_at FROM engram.homewalk_capability_revocations WHERE grant_id=$1",
                &[&grant],
            )
            .await
            .unwrap()
            .get(0);
        assert!(
            first >= before,
            "caller timestamp cannot backdate a NEW revocation"
        );
        assert_eq!(tx.execute(INSERT, &[&value]).await.unwrap(), 0);
        let retry: chrono::DateTime<chrono::Utc> = tx
            .query_one(
                "SELECT recorded_at FROM engram.homewalk_capability_revocations WHERE grant_id=$1",
                &[&grant],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(
            retry, first,
            "exact retry cannot rewrite the original record time"
        );
        tx.rollback().await.unwrap();
    }
    prepared
        .store
        .authorize(prepared.grants[2].secret(), CapabilityKind::Import)
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn revocation_latch_savepoint_rollback_releases_but_session_unlock_cannot() {
    let all = fixture::fixture();
    let mut prepared = fixture::prepare(&all).await;
    let grant = prepared.grants[2].grant_id();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let mut revoker = fixture::reopen(&all).await;
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_claim_transaction(&tx, &context(&all)).await.unwrap();
    tx.batch_execute("SAVEPOINT protected").await.unwrap();
    assert_eq!(
        tx.execute(INSERT, &[&revocation(&all, grant)])
            .await
            .unwrap(),
        1
    );
    let holder = grant_lock_holder(&admin, grant).await;
    let digest: Vec<u8> = tx
        .query_one(
            "SELECT token_sha256 FROM engram.homewalk_capability_grants WHERE grant_id=$1",
            &[&grant],
        )
        .await
        .unwrap()
        .get(0);
    let key = i64::from_be_bytes(digest[..8].try_into().unwrap());
    assert!(!tx
        .query_one("SELECT pg_advisory_unlock($1::bigint)", &[&key])
        .await
        .unwrap()
        .get::<_, bool>(0));
    tx.batch_execute("SELECT pg_advisory_unlock_all()")
        .await
        .unwrap();
    let writer = tokio::spawn(async move {
        revoker.revoke(grant).await.unwrap();
    });
    observe_revocation_wait(&admin, grant, holder).await;
    assert!(!writer.is_finished());
    tx.batch_execute("ROLLBACK TO SAVEPOINT protected")
        .await
        .unwrap();
    tokio::time::timeout(WAIT, writer).await.unwrap().unwrap();
    assert_eq!(
        tx.query_one(
            "SELECT count(*) FROM engram.homewalk_capability_revocations WHERE grant_id=$1",
            &[&grant]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        1
    );
    tx.commit().await.unwrap();
    assert_eq!(
        prepared
            .store
            .authorize(prepared.grants[2].secret(), CapabilityKind::Import)
            .await
            .unwrap_err(),
        HomewalkAdmissionError::AccessDenied
    );
}
