//! Independent IMPORT/REVIEW denial, post-wait expiry, and atomic failure recovery.
use super::*;
use std::time::Duration;

async fn issue(f: &PersonalFixture, ttl_ms: u64, review: bool) -> (String, Value) {
    let path = f.directory.0.join(format!("{}.private", Uuid::now_v7()));
    let (actor, role, kind) = if review {
        ("human", "HUMAN", "REVIEW")
    } else {
        ("bridge", "BRIDGE", "IMPORT")
    };
    let receipt = super::super::invoke(
        &f.directory.0,
        "issue-capability",
        &json!({
            "contract_version":"engram.local-homewalk-capability-issue/v1",
            "source_configuration":f.source_configuration,
            "actor_id":f.all["source_actors"][actor],"source_role":role,
            "capability_kind":kind,"ttl_ms":ttl_ms,"capability_file":path
        }),
    )
    .await;
    assert_eq!(receipt["status"], "CAPABILITY_ISSUED");
    (std::fs::read_to_string(path).unwrap(), receipt)
}

async fn counts(admin: &tokio_postgres::Client) -> (i64, i64, i64) {
    let row = admin
        .query_one(
            "SELECT (SELECT count(*) FROM engram.claims),
        (SELECT count(*) FROM engram.claim_edges),
        (SELECT count(*) FROM engram.memory_correction_audit)",
            &[],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1), row.get(2))
}

async fn unchanged(
    f: &PersonalFixture,
    process: &Process,
    object: &str,
    admin: &tokio_postgres::Client,
    original: &Value,
    before: (i64, i64, i64),
) {
    assert_eq!(counts(admin).await, before, "no orphan canonical effects");
    let read = query(f, process, object, true).await;
    assert_eq!(read.0, StatusCode::OK);
    assert_eq!(
        &serde_json::from_slice::<Value>(&read.1).unwrap()["items"],
        original
    );
}

async fn revoke_before_waiting_use(
    f: &PersonalFixture,
    process: &Process,
    path: &str,
    intent: &HomewalkHumanImageCorrection,
    review: bool,
) {
    let (secret, grant) = issue(f, 600_000, review).await;
    let (path, secret) = if review {
        (
            signed_correction_with_review(f, process, intent, &secret).await,
            f.capabilities["import"].clone(),
        )
    } else {
        (path.to_owned(), secret)
    };
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut blocker = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let tx = blocker.transaction().await.unwrap();
    let blocker_pid: i32 = tx
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let digest: Vec<u8> = tx
        .query_one(
            "SELECT token_sha256 FROM engram.homewalk_capability_grants WHERE grant_id=$1",
            &[&Uuid::parse_str(grant["grant_id"].as_str().unwrap()).unwrap()],
        )
        .await
        .unwrap()
        .get(0);
    let key = i64::from_be_bytes(digest[..8].try_into().unwrap());
    tx.query_one("SELECT pg_advisory_xact_lock($1::bigint)", &[&key])
        .await
        .unwrap();
    let root = f.directory.0.clone();
    let request = json!({"contract_version":"engram.local-homewalk-capability-revoke/v1",
        "source_configuration":f.source_configuration,"grant_id":grant["grant_id"]});
    let revoke =
        tokio::spawn(
            async move { super::super::invoke(&root, "revoke-capability", &request).await },
        );
    let revoker = compatibility::blocked_by(&admin, blocker_pid, true).await;
    let address = process.address;
    let request_path = path.clone();
    let capability = secret.clone();
    let consume = tokio::spawn(async move {
        post(address, &request_path, VERSION, &capability, vec![], None).await
    });
    let reader = compatibility::blocked_by(&admin, revoker, true).await;
    assert!(!revoke.is_finished() && !consume.is_finished());
    tx.rollback().await.unwrap();
    let (revocation_receipt, consumed) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(revoke, consume)
    })
    .await
    .unwrap();
    assert_eq!(revocation_receipt.unwrap()["status"], "CAPABILITY_REVOKED");
    assert_eq!(consumed.unwrap().0, StatusCode::FORBIDDEN);
    assert_eq!(
        post(process.address, &path, VERSION, &secret, vec![], None)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    println!(
        "image_correction_revocation_order={}",
        json!({"revoker_pid":revoker,
        "waiting_consumer_pid":reader,"consumer_status":403,"review_grant":review})
    );
}

