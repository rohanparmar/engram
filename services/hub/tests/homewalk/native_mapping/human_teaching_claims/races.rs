//! Real database waits, current consent serialization and post-write expiry.

use super::currentness::ready;
use super::*;
use std::time::Duration;

async fn waiters(admin: &tokio_postgres::Client, count: i64) {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let actual: i64 = admin.query_one("SELECT count(*) FROM pg_stat_activity
                WHERE datname=current_database() AND wait_event_type='Lock' AND wait_event='advisory'", &[])
                .await.unwrap().get(0);
            if actual >= count { break; }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }).await.expect("actual database wait must be observed");
}

async fn block_edge_write(admin: &tokio_postgres::Client) {
    admin
        .batch_execute(
            "SELECT pg_advisory_lock(912305);
        CREATE FUNCTION public.human_claim_wait() RETURNS trigger LANGUAGE plpgsql AS $$
          BEGIN PERFORM pg_advisory_xact_lock(912305); RETURN NEW; END $$;
        CREATE TRIGGER human_claim_wait BEFORE INSERT ON engram.claim_edges
          FOR EACH ROW EXECUTE FUNCTION public.human_claim_wait();",
        )
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_claim_write_holds_current_consent_until_commit() {
    let (all, mut run, import, assertion) = ready().await;
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    block_edge_write(&admin).await;
    let before = inventory().await;
    let importing = tokio::spawn(async move {
        let result = consume(&mut run, &import, assertion).await;
        (run, import, result)
    });
    waiters(&admin, 1).await;
    let mut writer = tokio::spawn(async move {
        withdrawal
            .append(
                all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
                &super::super::super::setup::unhex(
                    all["consent"]["append_signature_hex"].as_str().unwrap(),
                ),
            )
            .await
            .unwrap()
    });
    tokio::select! {
        () = waiters(&admin, 2) => {},
        result = &mut writer => panic!("withdrawal bypassed held HUMAN Claim transaction: {result:?}"),
    }
    assert!(!writer.is_finished());
    admin
        .batch_execute("SELECT pg_advisory_unlock(912305)")
        .await
        .unwrap();
    let (mut run, import, result) = tokio::time::timeout(Duration::from_secs(10), importing)
        .await
        .unwrap()
        .unwrap();
    let human = result.unwrap();
    assert!(human.claim().provenance().proposer().model().is_none());
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(10), writer)
            .await
            .unwrap()
            .unwrap()
            .revision(),
        2
    );
    let mut expected = before;
    expected[0] += 1;
    expected[1] += 1;
    assert_eq!(inventory().await, expected);
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, expected);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_import_expiry_during_real_claim_write_rolls_back_every_effect() {
    let (all, mut run, import, assertion) = ready().await;
    let grant = run
        .store
        .issue(
            fixture::id(&all["source_actors"]["bridge"]),
            engram_hub::homewalk::admission::SourceRole::Bridge,
            engram_hub::homewalk::admission::CapabilityKind::Import,
            Duration::from_secs(5),
        )
        .await
        .unwrap();
    let grant_id = grant.grant_id();
    run.grants[2] = grant;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    block_edge_write(&admin).await;
    let before = inventory().await;
    let importing = tokio::spawn(async move {
        let result = consume(&mut run, &import, assertion).await;
        (run, result)
    });
    waiters(&admin, 1).await;
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let expired: bool = admin
                .query_one(
                    "SELECT clock_timestamp()>expires_at
                FROM engram.homewalk_capability_grants WHERE grant_id=$1",
                    &[&grant_id],
                )
                .await
                .unwrap()
                .get(0);
            if expired {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    admin
        .batch_execute("SELECT pg_advisory_unlock(912305)")
        .await
        .unwrap();
    let (_, result) = tokio::time::timeout(Duration::from_secs(10), importing)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        result.unwrap_err(),
        engram_hub::homewalk::admission::HomewalkAdmissionError::AccessDenied
    );
    assert_eq!(inventory().await, before);
}
