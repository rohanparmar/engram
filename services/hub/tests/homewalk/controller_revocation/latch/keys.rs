//! Signed key interoperability and revocation of already-expired real grants.

use super::*;
use engram_hub::homewalk::admission::SourceRole;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn revocation_latch_uses_real_high_bit_controller_fingerprint() {
    let all = fixture::fixture();
    let mut prepared = fixture::prepare(&all).await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut selected = None;
    // Public issuance uses random tokens. Bound work rather than fabricating a
    // digest or editing an immutable grant to force the negative-key branch.
    for _ in 0..64 {
        let grant = prepared
            .store
            .issue(
                fixture::id(&all["source_actors"]["bridge"]),
                SourceRole::Bridge,
                CapabilityKind::Import,
                Duration::from_mins(30),
            )
            .await
            .unwrap();
        let digest: Vec<u8> = admin
            .query_one(
                "SELECT token_sha256 FROM engram.homewalk_capability_grants WHERE grant_id=$1",
                &[&grant.grant_id()],
            )
            .await
            .unwrap()
            .get(0);
        let key = i64::from_be_bytes(digest[..8].try_into().unwrap());
        if key < 0 {
            selected = Some(grant);
            break;
        }
    }
    prepared.grants[2] =
        selected.expect("public issuance must yield a high-bit case within bounded work");
    assert_direct_wait(all, prepared).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn revocation_latch_signed_big_endian_sql_vectors() {
    let client = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Literal cross-language numbers independently pin bit order and sign;
    // real trigger interoperability is checked by the high-bit controller test.
    for (prefix, expected) in [
        ("0000000000000000", 0_i64),
        ("0000000000000001", 1),
        ("0102030405060708", 72_623_859_790_382_856),
        ("7fffffffffffffff", i64::MAX),
        ("8000000000000000", i64::MIN),
        ("ffffffffffffffff", -1),
    ] {
        for suffix in ["00", "ff"] {
            let digest = setup::unhex(&format!("{prefix}{}", suffix.repeat(24)));
            let actual: i64 = client.query_one(
                "SELECT ('x'||pg_catalog.substr(pg_catalog.encode($1::bytea,'hex'),1,16))::bit(64)::bigint",
                &[&digest]).await.unwrap().get(0);
            assert_eq!(actual, expected);
            assert_eq!(
                i64::from_be_bytes(digest[..8].try_into().unwrap()),
                expected
            );
        }
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn revocation_latch_preserves_expired_grant_revocation() {
    let all = fixture::fixture();
    let mut prepared = fixture::prepare(&all).await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let grant = prepared
        .store
        .issue(
            fixture::id(&all["source_actors"]["bridge"]),
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_millis(1),
        )
        .await
        .unwrap();
    tokio::time::timeout(WAIT, async {
        loop {
            if admin
                .query_one(
                    "SELECT expires_at<=clock_timestamp()
                FROM engram.homewalk_capability_grants WHERE grant_id=$1",
                    &[&grant.grant_id()],
                )
                .await
                .unwrap()
                .get::<_, bool>(0)
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    prepared.store.revoke(grant.grant_id()).await.unwrap();
    prepared.store.revoke(grant.grant_id()).await.unwrap();
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram.homewalk_capability_revocations WHERE grant_id=$1",
                &[&grant.grant_id()]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
}
