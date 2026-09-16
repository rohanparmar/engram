//! A retained correction must keep its exact HUMAN evidence association readable.
use super::*;

async fn missing_human_evidence() -> (Run, HomewalkImportReceipt, Uuid) {
    let PendingCorrection {
        mut run,
        original,
        correction_id,
        ..
    } = pending_correction().await;
    run.store
        .consume_native_identity_review(
            run.grants[2].secret(),
            Uuid::from_slice(&original.import_id).unwrap(),
            correction_id,
            &fixture::profile(),
            &mut run.owner,
        )
        .await
        .unwrap();
    assert_eq!(
        report(&mut run, &original).await.unwrap().identities()[0].state(),
        IdentityCheckState::Unresolved
    );
    let admin =
        super::super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Deliberate negative fixture only: restore guards before the public read.
    admin
        .batch_execute("BEGIN; ALTER TABLE engram.event_evidence_segments DISABLE TRIGGER USER")
        .await
        .unwrap();
    assert_eq!(
        admin
            .execute(
                "DELETE FROM engram.event_evidence_segments WHERE event_id=$1",
                &[&correction_id]
            )
            .await
            .unwrap(),
        1
    );
    admin
        .batch_execute("ALTER TABLE engram.event_evidence_segments ENABLE TRIGGER USER; COMMIT")
        .await
        .unwrap();
    (run, original, correction_id)
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_correction_missing_human_evidence_refuses_without_repair() {
    let (mut run, original, _) = Box::pin(missing_human_evidence()).await;
    let before = inventory().await;
    assert!(
        report(&mut run, &original).await.is_err(),
        "a missing HUMAN correction association must deny the whole report"
    );
    assert_eq!(
        inventory().await,
        before,
        "reads must not repair or recreate correction evidence"
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_correction_retry_missing_human_evidence_refuses_without_repair() {
    let (mut run, original, correction_id) = Box::pin(missing_human_evidence()).await;
    let before = inventory().await;
    assert!(
        run.store
            .consume_native_identity_review(
                run.grants[2].secret(),
                Uuid::from_slice(&original.import_id).unwrap(),
                correction_id,
                &fixture::profile(),
                &mut run.owner,
            )
            .await
            .is_err(),
        "a retry must refuse the missing HUMAN association instead of recreating it"
    );
    assert_eq!(
        inventory().await,
        before,
        "an exact retry must not repair corrupted correction evidence"
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_correction_substituted_split_evidence_denies_read_and_retry() {
    let PendingCorrection {
        mut run,
        original,
        current,
        correction_id,
        ..
    } = pending_correction().await;
    let import_id = Uuid::from_slice(&original.import_id).unwrap();
    run.store
        .consume_native_identity_review(
            run.grants[2].secret(),
            import_id,
            correction_id,
            &fixture::profile(),
            &mut run.owner,
        )
        .await
        .unwrap();
    assert_eq!(
        report(&mut run, &original).await.unwrap().identities()[0].state(),
        IdentityCheckState::Unresolved
    );
    let admin =
        super::super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Keep the real HUMAN association intact. Substitute a different existing
    // segment in the Split, preserving its count, FK and scope in this fixture.
    admin
        .batch_execute(
            "BEGIN; ALTER TABLE engram.entity_split_evidence_segments DISABLE TRIGGER USER",
        )
        .await
        .unwrap();
    assert_eq!(
        admin
            .execute(
                "UPDATE engram.entity_split_evidence_segments SET evidence_segment_id=$1
                WHERE evidence_segment_id<>$1 AND split_id IN
                  (SELECT split_id FROM engram.entity_splits WHERE source_event_id=$2)",
                &[&current.observation_segment_id(), &correction_id],
            )
            .await
            .unwrap(),
        1
    );
    admin
        .batch_execute(
            "ALTER TABLE engram.entity_split_evidence_segments ENABLE TRIGGER USER; COMMIT",
        )
        .await
        .unwrap();
    let before = inventory().await;
    assert!(
        matches!(
            report(&mut run, &original).await,
            Err(engram_hub::homewalk::admission::HomewalkAdmissionError::AccessDenied)
        ),
        "another valid evidence segment cannot replace the HUMAN correction's Split evidence"
    );
    assert!(
        matches!(
            run.store
                .consume_native_identity_review(
                    run.grants[2].secret(),
                    import_id,
                    correction_id,
                    &fixture::profile(),
                    &mut run.owner,
                )
                .await,
            Err(engram_hub::homewalk::admission::HomewalkAdmissionError::AccessDenied)
        ),
        "an exact retry must also refuse the substituted Split evidence"
    );
    assert_eq!(inventory().await, before);
}
