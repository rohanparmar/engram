//! Real controller writer exclusion; this is not qualified projection acceptance.

use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use engram_core::proto::{HomewalkImportPhase, HomewalkImportReceipt};
use engram_hub::claims::{scope_claim_transaction, ClaimStoreContext};
use engram_hub::homewalk::admission::{
    CapabilityKind, HomewalkAdmissionError, HomewalkAdmissionStore, IssuedCapability,
    NativeImportOwner,
};
use prost::Message;
use serde_json::Value;
use tokio::task::JoinHandle;
use tokio_postgres::{Client, IsolationLevel};
use uuid::Uuid;

use super::{fixture, setup};

#[path = "controller_revocation/latch.rs"]
mod latch;

const WAIT: Duration = Duration::from_secs(5);
const IMPORT_KEY: &str = "controller-revocation-proof";
const GRANT_LOCKS: &str = "SELECT l.pid FROM pg_catalog.pg_locks l
    JOIN engram.homewalk_capability_grants g
      ON l.classid=('x'||substr(encode(g.token_sha256,'hex'),1,8))::bit(32)::bigint::oid
     AND l.objid=('x'||substr(encode(g.token_sha256,'hex'),9,8))::bit(32)::bigint::oid
    WHERE g.grant_id=$1 AND l.locktype='advisory' AND l.objsubid=1
      AND l.database=(SELECT oid FROM pg_catalog.pg_database WHERE datname=current_database())
      AND l.granted=$2 AND l.mode='ExclusiveLock'";

struct FinishedImport {
    store: HomewalkAdmissionStore<'static>,
    grants: Vec<IssuedCapability>,
    result: Result<Vec<u8>, HomewalkAdmissionError>,
}

struct PausedImport {
    grant: Uuid,
    release: mpsc::Sender<()>,
    importing: JoinHandle<FinishedImport>,
    _directory: fixture::Directory,
}

async fn start(all: &Value, prepared: fixture::Prepared) -> PausedImport {
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request,
        directory,
        document_manifest,
        document_policy,
    } = prepared;
    let grant = grants[2].grant_id();
    assert_eq!(
        store
            .authorize(grants[2].secret(), CapabilityKind::Import)
            .await
            .unwrap()
            .grant_id(),
        grant
    );
    let reached = Arc::new(tokio::sync::Notify::new());
    let (release, wait) = mpsc::channel();
    let policy = fixture::PausedDocumentPolicy {
        inner: document_policy,
        reached: reached.clone(),
        release: Mutex::new(wait),
        paused: std::sync::atomic::AtomicBool::new(false),
    };
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(all),
        &document_manifest,
        &directory.0,
        policy,
        fixture::installation(all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let importing = tokio::spawn(async move {
        let result = store
            .reconcile_native_import(
                grants[2].secret(),
                IMPORT_KEY,
                &request.encode_to_vec(),
                &fixture::profile(),
                &mut owner,
            )
            .await;
        FinishedImport {
            store,
            grants,
            result,
        }
    });
    tokio::time::timeout(WAIT, reached.notified())
        .await
        .expect("real admitted original DOCUMENT policy boundary must be reached");
    PausedImport {
        grant,
        release,
        importing,
        _directory: directory,
    }
}

async fn grant_lock_holder(admin: &Client, grant: Uuid) -> i32 {
    let rows = admin.query(GRANT_LOCKS, &[&grant, &true]).await.unwrap();
    assert_eq!(rows.len(), 1, "actual controller fingerprint lock is held");
    rows[0].get(0)
}

async fn release(paused: PausedImport) -> FinishedImport {
    paused.release.send(()).unwrap();
    tokio::time::timeout(WAIT, paused.importing)
        .await
        .unwrap()
        .unwrap()
}

async fn direct_revoke(
    client: &mut Client,
    all: &Value,
    grant: Uuid,
    receiving_purpose: &str,
) -> Result<u64, tokio_postgres::Error> {
    let profile: Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let tenant = fixture::id(&profile["tenant_id"]);
    let site = fixture::id(&profile["site_id"]);
    let operator = fixture::id(&profile["operator_actor_id"]);
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_claim_transaction(
        &tx,
        &ClaimStoreContext::new(tenant, site, operator, receiving_purpose).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        tx.query_one("SELECT current_user", &[])
            .await
            .unwrap()
            .get::<_, String>(0),
        "engram_app"
    );
    let count = tx
        .execute(
            "INSERT INTO engram.homewalk_capability_revocations
        (grant_id,tenant_id,site_id,purpose,purpose_scope,revoked_by_actor_id)
        VALUES ($1,$2,$3,'fixture',ARRAY['fixture'],$4) ON CONFLICT (grant_id) DO NOTHING",
            &[&grant, &tenant, &site, &operator],
        )
        .await?;
    tx.commit().await?;
    Ok(count)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn direct_app_revocation_waits_for_native_controller_transaction() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    assert_direct_wait(all, prepared).await;
}

