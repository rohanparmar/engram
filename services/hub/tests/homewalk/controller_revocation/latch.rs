//! Ordinary scoped SQL participates in the real controller's revocation latch.

use super::*;
use tokio_postgres::error::SqlState;

#[path = "latch/keys.rs"]
mod keys;
#[path = "latch/privileges.rs"]
mod privileges;

const INSERT: &str = "INSERT INTO engram.homewalk_capability_revocations
    SELECT (jsonb_populate_record(NULL::engram.homewalk_capability_revocations,$1)).*
    ON CONFLICT (grant_id) DO NOTHING";

fn context(all: &Value) -> ClaimStoreContext {
    let profile: Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    ClaimStoreContext::new(
        fixture::id(&profile["tenant_id"]),
        fixture::id(&profile["site_id"]),
        fixture::id(&profile["operator_actor_id"]),
        "fixture",
    )
    .unwrap()
}

fn revocation(all: &Value, grant: Uuid) -> Value {
    let scope = context(all);
    serde_json::json!({
        "grant_id": grant, "tenant_id": scope.tenant_id(), "site_id": scope.site_id(),
        "purpose": "fixture", "purpose_scope": ["fixture"],
        "revoked_by_actor_id": scope.actor_id(), "recorded_at": "2000-01-01T00:00:00Z"
    })
}

async fn assert_unavailable(client: &mut Client, scope: &ClaimStoreContext, value: &Value) {
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, scope).await.unwrap();
    let error = tokio::time::timeout(WAIT, tx.execute(INSERT, &[value]))
        .await
        .expect("invalid receiving scope must refuse before a held controller latch")
        .unwrap_err();
    assert_eq!(error.code(), Some(&SqlState::INSUFFICIENT_PRIVILEGE));
    assert_eq!(
        error.as_db_error().unwrap().message(),
        "Homewalk capability revocation unavailable"
    );
    tx.rollback().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn revocation_latch_denies_wrong_and_null_scope_before_wait() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let paused = start(&all, prepared).await;
    let holder = grant_lock_holder(&admin, paused.grant).await;
    let value = revocation(&all, paused.grant);
    for (field, wrong) in [
        ("tenant_id", serde_json::json!(Uuid::now_v7())),
        ("site_id", serde_json::json!(Uuid::now_v7())),
        ("revoked_by_actor_id", all["source_actors"]["human"].clone()),
        ("purpose", serde_json::json!("second-purpose")),
        (
            "purpose_scope",
            serde_json::json!(["fixture", "second-purpose"]),
        ),
        ("purpose_scope", serde_json::json!(["*"])),
        ("grant_id", serde_json::json!(Uuid::now_v7())),
        ("tenant_id", Value::Null),
        ("site_id", Value::Null),
        ("revoked_by_actor_id", Value::Null),
        ("purpose", Value::Null),
        ("purpose_scope", Value::Null),
        ("grant_id", Value::Null),
    ] {
        let mut wrong_value = value.clone();
        wrong_value[field] = wrong;
        assert_unavailable(&mut client, &context(&all), &wrong_value).await;
        assert_eq!(grant_lock_holder(&admin, paused.grant).await, holder);
    }
    // A real different Actor cannot claim to be the grant's original operator.
    let scope = context(&all);
    let other = ClaimStoreContext::new(
        scope.tenant_id(),
        scope.site_id(),
        fixture::id(&all["source_actors"]["human"]),
        "fixture",
    )
    .unwrap();
    let mut wrong = value.clone();
    wrong["revoked_by_actor_id"] = other.actor_id().to_string().into();
    assert_unavailable(&mut client, &other, &wrong).await;
    let finished = release(paused).await;
    let receipt = HomewalkImportReceipt::decode(finished.result.unwrap().as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram.homewalk_capability_revocations",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn revocation_latch_denies_hidden_grant_and_absent_context() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let grant = prepared.grants[2].grant_id();
    let value = revocation(&all, grant);
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let digest: Vec<u8> = admin
        .query_one(
            "SELECT token_sha256 FROM engram.homewalk_capability_grants WHERE grant_id=$1",
            &[&grant],
        )
        .await
        .unwrap()
        .get(0);
    let mut holder_client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let held = holder_client.transaction().await.unwrap();
    scope_claim_transaction(&held, &context(&all))
        .await
        .unwrap();
    held.query_one(
        "SELECT pg_advisory_xact_lock($1::bigint)",
        &[&i64::from_be_bytes(digest[..8].try_into().unwrap())],
    )
    .await
    .unwrap();
    let holder = grant_lock_holder(&admin, grant).await;
    admin
        .batch_execute(
            "CREATE POLICY hide_revoked_parent ON engram.homewalk_capability_grants
        AS RESTRICTIVE FOR SELECT TO engram_app USING (false)",
        )
        .await
        .unwrap();
    assert_unavailable(&mut client, &context(&all), &value).await;
    assert_eq!(grant_lock_holder(&admin, grant).await, holder);
    admin
        .batch_execute("DROP POLICY hide_revoked_parent ON engram.homewalk_capability_grants")
        .await
        .unwrap();
    for missing in ["tenant_id", "site_id", "actor_id", "purpose"] {
        let tx = client.transaction().await.unwrap();
        scope_claim_transaction(&tx, &context(&all)).await.unwrap();
        tx.query_one(
            "SELECT set_config($1,'',true)",
            &[&format!("engram.{missing}")],
        )
        .await
        .unwrap();
        let error = tokio::time::timeout(WAIT, tx.execute(INSERT, &[&value]))
            .await
            .expect("absent context must deny before the held grant latch")
            .unwrap_err();
        assert_eq!(error.code(), Some(&SqlState::INSUFFICIENT_PRIVILEGE));
        assert_eq!(
            error.as_db_error().unwrap().message(),
            "Homewalk capability revocation unavailable"
        );
        tx.rollback().await.unwrap();
    }
    held.rollback().await.unwrap();
}
