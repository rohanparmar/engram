//! Real receipt-write blocking must not release the consent serialization lock.

use engram_core::proto::{HomewalkImportPhase, HomewalkImportReceipt};
use engram_hub::homewalk::admission::{
    CapabilitySecret, HomewalkAdmissionError, HomewalkAdmissionStore, NativeImportOwner,
};
use prost::Message;
use tokio_postgres::Client;

use super::{fixture, setup};

pub async fn withdraw_then_retry(
    all: &serde_json::Value,
    store: &mut HomewalkAdmissionStore<'_>,
    owner: &mut NativeImportOwner,
    secret: &CapabilitySecret,
    wire: &[u8],
    quarantined: Vec<u8>,
) {
    let mut withdrawal = fixture::withdrawal_receiver(all).await;
    let head = withdrawal
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(head.revision(), 2);
    assert_eq!(
        store
            .reconcile_native_import(
                secret,
                "native-changed-file",
                wire,
                &fixture::profile(),
                owner
            )
            .await,
        Err(HomewalkAdmissionError::AccessDenied),
        "terminal native reconciliation must still consult current consent"
    );
    let receipt = HomewalkImportReceipt::decode(quarantined.as_slice()).unwrap();
    assert_eq!(
        store
            .get_verified_import(secret, uuid::Uuid::from_slice(&receipt.import_id).unwrap())
            .await
            .unwrap(),
        Some(quarantined),
        "the separate controller-authorized metadata GET never resumes use"
    );
}

async fn waiters(admin: &Client, count: i64) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let actual: i64 = admin.query_one("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND wait_event='advisory'", &[]).await.unwrap().get(0);
            if actual >= count { break; }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }).await.expect("actual database lock wait must be observed");
}

pub async fn blocks_withdrawal() {
    let all = fixture::fixture();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare(&all).await;
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let wire = request.encode_to_vec();
    let path = directory.0.join("document-0.bin");
    let mut changed = std::fs::read(&path).unwrap();
    changed[0] ^= 1;
    std::fs::write(path, changed).unwrap();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("SELECT pg_advisory_lock(912301);
        CREATE FUNCTION public.native_negative_wait() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(912301); RETURN NEW; END $$;
        CREATE TRIGGER native_negative_wait BEFORE INSERT ON engram.homewalk_import_receipts FOR EACH ROW WHEN (NEW.phase=6) EXECUTE FUNCTION public.native_negative_wait()").await.unwrap();
    let importing = tokio::spawn(async move {
        let result = store
            .reconcile_native_import(
                grants[2].secret(),
                "native-negative-lock",
                &wire,
                &fixture::profile(),
                &mut owner,
            )
            .await;
        (store, owner, grants, wire, result)
    });
    waiters(&admin, 1).await;
    let mut writer = tokio::spawn(async move {
        withdrawal
            .append(
                all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
                &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
            )
            .await
            .unwrap()
    });
    tokio::select! {
        () = waiters(&admin, 2) => {},
        result = &mut writer => panic!("withdrawal committed while negative receipt write was blocked: {result:?}"),
    }
    assert!(!writer.is_finished());
    admin
        .batch_execute("SELECT pg_advisory_unlock(912301)")
        .await
        .unwrap();
    let (mut store, mut owner, grants, wire, result) =
        tokio::time::timeout(std::time::Duration::from_secs(10), importing)
            .await
            .unwrap()
            .unwrap();
    let exact = result.unwrap();
    let receipt = HomewalkImportReceipt::decode(exact.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::Quarantined as i32);
    assert!(receipt.claim_ids.is_empty() && receipt.projection_receipt_ids.is_empty());
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_secs(10), writer)
            .await
            .unwrap()
            .unwrap()
            .revision(),
        2
    );
    assert_eq!(
        store
            .reconcile_native_import(
                grants[2].secret(),
                "native-negative-lock",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
}