async fn assert_direct_wait(all: Value, prepared: fixture::Prepared) {
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut writer = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let paused = start(&all, prepared).await;
    let grant = paused.grant;
    let holder = grant_lock_holder(&admin, grant).await;
    let mut writing =
        tokio::spawn(async move { direct_revoke(&mut writer, &all, grant, "fixture").await });
    tokio::select! {
        () = observe_revocation_wait(&admin, grant, holder) => {},
        result = &mut writing => {
            let finished = release(paused).await;
            assert_eq!(finished.result, Err(HomewalkAdmissionError::AccessDenied));
            panic!("direct revocation committed before actual controller released: {result:?}");
        },
    }
    let released_at: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    let mut finished = release(paused).await;
    let receipt = HomewalkImportReceipt::decode(finished.result.unwrap().as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(
        tokio::time::timeout(WAIT, writing)
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
        1
    );
    let recorded_at: chrono::DateTime<chrono::Utc> = admin
        .query_one(
            "SELECT recorded_at FROM engram.homewalk_capability_revocations WHERE grant_id=$1",
            &[&grant],
        )
        .await
        .unwrap()
        .get(0);
    assert!(
        recorded_at >= released_at,
        "new record time must be sampled after lock wait"
    );
    assert_eq!(
        finished
            .store
            .authorize(finished.grants[2].secret(), CapabilityKind::Import)
            .await
            .unwrap_err(),
        HomewalkAdmissionError::AccessDenied
    );
    eprintln!("OBSERVED direct app revocation waited for actual controller commit; new DB record time follows lock release and later current authorization denies");
}

async fn observe_revocation_wait(admin: &Client, grant: Uuid, holder: i32) {
    tokio::time::timeout(WAIT, async {
        loop {
            let rows = admin.query(GRANT_LOCKS, &[&grant, &false]).await.unwrap();
            if let Some(row) = rows.first() {
                assert_eq!(rows.len(), 1);
                let waiter: i32 = row.get(0);
                assert_ne!(holder, waiter);
                assert!(admin
                    .query_one(
                        "SELECT $1::integer=ANY(pg_catalog.pg_blocking_pids($2))",
                        &[&holder, &waiter]
                    )
                    .await
                    .unwrap()
                    .get::<_, bool>(0));
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("revocation must actually wait on the same controller fingerprint lock");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn public_revoke_waits_for_native_controller_transaction_then_denies_retry() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut revoker = fixture::reopen(&all).await;
    let paused = start(&all, prepared).await;
    let grant = paused.grant;
    let holder = grant_lock_holder(&admin, grant).await;
    let mut writer = tokio::spawn(async move {
        revoker.revoke(grant).await.unwrap();
        revoker
    });
    tokio::select! {
        () = observe_revocation_wait(&admin, grant, holder) => {},
        result = &mut writer => panic!("public revoke finished before releasing actual import: {}", result.is_ok()),
    }
    assert!(!writer.is_finished());
    assert_eq!(grant_lock_holder(&admin, grant).await, holder);
    let mut finished = release(paused).await;
    let receipt = HomewalkImportReceipt::decode(finished.result.unwrap().as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert!(receipt.claim_ids.is_empty() && receipt.projection_receipt_ids.is_empty());
    let mut revoker = tokio::time::timeout(WAIT, writer).await.unwrap().unwrap();
    revoker.revoke(grant).await.unwrap();
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram.homewalk_capability_revocations WHERE grant_id=$1",
                &[&grant]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert_eq!(
        finished
            .store
            .authorize(finished.grants[2].secret(), CapabilityKind::Import)
            .await
            .unwrap_err(),
        HomewalkAdmissionError::AccessDenied
    );
    assert_eq!(
        finished
            .store
            .get_verified_import(
                finished.grants[2].secret(),
                Uuid::from_slice(&receipt.import_id).unwrap()
            )
            .await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
    eprintln!("OBSERVED public revoke waited on the actual import fingerprint lock; import committed REVIEW_PENDING before revocation, exact revoke retry retained one row, later controller access denied");
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn direct_app_revocation_rejects_hidden_purpose_and_retains_exact_retry() {
    let all = fixture::fixture();
    let mut prepared = fixture::prepare(&all).await;
    let grant = prepared.grants[2].grant_id();
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let error = direct_revoke(&mut client, &all, grant, "second-purpose")
        .await
        .unwrap_err();
    assert_eq!(
        error.code(),
        Some(&tokio_postgres::error::SqlState::INSUFFICIENT_PRIVILEGE)
    );
    assert_eq!(
        prepared
            .store
            .authorize(prepared.grants[2].secret(), CapabilityKind::Import)
            .await
            .unwrap()
            .grant_id(),
        grant
    );
    assert_eq!(
        direct_revoke(&mut client, &all, grant, "fixture")
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        direct_revoke(&mut client, &all, grant, "fixture")
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        prepared
            .store
            .authorize(prepared.grants[2].secret(), CapabilityKind::Import)
            .await
            .unwrap_err(),
        HomewalkAdmissionError::AccessDenied
    );
}