async fn expire_during_entity_wait(
    f: &PersonalFixture,
    process: &Process,
    object: &str,
    path: &str,
    intent: &HomewalkHumanImageCorrection,
    review: bool,
) {
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut blocker = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let tx = blocker.transaction().await.unwrap();
    let blocker_pid: i32 = tx
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    tx.query_one(
        "SELECT entity_id FROM engram.entities WHERE entity_id=$1 FOR UPDATE",
        &[&Uuid::parse_str(object).unwrap()],
    )
    .await
    .unwrap();
    let (secret, grant) = issue(f, 4500, review).await;
    let (path, secret) = if review {
        (
            signed_correction_with_review(f, process, intent, &secret).await,
            f.capabilities["import"].clone(),
        )
    } else {
        (path.to_owned(), secret)
    };
    let expires = chrono::DateTime::parse_from_rfc3339(grant["expires_at"].as_str().unwrap())
        .unwrap()
        .with_timezone(&chrono::Utc);
    let address = process.address;
    let request_path = path.clone();
    let consume =
        tokio::spawn(
            async move { post(address, &request_path, VERSION, &secret, vec![], None).await },
        );
    let reader = compatibility::blocked_by(&admin, blocker_pid, false).await;
    assert!(!consume.is_finished());
    assert!(
        admin
            .query_one("SELECT clock_timestamp()<$1", &[&expires])
            .await
            .unwrap()
            .get::<_, bool>(0),
        "grant was valid when the request blocked"
    );
    tokio::time::timeout(Duration::from_secs(5), async {
        while !admin
            .query_one("SELECT clock_timestamp()>=$1", &[&expires])
            .await
            .unwrap()
            .get::<_, bool>(0)
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert!(
        !consume.is_finished(),
        "expiry must precede releasing the observed lock"
    );
    tx.rollback().await.unwrap();
    let denied = tokio::time::timeout(Duration::from_secs(10), consume)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(denied.0, StatusCode::FORBIDDEN);
    println!(
        "image_correction_expiry_after_lock={}",
        json!({"consumer_pid":reader,
        "grant_expires_at":expires.to_rfc3339(),"consumer_status":403,"review_grant":review})
    );
}

pub(super) async fn refusals(
    f: &PersonalFixture,
    process: &Process,
    object: &str,
    path: &str,
    intent: &HomewalkHumanImageCorrection,
) {
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let read = query(f, process, object, true).await;
    assert_eq!(read.0, StatusCode::OK);
    let original = serde_json::from_slice::<Value>(&read.1).unwrap()["items"].clone();
    let before = counts(&admin).await;
    for review in [false, true] {
        revoke_before_waiting_use(f, process, path, intent, review).await;
        unchanged(f, process, object, &admin, &original, before).await;
        expire_during_entity_wait(f, process, object, path, intent, review).await;
        unchanged(f, process, object, &admin, &original, before).await;
    }
    // The canonical Claim and Edges have already been appended when this fails.
    // Their transaction must roll back, and the same signed operation must recover.
    admin
        .batch_execute(
            "CREATE FUNCTION engram.correction_test_rollback() RETURNS trigger
        LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'injected image audit failure'; END $$;
        CREATE TRIGGER correction_test_rollback AFTER INSERT ON engram.memory_correction_audit
        FOR EACH ROW WHEN (NEW.audit_contract_version=2)
        EXECUTE FUNCTION engram.correction_test_rollback();",
        )
        .await
        .unwrap();
    assert_eq!(
        post(
            process.address,
            path,
            VERSION,
            &f.capabilities["import"],
            vec![],
            None
        )
        .await
        .0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    unchanged(f, process, object, &admin, &original, before).await;
    admin
        .batch_execute(
            "DROP TRIGGER correction_test_rollback ON engram.memory_correction_audit;
        DROP FUNCTION engram.correction_test_rollback();",
        )
        .await
        .unwrap();
    println!("image_correction_failed_append_rolled_back=true");
}
