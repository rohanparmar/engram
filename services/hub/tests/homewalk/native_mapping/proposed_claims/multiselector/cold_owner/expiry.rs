//! Actual current database time, distinct signing-key and IMPORT grant expiry.

use std::fmt::Write as _;
use std::time::Duration;

use chrono::{DateTime, Utc};
use ed25519_dalek::Signer as _;
use engram_hub::homewalk::admission::{CapabilityKind, HomewalkAdmissionError, SourceRole};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{assert_persisted, no_receiving_connections, reconstruct, setup};

async fn wait_until(deadline: DateTime<Utc>) {
    let db = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    db.query_one(
        "SELECT pg_sleep(GREATEST(0, EXTRACT(EPOCH FROM $1::timestamptz-clock_timestamp()))+0.02)",
        &[&deadline],
    )
    .await
    .unwrap();
    assert!(db
        .query_one("SELECT clock_timestamp()>=$1", &[&deadline])
        .await
        .unwrap()
        .get::<_, bool>(0));
    drop(db);
    no_receiving_connections().await;
}

async fn expiring_controller() -> (Value, DateTime<Utc>) {
    let db = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let deadline: DateTime<Utc> = db
        .query_one("SELECT clock_timestamp()+interval '12 seconds'", &[])
        .await
        .unwrap()
        .get(0);
    let mut all = super::super::fixture();
    let mut enrollment: Value =
        serde_json::from_str(all["consent"]["enrollment_utf8"].as_str().unwrap()).unwrap();
    enrollment["participant_authorities"][0]["key"]["not_after_utc"] = deadline.to_rfc3339().into();
    // Sign only a new synthetic enrollment before its first public admission.
    let wire = serde_json::to_vec(&enrollment).unwrap();
    let mut frame = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0".to_vec();
    frame.extend(Sha256::digest(
        all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
    ));
    frame.extend(u64::try_from(wire.len()).unwrap().to_be_bytes());
    frame.extend(&wire);
    let seed = setup::unhex(
        all["consent"]["public_test_seeds_hex"]["enrollment"]
            .as_str()
            .unwrap(),
    )
    .try_into()
    .unwrap();
    let signature = ed25519_dalek::SigningKey::from_bytes(&seed).sign(&frame);
    let mut encoded = String::new();
    for byte in signature.to_bytes() {
        write!(&mut encoded, "{byte:02x}").unwrap();
    }
    all["consent"]["enrollment_utf8"] = String::from_utf8(wire).unwrap().into();
    all["consent"]["enrollment_signature_hex"] = encoded.into();
    (all, deadline)
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_claim_cold_expired_participant_controller_key_denies_retry() {
    let (all, deadline) = expiring_controller().await;
    let retained = Box::pin(super::prepare_with(all)).await;
    wait_until(deadline).await;
    let mut receiving = reconstruct::open(&retained.directory.0).await;
    assert_eq!(
        receiving.retry(&retained.directory.0).await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
    assert_persisted(&retained).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_claim_cold_expired_import_capability_denies_retry() {
    let all = super::super::fixture();
    let mut run = super::mapping::prepare_with(all.clone()).await;
    super::super::create_place(&all).await;
    let grant = run
        .store
        .issue(
            super::original::id(&all["source_actors"]["bridge"]),
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_secs(6),
        )
        .await
        .unwrap();
    let deadline = grant.expires_at();
    run.grants[2] = grant;
    let retained = Box::pin(super::retain_success(run, &all)).await;
    drop(all);
    wait_until(deadline).await;
    let mut receiving = reconstruct::open(&retained.directory.0).await;
    assert_eq!(
        receiving.retry(&retained.directory.0).await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
    assert_persisted(&retained).await;
}
