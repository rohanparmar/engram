//! Current originals and authority are rechecked even after successful import.

use engram_core::proto::{HomewalkImportPhase, HomewalkImportReceipt};
use engram_hub::homewalk::admission::HomewalkAdmissionError;
use prost::Message;

use super::{assert_persisted, no_receiving_connections, prepare, reconstruct};

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_claim_cold_missing_extra_original_preserves_history_and_recovers() {
    let retained = prepare().await;
    let path = retained.directory.0.join("document-11.bin");
    let withheld = retained.directory.0.join("document-11.withheld");
    std::fs::rename(&path, &withheld).unwrap();
    let mut receiving = reconstruct::open(&retained.directory.0).await;
    let receipt = HomewalkImportReceipt::decode(
        receiving
            .retry(&retained.directory.0)
            .await
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::EvidencePending as i32);
    assert_persisted(&retained).await;
    drop(receiving);
    std::fs::rename(withheld, path).unwrap();
    no_receiving_connections().await;
    let mut restored = reconstruct::open(&retained.directory.0).await;
    let wire = restored.retry(&retained.directory.0).await.unwrap();
    let mut recovered = HomewalkImportReceipt::decode(wire.as_slice()).unwrap();
    let expected = HomewalkImportReceipt::decode(retained.expected_receipt.as_slice()).unwrap();
    assert_eq!(receipt.receipt_revision, expected.receipt_revision + 1);
    assert_eq!(recovered.receipt_revision, receipt.receipt_revision + 1);
    // A genuinely changed availability stage appends revisions, not old bytes.
    recovered.receipt_revision = expected.receipt_revision;
    recovered
        .receipt_sha256
        .clone_from(&expected.receipt_sha256);
    assert_eq!(recovered, expected);
    assert!(
        restored.retry(&retained.directory.0).await.unwrap() == wire,
        "unchanged recovered receipt bytes"
    );
    assert_persisted(&retained).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_claim_cold_tampered_extra_original_quarantines_without_mutating_history() {
    let retained = prepare().await;
    let path = retained.directory.0.join("document-11.bin");
    let original = std::fs::read(&path).unwrap();
    let mut changed = original.clone();
    changed[100] ^= 1;
    std::fs::write(&path, changed).unwrap();
    let mut receiving = reconstruct::open(&retained.directory.0).await;
    let wire = receiving.retry(&retained.directory.0).await.unwrap();
    let receipt = HomewalkImportReceipt::decode(wire.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::Quarantined as i32);
    assert_persisted(&retained).await;
    drop(receiving);
    std::fs::write(path, original).unwrap();
    no_receiving_connections().await;
    let mut restored = reconstruct::open(&retained.directory.0).await;
    assert!(
        restored.retry(&retained.directory.0).await.unwrap() == wire,
        "repair cannot replace terminal receipt"
    );
    assert_persisted(&retained).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_claim_cold_missing_ancillary_document_denies_without_new_effects() {
    let retained = prepare().await;
    let path = retained.directory.0.join("ancillary-ar.json");
    let withheld = retained.directory.0.join("ancillary-ar.withheld");
    std::fs::rename(&path, &withheld).unwrap();
    let mut receiving = reconstruct::open(&retained.directory.0).await;
    assert_eq!(
        receiving.retry(&retained.directory.0).await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
    assert_persisted(&retained).await;
    drop(receiving);
    std::fs::rename(withheld, path).unwrap();
    no_receiving_connections().await;
    let mut restored = reconstruct::open(&retained.directory.0).await;
    assert!(
        restored.retry(&retained.directory.0).await.unwrap() == retained.expected_receipt,
        "unchanged original receipt bytes"
    );
    assert_persisted(&retained).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_claim_cold_current_withdrawal_denies_without_rewriting_history() {
    let mut retained = prepare().await;
    let all: serde_json::Value = serde_json::from_slice(
        &std::fs::read(retained.directory.0.join("receiving-fixture.json")).unwrap(),
    )
    .unwrap();
    // This is a genuine new withdrawal, not re-admission on the cold recipe.
    let mut receiver = super::original::withdrawal_receiver(&all).await;
    receiver
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &super::setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    drop((receiver, all));
    let after = super::inventory().await;
    for (before, current) in retained.inventory.iter().zip(&after) {
        if matches!(before.0, "events" | "event_admission_records") {
            assert_eq!(
                current.1,
                before.1 + 1,
                "one genuine withdrawal source Event"
            );
        } else {
            assert_eq!(
                current, before,
                "withdrawal cannot mutate original canonical effects"
            );
        }
    }
    retained.inventory = after;
    no_receiving_connections().await;
    let mut receiving = reconstruct::open(&retained.directory.0).await;
    assert_eq!(
        receiving.retry(&retained.directory.0).await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
    assert_persisted(&retained).await;
}
