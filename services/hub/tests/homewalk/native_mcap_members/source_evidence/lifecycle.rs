//! Current evidence is re-opened; reads never repair catalog or journal state.
use super::*;
use engram_hub::homewalk::admission::{NativeEvidenceReadError, SourceImportEvidence};

impl Admitted {
    async fn read(&mut self) -> Result<SourceImportEvidence, NativeEvidenceReadError> {
        self.run
            .store
            .read_source_import_evidence(
                self.memory.secret(),
                self.evidence.secret(),
                self.selection,
                &mut self.run.owner,
            )
            .await
    }
    async fn same_receipt(&mut self) {
        assert_eq!(
            self.run
                .store
                .get_source_import(self.run.grants[2].secret(), self.selection.import_id())
                .await
                .unwrap(),
            Some(self.wire.clone())
        );
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn source_only_evidence_reopens_every_original_and_never_repairs_missing_binding() {
    let mut admitted = Box::pin(admitted()).await;
    let initial = admitted.read().await.unwrap();
    for ordinal in 0..11 {
        let path = admitted
            .run
            .directory
            .0
            .join(format!("document-{ordinal}.bin"));
        let held = admitted.run.directory.0.join("held-original");
        std::fs::rename(&path, &held).unwrap();
        let result = admitted.read().await;
        std::fs::rename(&held, &path).unwrap();
        assert!(
            result.is_err(),
            "source-only read cannot use cached original {ordinal}"
        );
        admitted.same_receipt().await;
    }
    let path = admitted.run.directory.0.join("document-10.bin");
    let original = std::fs::read(&path).unwrap();
    let mut changed = original.clone();
    changed[0] ^= 1;
    std::fs::write(&path, changed).unwrap();
    let corrupt = admitted.read().await;
    std::fs::write(&path, original).unwrap();
    assert!(corrupt.is_err());
    let restored = admitted.read().await.unwrap();
    assert_eq!(restored.projection().bytes, initial.projection().bytes);
    admitted.same_receipt().await;

    // Fault injection only in this owned disposable database. A public GET
    // must refuse a deleted binding instead of silently recreating it.
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin
        .batch_execute("ALTER TABLE engram.event_mcap_evidence_references DISABLE TRIGGER USER")
        .await
        .unwrap();
    assert_eq!(admin.execute("DELETE FROM engram.event_mcap_evidence_references WHERE event_id=$1 AND reference_ordinal=0",&[&admitted.selection.event_id()]).await.unwrap(),1);
    admin
        .batch_execute("ALTER TABLE engram.event_mcap_evidence_references ENABLE TRIGGER USER")
        .await
        .unwrap();
    assert!(admitted.read().await.is_err());
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram.event_mcap_evidence_references WHERE event_id=$1",
                &[&admitted.selection.event_id()]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    admitted.same_receipt().await;
}

async fn pause(
    mut admitted: Admitted,
) -> (
    Arc<Control>,
    tokio::task::JoinHandle<(
        Admitted,
        Result<SourceImportEvidence, NativeEvidenceReadError>,
    )>,
) {
    let control = admitted.run.control.clone();
    control.pause_source.store(true, Ordering::SeqCst);
    let task = tokio::spawn(async move {
        let result = admitted.read().await;
        (admitted, result)
    });
    tokio::time::timeout(Duration::from_secs(10), control.reached.notified())
        .await
        .unwrap();
    (control, task)
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn source_only_evidence_refuses_catalog_revocation_during_original_io() {
    let (control, task) = pause(Box::pin(admitted()).await).await;
    control.revoked.store(true, Ordering::SeqCst);
    control.release.notify_one();
    let (mut admitted, result) = task.await.unwrap();
    assert!(
        result.is_err(),
        "no selected byte may escape a revoked catalog policy"
    );
    admitted.same_receipt().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn source_only_evidence_refuses_signed_withdrawal_during_original_io() {
    let admitted = Box::pin(admitted()).await;
    let all = admitted.run.all.clone();
    let mut withdrawal = fixture::aa9_withdrawal_receiver(&all).await;
    let (control, task) = pause(admitted).await;
    let result = tokio::time::timeout(
        Duration::from_secs(5),
        withdrawal.append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &super::super::super::setup::unhex(
                all["consent"]["append_signature_hex"].as_str().unwrap(),
            ),
        ),
    )
    .await;
    control.release.notify_one();
    assert_eq!(
        result
            .expect("original I/O must not retain the consent effects lock")
            .unwrap()
            .revision(),
        2
    );
    let (mut admitted, result) = task.await.unwrap();
    assert!(
        result.is_err(),
        "no selected byte may escape signed current-consent withdrawal"
    );
    assert!(admitted.read().await.is_err());
    admitted.same_receipt().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn source_only_evidence_serializes_evidence_revocation_during_original_io() {
    let admitted = Box::pin(admitted()).await;
    let grant_id = admitted.evidence.grant_id();
    let mut revoker = fixture::reopen(&admitted.run.all).await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let (control, reading) = pause(admitted).await;
    let revoking = tokio::spawn(async move { revoker.revoke(grant_id).await });
    // Observe the real current-use lock. A public revoke linearizes after
    // this already-authorized read, then all subsequent reads must refuse.
    let waiting = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let rows = admin.query(
                "SELECT l.pid FROM pg_catalog.pg_locks l
                 JOIN engram.homewalk_capability_grants g
                 ON l.classid=('x'||substr(encode(g.token_sha256,'hex'),1,8))::bit(32)::bigint::oid
                 AND l.objid=('x'||substr(encode(g.token_sha256,'hex'),9,8))::bit(32)::bigint::oid
                 WHERE g.grant_id=$1 AND l.locktype='advisory' AND l.objsubid=1
                 AND l.database=(SELECT oid FROM pg_catalog.pg_database WHERE datname=current_database())
                 AND NOT l.granted AND l.mode='ExclusiveLock'", &[&grant_id]
            ).await.unwrap();
            if !rows.is_empty() {
                assert_eq!(rows.len(),1);
                break;
            }
            assert!(!revoking.is_finished(), "revocation must wait for the current evidence read");
            tokio::task::yield_now().await;
        }
    }).await;
    control.release.notify_one();
    waiting.expect("EvidenceRead revocation must wait on the in-flight read lock");
    let (mut admitted, result) = reading.await.unwrap();
    assert_eq!(result.unwrap().source().messages().len(), 2);
    tokio::time::timeout(Duration::from_secs(5), revoking)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(admitted.read().await.is_err());
    admitted.same_receipt().await;
}
